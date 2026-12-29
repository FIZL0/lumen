//! A Stream while its phone shows another app, or is locked (iOS), and what happens to it on the way back.
//!
//! iOS stops an app in the back within a second or so, and closes its sockets when it likes. The Host hears nothing
//! more and ends the Stream after its own timeout, so the Stream is over by the time the person is back. Seen on an
//! iPhone 15 Pro (B71): after 10 s lumen noticed 2 s after the return, and blamed a busy computer; after 2 min it
//! found its sockets closed and went to the Host list with "the video stream stopped".
//!
//! So lumen starts the Stream again as soon as it is in the front, without waiting to find out. It goes on as it was
//! only after a moment away, too short for the Host to have ended it.

use std::time::{Duration, Instant, SystemTime};

use crate::session::SessionEvent;

/// Away for less than this, the Host still has the Stream (see `lumen_proto::link_watch`), and it goes on.
pub const GOES_ON_WITHIN: Duration = lumen_proto::link_watch::HOST_MAY_DROP;
/// A Stream that went on after a moment away and ends within this ended because of it: iOS had closed its sockets.
pub const ENDED_BY_IT_WITHIN: Duration = Duration::from_secs(5);

/// What to do with the Stream when a session ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnEnd {
    /// lumen is in the back: leave the Stream as it is, and start it again on the way back.
    Wait,
    /// It ended because lumen was in the back: start it again now.
    StartAgain,
    /// The back has nothing to do with it.
    AsUsual,
}

/// The session of the Stream on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionNow {
    Runs,
    Ended,
    /// The person pressed End Stream or Disconnect, and it is still ending: it must not come back.
    AskedToEnd,
}

/// Whether lumen is in the back, and whether it has just come from there.
#[derive(Clone, Debug, Default)]
pub struct Background {
    /// The wall clock: the clock behind `Instant` stands still while an iPhone sleeps.
    left_at: Option<SystemTime>,
    /// Back from a moment away with the Stream still going: until then an end counts as the back's doing, once.
    ended_by_it_until: Option<Instant>,
}

impl Background {
    /// lumen went to the back.
    pub fn left(&mut self, now: SystemTime) {
        self.left_at.get_or_insert(now);
        self.ended_by_it_until = None;
    }

    pub fn is_away(&self) -> bool {
        self.left_at.is_some()
    }

    /// lumen is in the front again. True when its Stream must be started again.
    pub fn back(&mut self, now: SystemTime, at: Instant, session: SessionNow) -> bool {
        let Some(left_at) = self.left_at.take() else {
            // The front it was opened to.
            return false;
        };
        if session == SessionNow::AskedToEnd {
            return false;
        }
        // A wall clock set back meanwhile says nothing: count that as long.
        let long = now
            .duration_since(left_at)
            .map_or(true, |away| away >= GOES_ON_WITHIN);
        let again = long || session == SessionNow::Ended;
        self.ended_by_it_until = (!again).then(|| at + ENDED_BY_IT_WITHIN);
        again
    }

    /// The Stream's session ended with `event`. An end the person asked for (`asked`) is always as usual.
    pub fn on_end(&mut self, event: &SessionEvent, asked: bool, at: Instant) -> OnEnd {
        if asked || matches!(event, SessionEvent::Ended(Ok(()))) {
            return OnEnd::AsUsual;
        }
        if self.left_at.is_some() {
            return OnEnd::Wait;
        }
        match self.ended_by_it_until.take() {
            Some(until) if at < until => OnEnd::StartAgain,
            _ => OnEnd::AsUsual,
        }
    }
}
