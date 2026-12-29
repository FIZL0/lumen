//! Whether a Host that stopped answering was frozen, rather than out of reach. While Apollo stands still (its process
//! hangs or is suspended), nothing keeps its Virtual display driver's watchdog quiet, and within seconds the driver
//! removes the Virtual display. A `/resume` does not make a new one, and Apollo does not say it is gone (its
//! serverinfo still has the driver ready): the Stream comes back showing the Host's physical display. So lumen
//! launches the app again instead, where that closes nothing, as a resize does ([`SizeChange`]).
//!
//! A frozen Host's system still takes connections, but nobody answers on them. When the network is away, no
//! connection opens at all, and the Virtual display is still there after it.

use std::net::SocketAddr;
use std::time::Duration;

use tokio::net::TcpStream;
use tokio::time::{Instant, timeout};

use crate::launch_or_resume::HostApp;
use crate::resolution::SizeChange;
use crate::session::StreamRequest;

/// A Host that takes a connection but needs longer than this to answer on it was frozen, on a quick link. Short, as
/// lumen asks only after 4 s of silence and the freeze may end soon after; a live Host answers in far less.
const ANSWERS_WITHIN: Duration = Duration::from_millis(500);
/// On a slow link: this many times what opening a connection takes. An HTTPS answer takes about four of them.
const ANSWERS_WITHIN_CONNECTS: u32 = 8;
/// A connection that takes longer than this to open says nothing about the Host.
const CONNECTS_WITHIN: Duration = Duration::from_secs(1);

/// Awaits `answer`, a request to the Host at `addr`, and says whether the Host was frozen meanwhile.
pub async fn watch<T>(addr: SocketAddr, answer: impl Future<Output = T>) -> (T, bool) {
    let connect = tokio::spawn(async move {
        let since = Instant::now();
        let opened = timeout(CONNECTS_WITHIN, TcpStream::connect(addr)).await;
        matches!(opened, Ok(Ok(_))).then(|| since.elapsed())
    });
    let since = Instant::now();
    let answer = answer.await;
    let took = since.elapsed();
    if took < ANSWERS_WITHIN {
        connect.abort();
        return (answer, false);
    }
    let connected_in = connect.await.ok().flatten();
    (answer, held(took, connected_in))
}

/// Whether the Host held an answer that took `took`, a connection having opened in `connected_in` (`None`: none did).
fn held(took: Duration, connected_in: Option<Duration>) -> bool {
    connected_in.is_some_and(|c| took >= ANSWERS_WITHIN.max(c * ANSWERS_WITHIN_CONNECTS))
}

/// Whether the freeze took the Virtual display of `request`'s Stream, and ending the app that runs (`running`) to
/// launch it again for a new one closes nothing of the person's.
pub fn needs_relaunch(request: &StreamRequest, running: Option<&HostApp>) -> bool {
    let host = request.connected.info.kind();
    SizeChange::choose(host, request.virtual_display, &request.app, running) == SizeChange::Relaunch
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn only_a_host_that_takes_connections_and_holds_the_answer_was_frozen() {
        assert!(held(900 * MS, Some(MS)), "a freeze of 5 s, noticed after 4 s");
        assert!(held(5000 * MS, Some(50 * MS)));
        assert!(!held(300 * MS, Some(MS)), "it answers");
        assert!(!held(5000 * MS, None), "the network is away");
        assert!(!held(2000 * MS, Some(400 * MS)), "a slow link");
    }
}
