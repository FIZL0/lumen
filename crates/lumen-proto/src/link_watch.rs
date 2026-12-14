//! Telling a lost Stream from a slow one after lumen itself was starved of CPU.
//!
//! The Host's ENet drops a Client that does not acknowledge it for a while (ENet's default minimum is 5 s; newer
//! Sunshine waits up to its `ping_timeout`). When all of lumen is starved for that long, the Host ends the Stream
//! without a word, and ignores what lumen sends afterwards. lumen's own ENet timeout (10 s, as Moonlight's) would
//! only notice 10 s later, and until then the Stream shows no picture and plays no sound.
//!
//! [`LinkWatch`] watches the control thread's own polling, which normally comes round every millisecond or two.
//! A slow poll (a gap of [`SLOW_POLL`] or more) is time lumen did not run. The Client pings the Host every 100 ms
//! on a reliable channel, so a live Host answers within a round trip, and hearing from it clears the tally. When
//! lumen has not run for [`HOST_MAY_DROP`] in all since it last heard from the Host, and the Host stays silent
//! for [`SILENCE_AFTER_STALL`] after lumen runs again, the Host has dropped the Stream.
//!
//! A network outage without a stall is left to ENet's own timeout.

use std::time::{Duration, Instant};

/// A gap between two polls this long counts as time lumen did not run.
pub const SLOW_POLL: Duration = Duration::from_millis(50);
/// A gap this long is reported as a stall (and logged).
pub const STALL_LOGGED: Duration = Duration::from_secs(1);
/// Not running this long, in all, may have made the Host drop the peer: ENet's default minimum timeout is 5 s,
/// and the margin covers the Host's timer starting before lumen's stall did.
pub const HOST_MAY_DROP: Duration = Duration::from_secs(3);
/// After such a stall, a Host that sends nothing for this long while lumen runs has dropped the peer.
pub const SILENCE_AFTER_STALL: Duration = Duration::from_secs(2);

/// Watches the control thread's polls and what it hears from the Host.
#[derive(Debug)]
pub struct LinkWatch {
    last_poll: Instant,
    /// Time lumen did not run since it last heard from the Host.
    starved: Duration,
    /// When the last slow poll came.
    last_slow: Option<Instant>,
}

/// What [`LinkWatch::poll`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkState {
    /// Nothing to report.
    Fine,
    /// lumen did not run for this long and has just come back.
    Stalled(Duration),
    /// lumen did not run for `stalled` in all, and the Host has said nothing since: it dropped the Stream.
    Lost { stalled: Duration },
}

impl LinkWatch {
    pub fn new(now: Instant) -> Self {
        LinkWatch {
            last_poll: now,
            starved: Duration::ZERO,
            last_slow: None,
        }
    }

    /// Call at the top of every poll, before reading the socket, with the poll's time.
    pub fn poll(&mut self, now: Instant) -> LinkState {
        let gap = now.saturating_duration_since(self.last_poll);
        self.last_poll = now;
        if gap >= SLOW_POLL {
            self.starved += gap;
            self.last_slow = Some(now);
        }
        if self.starved >= HOST_MAY_DROP
            && self
                .last_slow
                .is_some_and(|t| now.saturating_duration_since(t) >= SILENCE_AFTER_STALL)
        {
            return LinkState::Lost {
                stalled: self.starved,
            };
        }
        if gap >= STALL_LOGGED {
            LinkState::Stalled(gap)
        } else {
            LinkState::Fine
        }
    }

    /// Call after reading the socket, with the same time as [`poll`](Self::poll) and whether any datagram from
    /// the Host came in this poll. What comes in a slow poll may have waited in the socket since before the
    /// stall, so only a later poll's datagrams show that the Host is still there.
    pub fn heard(&mut self, heard: bool, now: Instant) {
        if heard && self.last_slow != Some(now) {
            self.starved = Duration::ZERO;
        }
    }
}
