//! Sizing the jitter buffer to what the stream really needs, and keeping it there.
//!
//! Two things decide how much audio has to wait in the buffer:
//!
//! - **The device callback size.** PipeWire, PulseAudio and ALSA often pull 10-20 ms (a
//!   "quantum" of 512 or 1024 frames) in one callback, whatever buffer size was asked for. A
//!   callback that takes four packets at once needs four packets ready, plus the network's jitter.
//! - **Arrival jitter.** Each packet's delay is its arrival time minus where its sequence number
//!   puts it on the host's timeline; the spread of those delays over the last few seconds is how
//!   late a packet can come compared to the earliest.
//!
//! The target depth is callback + jitter + a margin, rounded up to whole packets and capped below
//! the most latency allowed. Then [`DriftControl`] keeps the buffer at that level while host and
//! device clocks drift apart: it watches the lowest level the buffer reaches just after each
//! callback (aiming for the margin) and plays a little faster or slower (at most [`AdaptiveConfig::max_rate_change`]) instead of skipping or
//! repeating whole packets.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::JitterConfig;
use crate::SAMPLE_RATE;

/// Limits for the adaptive buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdaptiveConfig {
    /// The most audio the buffer may hold, in milliseconds. The target stays at least one packet
    /// below it, so early packets have room before any is skipped.
    pub max_latency_ms: f32,
    /// Spare audio, in milliseconds, kept on top of callback size and jitter (at least one packet
    /// is always kept).
    pub margin_ms: f32,
    /// The largest change of playback speed used to follow clock drift, as a fraction (0.005 is
    /// 0.5 %, about a twelfth of a semitone).
    pub max_rate_change: f64,
}

impl Default for AdaptiveConfig {
    /// 40 ms at most, one packet of margin, speed within 0.5 %.
    fn default() -> Self {
        AdaptiveConfig {
            max_latency_ms: 40.0,
            margin_ms: 0.0,
            max_rate_change: 0.005,
        }
    }
}

/// How long arrival delays are remembered: the jitter estimate rises at once and falls after this.
const JITTER_WINDOW: Duration = Duration::from_secs(5);
/// Delays are kept as the lowest and highest in slices of this length.
const JITTER_SLICE: Duration = Duration::from_millis(500);

/// The spread of packet arrival delays over the last few seconds.
#[derive(Debug, Default)]
pub struct ArrivalJitter {
    /// Arrival time and sequence of the first packet: the reference for every delay.
    origin: Option<(Instant, i64)>,
    /// The highest sequence seen, extended past 16 bits.
    last_seq: i64,
    /// Delay of the newest packet, in nanoseconds.
    last_delay: i64,
    /// (start of slice, lowest delay, highest delay), in nanoseconds; newest last.
    slices: VecDeque<(Instant, i64, i64)>,
}

impl ArrivalJitter {
    /// Records packet `seq` arriving at `at`, for packets of `frame` length.
    pub fn record(&mut self, seq: u16, at: Instant, frame: Duration) {
        let Some((t0, s0)) = self.origin else {
            self.origin = Some((at, i64::from(seq)));
            self.last_seq = i64::from(seq);
            self.slices.push_back((at, 0, 0));
            return;
        };
        let delta = i64::from(seq.wrapping_sub(self.last_seq as u16) as i16);
        let ext = self.last_seq + delta;
        if delta.abs() > 1000 {
            // The host restarted the stream: start over.
            *self = ArrivalJitter::default();
            self.record(seq, at, frame);
            return;
        }
        let elapsed = at.saturating_duration_since(t0).as_nanos() as i64;
        let delay = elapsed - (ext - s0) * frame.as_nanos() as i64;
        if ext >= self.last_seq {
            self.last_seq = ext;
            self.last_delay = delay;
        }
        match self.slices.back_mut() {
            Some((start, lo, hi)) if at.saturating_duration_since(*start) < JITTER_SLICE => {
                *lo = (*lo).min(delay);
                *hi = (*hi).max(delay);
            }
            _ => self.slices.push_back((at, delay, delay)),
        }
        while self
            .slices
            .front()
            .is_some_and(|(start, ..)| at.saturating_duration_since(*start) > JITTER_WINDOW)
        {
            self.slices.pop_front();
        }
    }

    /// Stream time from the first packet to the newest, for packets of `frame` length.
    pub fn stream_time(&self, frame: Duration) -> Duration {
        let Some((_, s0)) = self.origin else {
            return Duration::ZERO;
        };
        frame * (self.last_seq - s0).max(0) as u32
    }

    /// How much later than the earliest (in the window) the newest packet came. Packets after it
    /// that are on time will bring this much audio more than its sequence suggests.
    pub fn lateness(&self) -> Duration {
        let lo = self.slices.iter().map(|s| s.1).min().unwrap_or(0);
        Duration::from_nanos((self.last_delay - lo).max(0) as u64)
    }

    /// How much later than the earliest a packet came in the window.
    pub fn spread(&self) -> Duration {
        let lo = self.slices.iter().map(|s| s.1).min().unwrap_or(0);
        let hi = self.slices.iter().map(|s| s.2).max().unwrap_or(0);
        Duration::from_nanos((hi - lo).max(0) as u64)
    }

    pub fn reset(&mut self) {
        *self = ArrivalJitter::default();
    }
}

/// Callbacks remembered for the callback size: the largest of these counts.
const CALLBACK_WINDOW: usize = 128;

/// The largest number of frames the device asked for in its recent callbacks.
#[derive(Debug, Default)]
pub struct CallbackSize {
    recent: VecDeque<usize>,
}

