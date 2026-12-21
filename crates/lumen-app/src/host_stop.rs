//! What follows when the Host ends a Stream by itself. Sunshine and Apollo say goodbye the same way for two
//! different things: the Host program was told to stop (SIGTERM, as a service restart does), or the app was
//! ended on the Host while the program runs on. Both come as a graceful termination message, or, when the Host
//! closes the Stream before it gets to send that, as a control stream that just disconnects. Only a stopped Host
//! is worth a reconnect, so lumen asks whether it still answers: a stopping Host closes its web ports at the
//! same moment.

use std::future::Future;
use std::time::Duration;

use lumen_proto::http::{HostClient, HostError};
use tokio::time::{Instant, sleep, timeout};

use crate::session::SessionEvent;

/// A Host that still answers this long after it ended the Stream was not stopped: its app was ended.
pub const STOPS_WITHIN: Duration = Duration::from_secs(1);
/// How long a stopped Host gets to come back before the Stream ends for good.
pub const BACK_WITHIN: Duration = Duration::from_secs(30);
/// Time between two questions to the Host.
const ASK_EVERY: Duration = Duration::from_millis(100);
/// A Host that takes longer than this to answer counts as not answering.
const ANSWER_WITHIN: Duration = Duration::from_secs(1);
/// So many answers of a kind in a row settle it: one lost request is not a stopped Host.
const IN_A_ROW: u32 = 2;

/// What became of a Host that ended the Stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostStop {
    /// It stopped and answers again: a restart.
    Back,
    /// It never stopped: the app was ended there.
    AppEnded,
    /// It stopped and did not come back within [`BACK_WITHIN`].
    Gone,
}

impl HostStop {
    /// The event that ends the Stream. A restarted Host gets the dropped Stream's event, so the window starts
    /// the Stream again, a few times at most ([`crate::session::StreamRestarts`]). `why` is the reason to show
    /// when the app was ended.
    pub fn event(self, why: String) -> SessionEvent {
        match self {
            HostStop::Back => SessionEvent::Dropped {
                stalled: Duration::ZERO,
            },
            HostStop::AppEnded => SessionEvent::Ended(Err(why)),
            HostStop::Gone => {
                SessionEvent::Ended(Err("the Host stopped and did not come back".into()))
            }
        }
    }
}

/// Watches a Host that just ended the Stream, asking `answers` whether it is there. Calls `stopped` once, when
/// the Host is found to have stopped.
pub async fn watch<F: Future<Output = bool>>(
    mut answers: impl FnMut() -> F,
    stopped: impl FnOnce(),
) -> HostStop {
    let since = Instant::now();
    let mut stopped = Some(stopped);
    let mut last = None;
    let mut in_a_row = 0;
    loop {
        let up = answers().await;
        in_a_row = if last == Some(up) { in_a_row + 1 } else { 1 };
        last = Some(up);
        if in_a_row >= IN_A_ROW {
            if !up && let Some(stopped) = stopped.take() {
                stopped();
            }
            let found_stopped = stopped.is_none();
            if up && found_stopped {
                return HostStop::Back;
            }
            if up && since.elapsed() >= STOPS_WITHIN {
                return HostStop::AppEnded;
            }
            if !up && since.elapsed() >= BACK_WITHIN {
                return HostStop::Gone;
            }
        }
        sleep(ASK_EVERY).await;
    }
}

/// The event that ends a Stream its Host ended for the reason `why`: what `watch` finds, unless the person ends
/// the Stream first (`quit`), which never starts it again.
pub async fn end(
    watch: impl Future<Output = HostStop>,
    quit: impl Future<Output = ()>,
    why: String,
) -> SessionEvent {
    tokio::select! {
        biased;
        () = quit => SessionEvent::Ended(Ok(())),
        stop = watch => {
            tracing::info!(?stop, "what became of the Host");
            stop.event(why)
        }
    }
}

/// Whether the Host answers its serverinfo request now, with anything at all.
pub async fn host_answers(client: &HostClient) -> bool {
    match timeout(ANSWER_WITHIN, client.server_info()).await {
        Ok(Err(HostError::Transport(_) | HostError::Timeout(_))) | Err(_) => false,
        Ok(_) => true,
    }
}
