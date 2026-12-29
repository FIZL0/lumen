//! Getting a frame request to the Host promptly after a short gap in the link (a Wi-Fi roam, B134).
//!
//! ENet sends a lost reliable packet again after a wait that doubles each time, so after a gap it can stay silent
//! for about as long as the gap lasted. The Host's ENet also delivers a channel's reliable packets in order, so
//! every later request on that channel waits behind the lost one, and then all come at once.
//!
//! [`LinkGap`] sees a gap by the Host's silence: the Client pings it every 100 ms, so a live Host answers that
//! often. At the first answer after a gap, frame requests move to a channel that nothing lost can hold up, and a
//! request that may have been lost in the gap is sent again there. The Host takes any message on any channel.

use std::time::{Duration, Instant};

use crate::control::channel;

/// A Host silent for this long (three pings) has had a gap in its link. A request lost in a shorter gap is sent
/// again by ENet within about this time anyway.
pub const GAP: Duration = Duration::from_millis(300);

/// A Host silent for this long has had a gap that the picture may need some seconds to come back from. Longer than
/// [`GAP`], as a link that is only too slow loses a few answers in a row too.
pub const LONG_GAP: Duration = Duration::from_secs(1);

/// The channels frame requests take in turn, one gap after another. The rest are not used by lumen for anything.
const REQUEST_CHANNELS: [u8; 8] = [channel::URGENT, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c];

/// Watches for gaps in the link, and says which channel frame requests go on.
#[derive(Debug)]
pub struct LinkGap {
    last_heard: Instant,
    last_request: Option<Instant>,
    /// The end of the last silence of [`LONG_GAP`] or more.
    long_gap_ended: Option<Instant>,
    /// Index into [`REQUEST_CHANNELS`].
    current: usize,
}

impl LinkGap {
    pub fn new(now: Instant) -> Self {
        LinkGap { last_heard: now, last_request: None, long_gap_ended: None, current: 0 }
    }

    /// The channel for frame requests now.
    pub fn channel(&self) -> u8 {
        REQUEST_CHANNELS[self.current]
    }

    /// When the Host was last silent for [`LONG_GAP`] or more: `now` while it still is.
    pub fn last_long_gap(&self, now: Instant) -> Option<Instant> {
        if now.saturating_duration_since(self.last_heard) >= LONG_GAP { Some(now) } else { self.long_gap_ended }
    }

    /// Call when an IDR frame is requested.
    pub fn requested(&mut self, now: Instant) {
        self.last_request = Some(now);
    }

    /// Call when anything came from the Host. True when that ends a gap in which an IDR request may have been lost:
    /// send it again, on the new [`channel`](Self::channel).
    pub fn heard(&mut self, now: Instant) -> bool {
        let before = std::mem::replace(&mut self.last_heard, now);
        if now.saturating_duration_since(before) < GAP {
            return false;
        }
        if now.saturating_duration_since(before) >= LONG_GAP {
            self.long_gap_ended = Some(now);
        }
        self.current = (self.current + 1) % REQUEST_CHANNELS.len();
        // The Host's last answer may have been on its way when the link broke, so a request from shortly before
        // that answer may be lost too.
        // Each request is sent again only once: on a link with gap after gap, more IDR frames would only add load.
        self.last_request.take().is_some_and(|at| at + GAP >= before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn a_link_without_a_gap_keeps_its_channel() {
        let start = Instant::now();
        let mut gap = LinkGap::new(start);
        gap.requested(start);
        for i in 1..50 {
            assert!(!gap.heard(start + i * 100 * MS));
        }
        assert_eq!(gap.channel(), channel::URGENT);
    }

    #[test]
    fn a_request_lost_in_a_gap_is_sent_again_once_on_another_channel() {
        let start = Instant::now();
        let mut gap = LinkGap::new(start);
        gap.requested(start + 500 * MS);
        assert!(gap.heard(start + 1000 * MS));
        assert_ne!(gap.channel(), channel::URGENT);
        assert!(!gap.heard(start + 1001 * MS));
        assert!(!gap.heard(start + 1500 * MS), "the same request, after a second gap");
    }

    #[test]
    fn a_long_gap_is_known_while_it_lasts_and_after_it() {
        let start = Instant::now();
        let mut gap = LinkGap::new(start);
        gap.heard(start + 900 * MS);
        assert_eq!(gap.last_long_gap(start + 1800 * MS), None, "two silences, each too short");
        assert_eq!(gap.last_long_gap(start + 1900 * MS), Some(start + 1900 * MS));
        gap.heard(start + 2100 * MS);
        gap.heard(start + 2200 * MS);
        assert_eq!(gap.last_long_gap(start + 2300 * MS), Some(start + 2100 * MS));
    }

    #[test]
    fn a_request_from_long_before_the_gap_is_not_sent_again() {
        let start = Instant::now();
        let mut gap = LinkGap::new(start);
        gap.requested(start);
        for i in 1..=10 {
            gap.heard(start + i * 100 * MS);
        }
        assert!(!gap.heard(start + 2000 * MS));
        assert_ne!(gap.channel(), channel::URGENT, "a later request still gets a free channel");
    }
}
