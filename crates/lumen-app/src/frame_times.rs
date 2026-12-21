//! Where a frame's time goes between its first packet and the window: one [`FrameTimes`] travels with each
//! frame through the decode thread to the redraw that shows it, and its stages are counted in the Stream's
//! [`StatsCounter`]. Measuring only: nothing here decides what happens to a frame.
//!
//! Each frame that is shown also writes one debug log line (`frame times`, in milliseconds), and each replaced
//! one another, so a whole Stream can be read back from the log.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_proto::video::Received;

use crate::stats::StatsCounter;

/// The parts of a frame's way from the network to the window, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// From the frame's first packet to the frame being whole.
    Packets,
    /// From the whole frame to the decoder taking it.
    Queue,
    /// From the decoder taking it to the picture coming out. A software decoder's copy out of its own memory is
    /// in here; a hardware decoder can hand its picture out before the GPU has finished it.
    Decode,
    /// Getting a hardware decoder's picture into CPU memory, with any wait for the GPU to finish decoding it.
    /// About zero for a software decoder.
    Copy,
    /// Waiting for the window to redraw.
    Redraw,
    /// Handing the picture to the GPU.
    Upload,
    /// The rest of the redraw: the overlays, waiting for the window's next surface, drawing and presenting.
    Present,
}

impl Stage {
    /// Every stage, in order.
    pub const ALL: [Stage; 7] = [
        Stage::Packets,
        Stage::Queue,
        Stage::Decode,
        Stage::Copy,
        Stage::Redraw,
        Stage::Upload,
        Stage::Present,
    ];

    /// The stage's name on the stats overlay.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Packets => "packets",
            Stage::Queue => "queue",
            Stage::Decode => "decode",
            Stage::Copy => "copy",
            Stage::Redraw => "redraw",
            Stage::Upload => "upload",
            Stage::Present => "present",
        }
    }
}

/// The median time of each stage over a window, and the frames replaced before they were shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StageStats {
    /// In [`Stage::ALL`]'s order; `None` for a stage no frame went through.
    pub median: [Option<Duration>; Stage::ALL.len()],
    /// Decoded frames a newer one replaced before the window showed them.
    pub replaced: u32,
}

impl StageStats {
    /// The Full stats overlay's line: each stage's median in ms (`–` when unknown), then the replaced frames.
    pub fn line(&self) -> String {
        let mut parts: Vec<String> = Stage::ALL
            .iter()
            .zip(self.median)
            .map(|(stage, median)| match median {
                Some(t) => format!("{} {:.1}", stage.name(), ms(t)),
                None => format!("{} –", stage.name()),
            })
            .collect();
        if let Some(last) = parts.last_mut() {
            last.push_str(" ms");
        }
        parts.push(format!("{} replaced", self.replaced));
        parts.join(" · ")
    }
}

/// The stage times of the current window's frames.
#[derive(Clone, Debug, Default)]
pub struct StageCounter {
    samples: [Vec<Duration>; Stage::ALL.len()],
    replaced: u32,
}

impl StageCounter {
    pub fn add(&mut self, stage: Stage, took: Duration) {
        self.samples[stage as usize].push(took);
    }

    pub fn frame_replaced(&mut self) {
        self.replaced += 1;
    }

    /// The window's medians and count.
    pub fn stats(&mut self) -> StageStats {
        let mut median = [None; Stage::ALL.len()];
        for (out, samples) in median.iter_mut().zip(&mut self.samples) {
            samples.sort_unstable();
            *out = samples.get(samples.len() / 2).copied();
        }
        StageStats {
            median,
            replaced: self.replaced,
        }
    }
}

/// One frame's times so far.
#[derive(Clone, Debug)]
pub struct FrameTimes {
    counter: Arc<Mutex<StatsCounter>>,
    received: Option<Received>,
    decode_start: Instant,
    decoded: Instant,
    copied: Instant,
}

impl FrameTimes {
    /// The decoder takes the frame at `now`.
    pub fn decoding(
        counter: Arc<Mutex<StatsCounter>>,
        received: Option<Received>,
        now: Instant,
    ) -> FrameTimes {
        FrameTimes {
            counter,
            received,
            decode_start: now,
            decoded: now,
            copied: now,
        }
    }

    /// The picture came out of the decoder at `decoded` and was in CPU memory at `copied`.
    pub fn decoded(&mut self, decoded: Instant, copied: Instant) {
        self.decoded = decoded;
        self.copied = copied;
        let mut counter = self.counter.lock().unwrap();
        if let Some(r) = self.received {
            counter.stage(
                Stage::Packets,
                r.complete.saturating_duration_since(r.first),
            );
            counter.stage(
                Stage::Queue,
                self.decode_start.saturating_duration_since(r.complete),
            );
        }
        counter.stage(
            Stage::Decode,
            decoded.saturating_duration_since(self.decode_start),
        );
        counter.stage(Stage::Copy, copied.saturating_duration_since(decoded));
    }

    /// A newer frame took this one's place before the window showed it.
    pub fn replaced(&self) {
        self.counter.lock().unwrap().frame_replaced();
        tracing::debug!("frame replaced before it was shown");
    }

