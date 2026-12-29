//! Stream statistics: frame rates and the parts of latency, counted over one-second windows.

use std::time::{Duration, Instant};

use crate::frame_times::{Stage, StageCounter, StageStats};

/// How long a [`StatusNotice`] stays over the Stream once its picture is back.
pub const NOTICE_FOR: Duration = Duration::from_secs(6);

/// A status line that stays over the Stream for [`NOTICE_FOR`] after its picture is back, so the person
/// learns why the picture froze (the Stream's own status gives way to its codec as soon as it starts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusNotice {
    text: String,
    /// `None` until the picture is back: the notice shows until then.
    until: Option<Instant>,
}

impl StatusNotice {
    /// A notice with this text, up until [`StatusNotice::picture_back`] starts its time.
    pub fn new(text: impl Into<String>) -> StatusNotice {
        StatusNotice {
            text: text.into(),
            until: None,
        }
    }

    /// The Host dropped the Stream while this computer was too busy, and lumen is starting it again.
    pub fn busy_restart() -> StatusNotice {
        StatusNotice {
            text: "This computer was too busy and the Host dropped the Stream: starting it again…"
                .into(),
            until: None,
        }
    }

    /// The Host stopped answering by itself (it restarted, or the network changed or broke), and lumen is
    /// starting the Stream again.
    pub fn link_restart() -> StatusNotice {
        StatusNotice {
            text: "The Host stopped answering (it restarted, or the network changed): reconnecting…".into(),
            until: None,
        }
    }

    /// The link is too slow for the Stream's bitrate, and lumen is starting it again at a lower one.
    pub fn slow_link() -> StatusNotice {
        StatusNotice::new("The connection is too slow for this picture: starting it again at a lower bitrate…")
    }

    /// Why lumen is starting the Stream again after the Host stopped answering, `stalled` being how long lumen
    /// did not run before it (see [`crate::session::dropped_while_busy`]): this computer is blamed only then.
    pub fn restart(stalled: Duration) -> StatusNotice {
        if crate::session::dropped_while_busy(stalled) {
            StatusNotice::busy_restart()
        } else {
            StatusNotice::link_restart()
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The Stream's picture is back at `now`: the notice stays for [`NOTICE_FOR`] more.
    pub fn picture_back(&mut self, now: Instant) {
        if self.until.is_none() {
            self.until = Some(now + NOTICE_FOR);
        }
    }

    /// When the notice goes; `None` while the picture is not back yet.
    pub fn until(&self) -> Option<Instant> {
        self.until
    }

    /// The notice is still on screen at `now`.
    pub fn showing(&self, now: Instant) -> bool {
        self.until.is_none_or(|t| now < t)
    }
}

/// The stats overlay's `lines` with a showing notice on top (once: the status before the start may already
/// be the notice's text).
pub fn with_notice(mut lines: Vec<String>, notice: Option<&str>) -> Vec<String> {
    if let Some(text) = notice
        && !lines.iter().any(|l| l.contains(text))
    {
        lines.insert(0, text.to_string());
    }
    lines
}

/// One window of Stream statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StreamStats {
    /// Length of the window the counts are over.
    pub window: Duration,
    /// Whole video frames received from the Host.
    pub frames_received: u32,
    /// Frames decoded.
    pub frames_decoded: u32,
    /// Frames dropped before decoding (decoder behind, or waiting for an IDR frame after loss).
    pub frames_dropped: u32,
    /// IDR frames asked for after loss.
    pub idr_requests: u32,
    /// Those of them asked for because the link lost packets, not because the decoder failed or fell behind.
    pub idr_requests_for_loss: u32,
    /// Nothing lumen sent got to the Host for a second or more, up to some time in this window: the link had a gap.
    pub link_gap: bool,
    /// Control link round trip (ENet's estimate).
    pub rtt: Duration,
    /// The Host's capture and encode time, averaged over the window.
    pub host_latency: Duration,
    /// Decode time per frame, averaged over the window.
    pub decode_time: Duration,
    /// Audio packets the Host's FEC could not rebuild.
    pub audio_lost: u32,
    /// The median time of each part of a frame's way to the window, and the frames replaced before that.
    pub stages: StageStats,
}

impl StreamStats {
    /// Received frames per second.
    pub fn received_fps(&self) -> f64 {
        per_second(self.frames_received, self.window)
    }

