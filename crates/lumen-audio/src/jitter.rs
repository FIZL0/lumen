//! A small jitter buffer: puts audio packets back in sequence order, drops late and duplicate ones,
//! marks gaps for concealment, and keeps its depth between a target and a maximum so latency stays
//! low.
//!
//! Packets carry 16-bit RTP sequence numbers, which wrap; the buffer extends them to 64 bits
//! internally. The playback side calls [`JitterBuffer::pop`] once per packet duration.

use std::collections::BTreeMap;

/// How deep the buffer runs, in packets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JitterConfig {
    /// Packets to collect before playback starts (and starts again after running dry).
    pub target_depth: u32,
    /// Most packets to hold; beyond this the oldest are skipped back down to `target_depth`.
    pub max_depth: u32,
}

impl JitterConfig {
    /// A buffer of about `target_ms` (at least one packet) that never holds more than `max_ms`, for
    /// packets of `frame_ms`.
    pub fn for_latency(frame_ms: f32, target_ms: f32, max_ms: f32) -> Self {
        let target = (target_ms / frame_ms).round().max(1.0) as u32;
        let max = ((max_ms / frame_ms).floor() as u32).max(target + 1);
        JitterConfig {
            target_depth: target,
            max_depth: max,
        }
    }
}

impl Default for JitterConfig {
    /// 20 ms target, 40 ms at most, for Sunshine's 5 ms packets.
    fn default() -> Self {
        JitterConfig::for_latency(5.0, 20.0, 40.0)
    }
}

/// What happened to a pushed packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushOutcome {
    /// Stored for playback.
    Accepted,
    /// Already stored; ignored.
    Duplicate,
    /// Its turn has passed (played or concealed already); dropped.
    Late,
    /// Stored, but the buffer was over its maximum, so this many older packet slots were skipped.
    Overflow { skipped: u32 },
    /// Far from the expected sequence (the host restarted the stream): the buffer started over.
    Resync,
}

/// What to play next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Playout {
    /// The next packet, in order.
    Packet(Vec<u8>),
    /// The next packet is missing (later ones are here): conceal one packet's worth.
    Missing,
    /// The buffer just ran dry; it collects `target_depth` packets again before playing.
    Underrun,
    /// Still collecting packets before playback (re)starts.
    Buffering,
}

/// Counters since the buffer was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JitterStats {
    pub accepted: u64,
    pub duplicates: u64,
    pub late: u64,
    /// Gaps handed out as [`Playout::Missing`].
    pub concealed: u64,
    /// Packet slots skipped once playback has started, to bring the depth back down (an audible
    /// jump).
    pub skipped: u64,
    /// Packet slots dropped before playback first started, to start at the target depth; nothing
    /// of the stream had been heard yet.
    pub trimmed: u64,
    pub underruns: u64,
    pub resyncs: u64,
}

/// A jump further than this from the expected sequence restarts the buffer.
const RESYNC_DISTANCE: i64 = 1000;

/// Packets in sequence, all far behind the expected one, that it takes to restart the buffer;
/// fewer are stray old packets and are dropped as late.
const RESYNC_CONFIRM: u32 = 3;

/// Where 64-bit sequence numbers start, so early packets can sit before the first one.
const BASE: u64 = 1 << 32;

pub struct JitterBuffer {
    config: JitterConfig,
    packets: BTreeMap<u64, Vec<u8>>,
    /// The next sequence to play, once playback has started at least once.
    next: Option<u64>,
    /// Highest sequence seen, the reference for extending new ones.
    highest: Option<u64>,
    playing: bool,
    stats: JitterStats,
    /// The last far-behind sequence and how many came in a row, to tell a restart from strays.
    far_behind: Option<(u16, u32)>,
}

impl JitterBuffer {
    pub fn new(config: JitterConfig) -> Self {
        JitterBuffer {
            config,
            packets: BTreeMap::new(),
            next: None,
            highest: None,
            playing: false,
            stats: JitterStats::default(),
            far_behind: None,
        }
    }

    pub fn config(&self) -> JitterConfig {
        self.config
    }

    pub fn stats(&self) -> JitterStats {
        self.stats
    }

    /// True while playback runs (between the first full buffer and an underrun).
    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Packet slots from the next one to play up to the newest held (gaps count).
    pub fn depth(&self) -> u32 {
        let Some((&last, _)) = self.packets.last_key_value() else {
            return 0;
        };
        let first = self.start().unwrap_or(last);
        (last + 1).saturating_sub(first) as u32
    }

    /// Changes the target and maximum depth while running (the adaptive stream resizes the buffer
    /// to the device and the network). Held packets stay; a smaller maximum takes effect at the
    /// next push.
    pub fn set_config(&mut self, config: JitterConfig) {
        self.config = config;
    }

    /// Packets ready to play in a row from the next one, up to the first gap.
    pub fn ready(&self) -> u32 {
        let Some(mut want) = self.start() else {
            return 0;
        };
        let mut n = 0;
        for &k in self.packets.range(want..).map(|(k, _)| k) {
            if k != want {
                break;
            }
            n += 1;
            want += 1;
        }
        n
    }