    /// The window took the frame at `taken`, had it on the GPU at `uploaded` and presented it at `presented`.
    pub fn presented(&self, taken: Instant, uploaded: Instant, presented: Instant) {
        let redraw = taken.saturating_duration_since(self.copied);
        let upload = uploaded.saturating_duration_since(taken);
        let present = presented.saturating_duration_since(uploaded);
        {
            let mut counter = self.counter.lock().unwrap();
            counter.stage(Stage::Redraw, redraw);
            counter.stage(Stage::Upload, upload);
            counter.stage(Stage::Present, present);
        }
        if let Some(r) = self.received {
            tracing::debug!(
                packets = ms(r.complete.saturating_duration_since(r.first)),
                queue = ms(self.decode_start.saturating_duration_since(r.complete)),
                decode = ms(self.decoded.saturating_duration_since(self.decode_start)),
                copy = ms(self.copied.saturating_duration_since(self.decoded)),
                redraw = ms(redraw),
                upload = ms(upload),
                present = ms(present),
                total = ms(presented.saturating_duration_since(r.first)),
                "frame times"
            );
        }
    }

    /// The screen took the picture with this frame, presented at `presented`, at `screen`; `None`: it never did.
    pub fn on_screen(&self, presented: Instant, screen: Option<Instant>) {
        let (Some(r), Some(screen)) = (self.received, screen) else {
            tracing::debug!("frame dropped by the screen");
            return;
        };
        tracing::debug!(
            wait = ms(screen.saturating_duration_since(presented)),
            all = ms(screen.saturating_duration_since(r.first)),
            told = ms(screen.elapsed()),
            "frame on screen"
        );
    }
}

/// The frames a decoder has taken and not given back yet: some decoders give a picture out a few frames after
/// taking it, so each picture is matched to its own frame by its timestamp.
#[derive(Debug, Default)]
pub struct InDecoder {
    frames: VecDeque<(i64, FrameTimes)>,
}

/// More frames than any decoder holds: older ones never came out.
const MOST_IN_DECODER: usize = 64;

impl InDecoder {
    /// The decoder is about to take the frame with timestamp `pts`.
    pub fn enter(&mut self, pts: i64, times: FrameTimes) {
        // A frame dropped before the decoder leaves its timestamp to the next one.
        self.frames.retain(|(p, _)| *p != pts);
        if self.frames.len() == MOST_IN_DECODER {
            self.frames.pop_front();
        }
        self.frames.push_back((pts, times));
    }

    /// The picture with timestamp `pts` came out: its frame's times. `None` when it matches no frame.
    pub fn leave(&mut self, pts: Option<i64>) -> Option<FrameTimes> {
        let at = self.frames.iter().position(|(p, _)| Some(*p) == pts)?;
        self.frames.drain(..=at).next_back().map(|(_, times)| times)
    }
}

fn ms(t: Duration) -> f64 {
    t.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter() -> Arc<Mutex<StatsCounter>> {
        Arc::default()
    }

    #[test]
    fn a_shown_frame_counts_every_stage() {
        let counter = counter();
        let t = Instant::now();
        let at = |ms: u64| t + Duration::from_millis(ms);
        let received = Received {
            first: at(0),
            complete: at(1),
        };
        let mut times = FrameTimes::decoding(counter.clone(), Some(received), at(3));
        times.decoded(at(6), at(10));
        times.presented(at(15), at(21), at(28));
        let stats = counter
            .lock()
            .unwrap()
            .take(Duration::from_secs(1), Duration::ZERO);
        let want = [1, 2, 3, 4, 5, 6, 7].map(|ms| Some(Duration::from_millis(ms)));
        assert_eq!(stats.stages.median, want);
        assert_eq!(stats.stages.replaced, 0);
    }

    #[test]
    fn a_replaced_frame_is_counted_and_the_next_window_starts_empty() {
        let counter = counter();
        let times = FrameTimes::decoding(counter.clone(), None, Instant::now());
        times.replaced();
        let take = || {
            let mut c = counter.lock().unwrap();
            c.take(Duration::from_secs(1), Duration::ZERO).stages
        };
        assert_eq!(take().replaced, 1);
        assert_eq!(take(), StageStats::default());
    }

    #[test]
    fn a_picture_that_comes_out_late_keeps_its_own_frame() {
        let counter = counter();
        let t = Instant::now();
        let mut inside = InDecoder::default();
        for i in 0..3 {
            let start = t + Duration::from_millis(i);
            inside.enter(i as i64, FrameTimes::decoding(counter.clone(), None, start));
        }
        assert_eq!(
            inside.leave(Some(1)).unwrap().decode_start,
            t + Duration::from_millis(1)
        );
        // Frame 0 never came out, and frame 1 is gone.
        assert!(inside.leave(Some(0)).is_none());
        assert!(inside.leave(Some(1)).is_none());
        assert!(inside.leave(None).is_none());
        assert!(inside.leave(Some(2)).is_some());
    }
}