    /// Decoded frames per second.
    pub fn decoded_fps(&self) -> f64 {
        per_second(self.frames_decoded, self.window)
    }

    /// An estimate of capture-to-decoded latency: half the round trip (one way over the network), plus the
    /// Host's encode time, plus decoding. Presenting adds up to one display refresh on top.
    pub fn latency(&self) -> Duration {
        self.rtt / 2 + self.host_latency + self.decode_time
    }

    /// The one-line form of the stats overlay: `fps · ping · loss · decode ms`.
    pub fn one_line(&self) -> String {
        format!(
            "{:.0} fps · {} ms ping · {} dropped · {:.1} ms decode · ~{} ms latency",
            self.decoded_fps(),
            self.rtt.as_millis(),
            self.frames_dropped,
            self.decode_time.as_secs_f64() * 1000.0,
            self.latency().as_millis()
        )
    }

    /// The full step's extra line: `received fps · IDR frames asked · audio packets lost`.
    pub fn recovery_line(&self) -> String {
        format!(
            "{:.0} fps received · {} IDR asked · {} audio lost",
            self.received_fps(),
            self.idr_requests,
            self.audio_lost
        )
    }
}

/// How much the stats overlay shows. Its Key combo (or the three-finger swipe up) steps Off → One line →
/// Full → Off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatsLevel {
    /// Nothing over the desktop (once the Stream has started).
    #[default]
    Off,
    /// One line: fps · ping · drops · decode ms · latency, then the Stream's status.
    OneLine,
    /// The one line (with drops), then size, codec, decoder, bitrate and Host ms, then received fps, IDR
    /// frames asked and audio packets lost, then where a frame's time goes, then the status when it says
    /// something else.
    Full,
}

impl StatsLevel {
    /// The next step, as the toggle steps through them.
    pub fn next(self) -> StatsLevel {
        match self {
            StatsLevel::Off => StatsLevel::OneLine,
            StatsLevel::OneLine => StatsLevel::Full,
            StatsLevel::Full => StatsLevel::Off,
        }
    }
}

/// The lines the stats overlay draws; empty draws nothing.
///
/// `status` is the Stream's status line (what is happening now); `codec` names the Stream's size, codec and
/// decoder once it has started (empty before); `bitrate_kbps` is the bitrate asked of the Host (0 when
/// unknown). Until the Stream has started the status shows whatever the level, so connecting is never silent.
pub fn overlay_lines(
    level: StatsLevel,
    stats: Option<&StreamStats>,
    status: &str,
    codec: &str,
    bitrate_kbps: u32,
    started: bool,
) -> Vec<String> {
    if !started {
        return vec![status.to_string()];
    }
    match level {
        StatsLevel::Off => Vec::new(),
        StatsLevel::OneLine => match stats {
            Some(s) => vec![format!("{} · {status}", s.one_line())],
            None => vec![status.to_string()],
        },
        StatsLevel::Full => {
            let mut lines = Vec::new();
            if let Some(s) = stats {
                lines.push(s.one_line());
            }
            let mut parts = Vec::new();
            if !codec.is_empty() {
                parts.push(codec.to_string());
            }
            if bitrate_kbps > 0 {
                parts.push(format!("{:.1} Mbps", f64::from(bitrate_kbps) / 1000.0));
            }
            if let Some(s) = stats {
                parts.push(format!(
                    "{:.1} ms Host",
                    s.host_latency.as_secs_f64() * 1000.0
                ));
            }
            if !parts.is_empty() {
                lines.push(parts.join(" · "));
            }
            if let Some(s) = stats {
                lines.push(s.recovery_line());
                lines.push(s.stages.line());
            }
            if !status.is_empty() && status != codec {
                lines.push(status.to_string());
            }
            lines
        }
    }
}

/// The started Stream's size, codec and decoder, as the stats overlay shows them: `1920x1080 HEVC (vaapi)`.
pub fn codec_text(width: u32, height: u32, codec: impl std::fmt::Display, decoder: &str) -> String {
    format!("{width}x{height} {codec} ({decoder})")
}

/// `codec` (a [`codec_text`]) naming `decoder` instead, once frames show which decoder decodes them: a
/// hardware decoder that falls back to software (a 4:4:4 Stream the device cannot decode) is named at the
/// start by its first name. `None` when `codec` already names `decoder` or is not a [`codec_text`].
pub fn with_decoder(codec: &str, decoder: &str) -> Option<String> {
    let head = codec.strip_suffix(')')?;
    let (head, named) = head.rsplit_once(" (")?;
    (named != decoder).then(|| format!("{head} ({decoder})"))
}