    /// Before playback first starts (or after [`JitterBuffer::clear`]), drops the oldest packet
    /// slots so at most `depth` remain, and returns how many were dropped. This only trims
    /// start-up latency: nothing of the stream has been heard yet, so it is counted as trimmed,
    /// not skipped. Does nothing once playback has started, even after an underrun: dropping
    /// then would skip audio in the middle of the stream.
    pub fn trim_to(&mut self, depth: u32) -> u32 {
        if self.next.is_some() || self.depth() <= depth.max(1) {
            return 0;
        }
        let last = *self.packets.last_key_value().expect("depth > 0").0;
        let new_start = last + 1 - u64::from(depth.max(1));
        let old_start = self.start().expect("not empty");
        self.packets = self.packets.split_off(&new_start);
        let trimmed = (new_start - old_start) as u32;
        self.stats.trimmed += u64::from(trimmed);
        trimmed
    }

    /// Packets actually held.
    pub fn len(&self) -> usize {
        self.packets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.packets.is_empty()
    }

    /// Forgets everything (stream restart).
    pub fn clear(&mut self) {
        self.packets.clear();
        self.next = None;
        self.highest = None;
        self.playing = false;
        self.far_behind = None;
    }

    fn start(&self) -> Option<u64> {
        self.next
            .or_else(|| self.packets.first_key_value().map(|(&k, _)| k))
    }

    fn extend(&self, seq: u16) -> u64 {
        let reference = self.next.or(self.highest).unwrap_or(BASE + u64::from(seq));
        let delta = i64::from(seq.wrapping_sub(reference as u16) as i16);
        (reference as i64 + delta) as u64
    }

    /// Stores the packet with RTP sequence number `seq`.
    pub fn push(&mut self, seq: u16, payload: Vec<u8>) -> PushOutcome {
        let mut outcome = PushOutcome::Accepted;
        let mut ext = self.extend(seq);
        let reference = self.next.or(self.highest);
        let distance = reference.map_or(0, |r| ext as i64 - r as i64);
        if distance < -RESYNC_DISTANCE {
            // Far behind: a stray old packet, unless a run of them in sequence says the host
            // restarted the stream lower down.
            let run = match self.far_behind {
                Some((last, n)) if seq == last.wrapping_add(1) => n + 1,
                _ => 1,
            };
            if run < RESYNC_CONFIRM {
                self.far_behind = Some((seq, run));
                self.stats.late += 1;
                return PushOutcome::Late;
            }
        }
        self.far_behind = None;
        if distance.abs() > RESYNC_DISTANCE {
            self.clear();
            self.stats.resyncs += 1;
            ext = BASE + u64::from(seq);
            outcome = PushOutcome::Resync;
        }
        if self.next.is_some_and(|n| ext < n) {
            self.stats.late += 1;
            return PushOutcome::Late;
        }
        if self.packets.contains_key(&ext) {
            self.stats.duplicates += 1;
            return PushOutcome::Duplicate;
        }
        self.packets.insert(ext, payload);
        self.stats.accepted += 1;
        self.highest = Some(self.highest.map_or(ext, |h| h.max(ext)));

        if self.depth() > self.config.max_depth {
            let last = *self.packets.last_key_value().expect("just inserted").0;
            let new_start = last + 1 - u64::from(self.config.target_depth);
            let old_start = self.start().expect("not empty");
            let skipped = (new_start - old_start) as u32;
            self.packets = self.packets.split_off(&new_start);
            if self.next.is_some() {
                self.next = Some(new_start);
            }
            // Before the first playback nothing is lost to the listener; after it started (also
            // while rebuffering after an underrun) these are audio skipped.
            if self.next.is_some() {
                self.stats.skipped += u64::from(skipped);
            } else {
                self.stats.trimmed += u64::from(skipped);
            }
            if outcome == PushOutcome::Accepted {
                outcome = PushOutcome::Overflow { skipped };
            }
        }
        outcome
    }

    /// What to play for the next packet duration.
    pub fn pop(&mut self) -> Playout {
        if !self.playing {
            if self.packets.is_empty() || self.depth() < self.config.target_depth {
                return Playout::Buffering;
            }
            self.playing = true;
            if self.next.is_none() {
                self.next = self.start();
            }
        }
        if self.packets.is_empty() {
            self.playing = false;
            self.stats.underruns += 1;
            return Playout::Underrun;
        }
        let next = self.next.expect("set when playback starts");
        self.next = Some(next + 1);
        match self.packets.remove(&next) {
            Some(p) => Playout::Packet(p),
            None => {
                self.stats.concealed += 1;
                Playout::Missing
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_latency_rounds_to_packets() {
        let c = JitterConfig::for_latency(5.0, 20.0, 40.0);
        assert_eq!((c.target_depth, c.max_depth), (4, 8));
        let c = JitterConfig::for_latency(10.0, 5.0, 10.0);
        assert_eq!((c.target_depth, c.max_depth), (1, 2));
    }

    #[test]
    fn extend_wraps() {
        let mut j = JitterBuffer::new(JitterConfig {
            target_depth: 1,
            max_depth: 8,
        });
        j.push(65535, vec![1]);
        assert_eq!(j.push(0, vec![2]), PushOutcome::Accepted);
        assert_eq!(j.depth(), 2);
    }
}
