//! A link that carries less than the Stream's bitrate.
//!
//! The Host sends at the bitrate it was asked for, whatever the link carries. When that is too much, some packets of
//! nearly every frame are lost, more than FEC can rebuild, the IDR frames asked for among them: the picture stands
//! still for as long as the Stream runs (B72). The Host cannot change the bitrate of a running Stream, so the Stream
//! is set up again at half of it, and again while that is still too much.
//!
//! A gap in the link (a Wi-Fi roam) looks the same for some seconds after it: video arrives again, but the IDR
//! requests are still held up on their way to the Host (B134). A lower bitrate does not help there, so after a gap
//! the picture gets longer to come back (B133).

use crate::stats::StreamStats;

/// Fewer decoded frames per second than this, with IDR frames asked for because of loss, is a picture that stands still. A Host with
/// nothing new to show also sends few frames, but then none is lost.
pub const STANDS_STILL_FPS: f64 = 10.0;

/// So many windows of statistics (a second each) in a row before the bitrate is halved: a short gap in the link
/// heals by itself, and starting again takes about a second.
pub const SLOW_WINDOWS: u32 = 3;

/// The same after a gap in the link: requests were held for up to 5 s after one (B134). A link that is too slow as
/// well is still found.
pub const SLOW_WINDOWS_AFTER_GAP: u32 = 8;

/// The bitrate is not lowered below this.
pub const LEAST_KBPS: u32 = 2_000;

/// Watches one Stream, also over its restarts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlowLink {
    /// Windows in a row in which the picture stood still.
    still: u32,
    /// The link had a gap just before the picture stood still, or since.
    after_gap: bool,
    /// The most the link is thought to carry, once it was too slow.
    most_kbps: Option<u32>,
}

impl SlowLink {
    /// The bitrate to ask the Host for, where `kbps` is what the settings give.
    pub fn bitrate(&self, kbps: u32) -> u32 {
        self.most_kbps.map_or(kbps, |most| most.min(kbps))
    }

    /// The statistics of one window of the Stream, which was asked for at `kbps`. True: the link is too slow for it,
    /// so set the Stream up again; [`SlowLink::bitrate`] is lower from now on.
    pub fn window(&mut self, stats: &StreamStats, kbps: u32) -> bool {
        let still = stats.idr_requests_for_loss > 0 && stats.decoded_fps() < STANDS_STILL_FPS;
        if still {
            self.still += 1;
            self.after_gap |= stats.link_gap;
        } else {
            self.still = 0;
            self.after_gap = stats.link_gap;
        }
        let enough = if self.after_gap { SLOW_WINDOWS_AFTER_GAP } else { SLOW_WINDOWS };
        if self.still < enough || kbps <= LEAST_KBPS {
            return false;
        }
        self.still = 0;
        self.after_gap = false;
        self.most_kbps = Some((kbps / 2).max(LEAST_KBPS));
        true
    }
}