/// Frames are decoded by `decoder`: `codec` (a [`codec_text`]) names it from now on, and so does `status` when
/// it was showing that codec text (another status, say a notice, is kept). `true` when the name changed.
pub fn follow_decoder(codec: &mut String, status: &mut String, decoder: &str) -> bool {
    let Some(text) = with_decoder(codec, decoder) else {
        return false;
    };
    if status == codec {
        *status = text.clone();
    }
    *codec = text;
    true
}

fn per_second(count: u32, window: Duration) -> f64 {
    if window.is_zero() {
        0.0
    } else {
        count as f64 / window.as_secs_f64()
    }
}

/// Counts for the current window; [`StatsCounter::take`] closes it.
#[derive(Clone, Debug, Default)]
pub struct StatsCounter {
    frames_received: u32,
    frames_decoded: u32,
    frames_dropped: u32,
    idr_requests: u32,
    idr_requests_for_loss: u32,
    audio_lost: u32,
    host_latency_sum: Duration,
    host_latency_count: u32,
    decode_sum: Duration,
    stages: StageCounter,
}

impl StatsCounter {
    /// A whole frame came in; `host_latency_tenths_ms` is the frame header's value (0 when unknown).
    pub fn frame_received(&mut self, host_latency_tenths_ms: u16) {
        self.frames_received += 1;
        if host_latency_tenths_ms > 0 {
            self.host_latency_sum += Duration::from_micros(u64::from(host_latency_tenths_ms) * 100);
            self.host_latency_count += 1;
        }
    }

    pub fn frame_decoded(&mut self, took: Duration) {
        self.frames_decoded += 1;
        self.decode_sum += took;
    }

    pub fn frame_dropped(&mut self) {
        self.frames_dropped += 1;
    }

    pub fn idr_requested(&mut self) {
        self.idr_requests += 1;
    }

    /// An IDR frame is asked for because the link lost packets.
    pub fn idr_requested_for_loss(&mut self) {
        self.idr_requested();
        self.idr_requests_for_loss += 1;
    }

    pub fn audio_lost(&mut self) {
        self.audio_lost += 1;
    }

    /// A frame spent `took` in `stage`.
    pub fn stage(&mut self, stage: Stage, took: Duration) {
        self.stages.add(stage, took);
    }

    /// A decoded frame was replaced by a newer one before the window showed it.
    pub fn frame_replaced(&mut self) {
        self.stages.frame_replaced();
    }

    /// The stats of the window that ends now, `window` long, with the link's `rtt`; starts a new window. The
    /// caller, who knows the link, sets [`StreamStats::link_gap`].
    pub fn take(&mut self, window: Duration, rtt: Duration) -> StreamStats {
        let avg = |sum: Duration, n: u32| if n == 0 { Duration::ZERO } else { sum / n };
        let stats = StreamStats {
            window,
            frames_received: self.frames_received,
            frames_decoded: self.frames_decoded,
            frames_dropped: self.frames_dropped,
            idr_requests: self.idr_requests,
            idr_requests_for_loss: self.idr_requests_for_loss,
            link_gap: false,
            rtt,
            host_latency: avg(self.host_latency_sum, self.host_latency_count),
            decode_time: avg(self.decode_sum, self.frames_decoded),
            audio_lost: self.audio_lost,
            stages: self.stages.stats(),
        };
        *self = StatsCounter::default();
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_averages_and_resets() {
        let mut c = StatsCounter::default();
        c.frame_received(50); // 5 ms
        c.frame_received(150); // 15 ms
        c.frame_received(0); // unknown: not averaged
        c.frame_decoded(Duration::from_millis(2));
        c.frame_decoded(Duration::from_millis(4));
        let s = c.take(Duration::from_millis(500), Duration::from_millis(10));
        assert_eq!(s.frames_received, 3);
        assert_eq!(s.received_fps(), 6.0);
        assert_eq!(s.decoded_fps(), 4.0);
        assert_eq!(s.host_latency, Duration::from_millis(10));
        assert_eq!(s.decode_time, Duration::from_millis(3));
        assert_eq!(s.latency(), Duration::from_millis(5 + 10 + 3));
        assert_eq!(
            c.take(Duration::from_secs(1), Duration::ZERO)
                .frames_received,
            0
        );
    }
}
