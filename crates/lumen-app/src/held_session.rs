//! A Host that still holds the session of an earlier connect which never became a Stream. Sunshine and Apollo keep
//! one until their ping timeout, 10 s by default, and silently ignore every `/launch` and `/resume` meanwhile: they
//! answer RTSP with the earlier connect's key. So a new connect waits, and then gives the Host its own key again.

use std::time::{Duration, Instant};

use lumen_proto::rtsp::RtspError;

/// Time between two looks at whether the Host has let go.
pub const LOOK_AGAIN_AFTER: Duration = Duration::from_millis(500);
/// The longest wait: the Hosts' default ping timeout, and some time to spare.
pub const LETS_GO_WITHIN: Duration = Duration::from_secs(15);

/// What to do about an RTSP error, after [`LOOK_AGAIN_AFTER`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    /// The Host still holds the earlier session: only try RTSP again.
    Rtsp,
    /// The Host let go of it, and holds none now: `/resume` first, so that it takes this connect's key.
    Resume,
}

/// Follows one connect's RTSP errors.
#[derive(Debug, Default)]
pub struct HeldSession {
    /// When the Host was first found to hold an earlier session.
    since: Option<Instant>,
    /// The Host closed the first connection unread, and was sent a `/resume` for it.
    resumed_at_once: bool,
}

impl HeldSession {
    /// The Host was found to hold an earlier session.
    pub fn waiting(&self) -> bool {
        self.since.is_some()
    }

    /// What to do about this error; `None` when it has nothing to do with a held session, or the wait is over.
    pub fn after(&mut self, error: &RtspError, now: Instant) -> Option<Again> {
        if self.since.is_none() && !self.resumed_at_once && closed_unread(error) {
            // It let go just after it ignored this connect's `/launch`. Once only: another cause stays an error.
            self.resumed_at_once = true;
            return Some(Again::Resume);
        }
        let again = match error {
            RtspError::Decrypt => Again::Rtsp,
            // Without a session the Host closes the connection unread.
            RtspError::Io { .. } if self.since.is_some() => Again::Resume,
            _ => return None,
        };
        let since = *self.since.get_or_insert_with(|| {
            tracing::info!("the Host still holds an earlier connect's session; waiting until it lets go");
            now
        });
        (now.duration_since(since) < LETS_GO_WITHIN).then_some(again)
    }
}

/// The Host closed the connection of the first RTSP message without an answer.
fn closed_unread(error: &RtspError) -> bool {
    use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
    matches!(error, RtspError::Io { step: "OPTIONS", source }
        if matches!(source.kind(), BrokenPipe | ConnectionAborted | ConnectionReset | UnexpectedEof))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed() -> RtspError {
        RtspError::Io { step: "OPTIONS", source: std::io::ErrorKind::UnexpectedEof.into() }
    }

    #[test]
    fn a_held_session_is_waited_for_and_then_resumed() {
        let (mut held, start) = (HeldSession::default(), Instant::now());
        assert_eq!(held.after(&RtspError::Decrypt, start), Some(Again::Rtsp));
        let later = start + Duration::from_secs(10);
        assert_eq!(held.after(&RtspError::Decrypt, later), Some(Again::Rtsp));
        assert_eq!(held.after(&closed(), later), Some(Again::Resume));
    }

    #[test]
    fn a_session_let_go_before_the_first_message_is_resumed_once() {
        let (mut held, now) = (HeldSession::default(), Instant::now());
        assert_eq!(held.after(&closed(), now), Some(Again::Resume));
        assert_eq!(held.after(&closed(), now), None);
    }

    /// Each system has its own error for it: Windows also gives `ConnectionAborted` (WSAECONNABORTED, 10053).
    #[test]
    fn every_way_to_say_closed_unread_is_resumed() {
        use std::io::ErrorKind::{BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof};
        for kind in [BrokenPipe, ConnectionAborted, ConnectionReset, UnexpectedEof] {
            let error = RtspError::Io { step: "OPTIONS", source: kind.into() };
            assert_eq!(HeldSession::default().after(&error, Instant::now()), Some(Again::Resume), "{kind:?}");
        }
    }

    #[test]
    fn the_wait_ends() {
        let (mut held, start) = (HeldSession::default(), Instant::now());
        held.after(&RtspError::Decrypt, start);
        assert_eq!(held.after(&RtspError::Decrypt, start + LETS_GO_WITHIN), None);
        assert_eq!(held.after(&closed(), start + LETS_GO_WITHIN), None);
    }

    #[test]
    fn other_errors_are_not_waited_for() {
        let mut held = HeldSession::default();
        let away = RtspError::Io { step: "OPTIONS", source: std::io::ErrorKind::ConnectionRefused.into() };
        assert_eq!(held.after(&away, Instant::now()), None);
        let refused = RtspError::Status { step: "ANNOUNCE", code: 503 };
        assert_eq!(held.after(&refused, Instant::now()), None);
    }
}
