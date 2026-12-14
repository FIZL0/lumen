//! Stream statistics: frame rates and the parts of latency, counted over one-second windows.

use std::time::Duration;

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
    /// Control link round trip (ENet's estimate).
    pub rtt: Duration,
    /// The Host's capture and encode time, averaged over the window.
    pub host_latency: Duration,
    /// Decode time per frame, averaged over the window.
    pub decode_time: Duration,
    /// Audio packets the Host's FEC could not rebuild.
    pub audio_lost: u32,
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

    /// Loss: the share of received frames that were dropped (after a lost packet the frames that refer to the
    /// lost one are dropped until an IDR frame comes), in percent. 0 when no frame came.
    pub fn loss_percent(&self) -> f64 {
        if self.frames_received == 0 {
            0.0
        } else {
            f64::from(self.frames_dropped.min(self.frames_received)) * 100.0
                / f64::from(self.frames_received)
        }
    }

    /// The one-line step of the stats overlay: `fps · ping · loss · decode ms`.
    pub fn one_line(&self) -> String {
        format!(
            "{:.0} fps · {} ms ping · {:.1}% loss · {:.1} ms decode",
            self.decoded_fps(),
            self.rtt.as_millis(),
            self.loss_percent(),
            self.decode_time.as_secs_f64() * 1000.0,
        )
    }

    /// The full step of the stats overlay: the one line, and under it the codec, bitrate, Host ms (capture and
    /// encode on the Host) and drops.
    pub fn full(&self, stream: &StreamInfo) -> String {
        format!(
            "{}\n{} · {:.1} Mbps · {:.1} ms Host · {} dropped",
            self.one_line(),
            stream.codec,
            f64::from(stream.bitrate_kbps) / 1000.0,
            self.host_latency.as_secs_f64() * 1000.0,
            self.frames_dropped,
        )
    }
}

/// What the full stats overlay names about the Stream itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StreamInfo {
    /// The codec the Host sends, such as `HEVC`.
    pub codec: String,
    /// The bitrate asked of the Host.
    pub bitrate_kbps: u32,
}

/// The steps of the stats overlay (docs/ux.md): off, one line, full. The stats Key combo and the three-finger
/// swipe up go to the next step, and from full back to off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatsView {
    #[default]
    Off,
    /// fps · ping · loss · decode ms.
    OneLine,
    /// The one line, plus codec, bitrate, Host ms and drops.
    Full,
}

impl StatsView {
    /// The step after this one.
    pub fn next(self) -> StatsView {
        match self {
            StatsView::Off => StatsView::OneLine,
            StatsView::OneLine => StatsView::Full,
            StatsView::Full => StatsView::Off,
        }
    }

    /// The overlay's text at this step; `None` when off.
    pub fn text(self, stats: &StreamStats, stream: &StreamInfo) -> Option<String> {
        match self {
            StatsView::Off => None,
            StatsView::OneLine => Some(stats.one_line()),
            StatsView::Full => Some(stats.full(stream)),
        }
    }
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
    audio_lost: u32,
    host_latency_sum: Duration,
    host_latency_count: u32,
    decode_sum: Duration,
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

    pub fn audio_lost(&mut self) {
        self.audio_lost += 1;
    }

    /// The stats of the window that ends now, `window` long, with the link's `rtt`; starts a new window.
    pub fn take(&mut self, window: Duration, rtt: Duration) -> StreamStats {
        let avg = |sum: Duration, n: u32| if n == 0 { Duration::ZERO } else { sum / n };
        let stats = StreamStats {
            window,
            frames_received: self.frames_received,
            frames_decoded: self.frames_decoded,
            frames_dropped: self.frames_dropped,
            idr_requests: self.idr_requests,
            rtt,
            host_latency: avg(self.host_latency_sum, self.host_latency_count),
            decode_time: avg(self.decode_sum, self.frames_decoded),
            audio_lost: self.audio_lost,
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