impl CallbackSize {
    pub fn record(&mut self, frames: usize) {
        if self.recent.len() == CALLBACK_WINDOW {
            self.recent.pop_front();
        }
        self.recent.push_back(frames);
    }

    /// Callbacks remembered (up to the window).
    pub fn count(&self) -> usize {
        self.recent.len()
    }

    pub fn frames(&self) -> usize {
        self.recent.iter().copied().max().unwrap_or(0)
    }
}

/// The spare frames kept on top of callback size and jitter: [`AdaptiveConfig::margin_ms`], at
/// least one packet. Half a packet was tried: the buffer then runs dry now and then while
/// following drift, as the lowest level of one half second does not bound the next.
pub fn margin_frames(config: &AdaptiveConfig, frame_samples: u32) -> f64 {
    (f64::from(config.margin_ms) * f64::from(SAMPLE_RATE) / 1000.0).max(f64::from(frame_samples))
}

/// The target and maximum depth for a callback of `callback_frames`, an arrival spread of
/// `jitter` and packets of `frame_samples`.
pub fn target_for(
    config: &AdaptiveConfig,
    frame_samples: u32,
    callback_frames: usize,
    jitter: Duration,
) -> JitterConfig {
    let frame = f64::from(frame_samples);
    let rate = f64::from(SAMPLE_RATE);
    let max_depth =
        ((f64::from(config.max_latency_ms) * rate / 1000.0 / frame).floor() as u32).max(2);
    let want =
        callback_frames as f64 + jitter.as_secs_f64() * rate + margin_frames(config, frame_samples);
    let target = ((want / frame).ceil() as u32).clamp(1, max_depth - 1);
    JitterConfig {
        target_depth: target,
        max_depth,
    }
}

/// Output frames over which the lowest buffer level is taken before the speed is adjusted.
const DRIFT_WINDOW_FRAMES: usize = SAMPLE_RATE as usize / 2;

/// Follows slow clock drift between host and device by nudging the playback speed.
#[derive(Debug)]
pub struct DriftControl {
    max_change: f64,
    /// Frames the buffer should still hold at its lowest, just after a callback.
    setpoint: f64,
    /// Frames consumed per frame played: above 1 drains the buffer, below 1 lets it fill.
    rate: f64,
    /// The slow part of the speed change: the clock drift learnt so far.
    drift: f64,
    /// One packet, in frames: errors are measured in packets.
    packet: f64,
    lowest: f64,
    window: usize,
}

impl DriftControl {
    pub fn new(max_change: f64, setpoint_frames: f64, packet_frames: u32) -> Self {
        DriftControl {
            max_change,
            setpoint: setpoint_frames,
            rate: 1.0,
            drift: 0.0,
            packet: f64::from(packet_frames.max(1)),
            lowest: f64::INFINITY,
            window: 0,
        }
    }

    /// The speed to play at.
    pub fn rate(&self) -> f64 {
        self.rate
    }

    /// Records the buffer level (in frames) just after a callback that played `frames`.
    pub fn observe(&mut self, level: f64, frames: usize) {
        self.lowest = self.lowest.min(level);
        self.window += frames;
        if self.window < DRIFT_WINDOW_FRAMES {
            return;
        }
        // Proportional and integral, on the error in packets: a lasting error teaches the drift,
        // and the proportional part brings the level back. The lowest level of a window still
        // moves with the network's jitter, so both gains stay small.
        let error = (self.lowest - self.setpoint) / self.packet;
        let max = self.max_change;
        self.drift = (self.drift + error * max / 16.0).clamp(-max, max);
        self.rate = 1.0 + (self.drift + error * max / 2.0).clamp(-max, max);
        self.restart_window();
    }

    /// Starts the window over (after an underrun or a restart), keeping the speed.
    pub fn restart_window(&mut self) {
        self.lowest = f64::INFINITY;
        self.window = 0;
    }

    pub fn reset(&mut self) {
        self.rate = 1.0;
        self.drift = 0.0;
        self.restart_window();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_covers_callback_jitter_and_a_packet() {
        let c = AdaptiveConfig::default();
        // 20 ms callback, no jitter: 4 packets + 1 margin.
        let t = target_for(&c, 240, 960, Duration::ZERO);
        assert_eq!((t.target_depth, t.max_depth), (5, 8));
        // 1024 frames (21.3 ms) + 3 ms: 24.3 + 5 = 29.3 ms -> 6 packets.
        let t = target_for(&c, 240, 1024, Duration::from_millis(3));
        assert_eq!(t.target_depth, 6);
        // Never at or above the maximum.
        let t = target_for(&c, 240, 4096, Duration::from_millis(50));
        assert_eq!(t.target_depth, 7);
    }

    #[test]
    fn spread_follows_late_packets_and_wraps() {
        let mut j = ArrivalJitter::default();
        let t0 = Instant::now();
        let frame = Duration::from_millis(5);
        for i in 0..20u16 {
            let late = if i == 7 { 6 } else { 0 };
            j.record(
                65530u16.wrapping_add(i),
                t0 + frame * u32::from(i) + Duration::from_millis(late),
                frame,
            );
        }
        assert_eq!(j.spread(), Duration::from_millis(6));
    }

    #[test]
    fn drift_control_speeds_up_when_too_full() {
        let mut d = DriftControl::new(0.005, 240.0, 240);
        for _ in 0..30 {
            d.observe(480.0, 960);
        }
        assert!(d.rate() > 1.0 && d.rate() <= 1.005, "{}", d.rate());
        for _ in 0..30 {
            d.observe(100.0, 960);
        }
        assert!(d.rate() < 1.0, "{}", d.rate());
    }
}
