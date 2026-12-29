//! The two ways out of a Stream: End Stream closes the Host's app too, Disconnect leaves it open, so the next Stream
//! goes on where this one stopped.

use lumen_input::Action;

use crate::session::{AfterStream, SessionEvent};

/// How the person left the Stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// End Stream: the Host closes the app (`/cancel`).
    End,
    /// Disconnect: the app stays open on the Host.
    Disconnect,
}

impl Leave {
    /// The way out `action` takes; `None` for an action that stays in the Stream.
    pub fn by(action: Action) -> Option<Leave> {
        match action {
            Action::Quit => Some(Leave::End),
            Action::Disconnect => Some(Leave::Disconnect),
            _ => None,
        }
    }

    /// Whether the Host closes its app: what [`crate::session::Session::stop`] takes.
    pub fn quits_app(self) -> bool {
        self == Leave::End
    }

    /// What follows once the session the person left has ended with `event`: never a restart.
    pub fn after(self, event: &SessionEvent) -> AfterStream {
        AfterStream::End(match event {
            SessionEvent::Ended(Err(why)) => Some(why.clone()),
            _ => None,
        })
    }

    /// The Stream's status until its session has ended.
    pub fn status(self) -> &'static str {
        match self {
            Leave::End => "Ending the Stream…",
            Leave::Disconnect => "Disconnecting…",
        }
    }
}
