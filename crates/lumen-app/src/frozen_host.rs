//! Whether a Host that stopped answering was frozen, rather than out of reach. While Apollo stands still (its process
//! hangs or is suspended), nothing keeps its Virtual display driver's watchdog quiet, and within seconds the driver
//! removes the Virtual display. A `/resume` does not make a new one, and Apollo does not say it is gone (its
//! serverinfo still has the driver ready): the Stream comes back showing the Host's physical display. So lumen
//! launches the app again instead, where that closes nothing, as a resize does ([`SizeChange`]).
//!
//! A frozen Host's system still takes connections, but nobody answers on them. When the network is away, no
//! connection opens at all, and the Virtual display is still there after it.
//!
//! The driver waits for less than 2 s, and a Stream lives through a silence of up to 4 s. So a running Stream looks for
//! a freeze as well ([`FreezeWatch`]), as soon as the Host leaves its packets unacknowledged for 1 s.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use lumen_proto::control::LinkStats;
use lumen_proto::http::HostClient;

use tokio::net::TcpStream;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, timeout};

use crate::launch_or_resume::HostApp;
use crate::resolution::SizeChange;
use crate::session::StreamRequest;

/// A Host that takes a connection but needs longer than this to answer on it was frozen, on a quick link. Short, as
/// lumen asks only after some silence and the freeze may end soon after; a live Host answers in far less.
const ANSWERS_WITHIN: Duration = Duration::from_millis(500);
/// On a slow link: this many times what opening a connection takes. An HTTPS answer takes about four of them.
const ANSWERS_WITHIN_CONNECTS: u32 = 8;
/// A connection that takes longer than this to open says nothing about the Host.
const CONNECTS_WITHIN: Duration = Duration::from_secs(1);

/// Awaits `answer`, a request to the Host at `addr`, and says whether the Host was frozen meanwhile.
pub async fn watch<T>(addr: SocketAddr, answer: impl Future<Output = T>) -> (T, bool) {
    let connect = tokio::spawn(connects_in(addr));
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

/// How long a connection to `addr` takes to open; `None`: it does not.
async fn connects_in(addr: SocketAddr) -> Option<Duration> {
    let since = Instant::now();
    let opened = timeout(CONNECTS_WITHIN, TcpStream::connect(addr)).await;
    matches!(opened, Ok(Ok(_))).then(|| since.elapsed())
}

/// How long a Host that opens a connection in `connected_in` may take to answer.
fn answers_within(connected_in: Duration) -> Duration {
    ANSWERS_WITHIN.max(connected_in * ANSWERS_WITHIN_CONNECTS)
}

/// Whether the Host held an answer that took `took`, a connection having opened in `connected_in` (`None`: none did).
fn held(took: Duration, connected_in: Option<Duration>) -> bool {
    connected_in.is_some_and(|c| took >= answers_within(c))
}

/// Whether the freeze took the Virtual display of `request`'s Stream, and ending the app that runs (`running`) to
/// launch it again for a new one closes nothing of the person's.
pub fn needs_relaunch(request: &StreamRequest, running: Option<&HostApp>) -> bool {
    let host = request.connected.info.kind();
    SizeChange::choose(host, request.virtual_display, &request.app, running) == SizeChange::Relaunch
}

/// How often a running Stream looks at its link.
pub const LOOK_EVERY: Duration = Duration::from_millis(100);
/// Acknowledgements are missing while the last gap in them ended no longer ago than this.
const GAP_LASTS: Duration = Duration::from_millis(250);
/// Time between two tries to reach a silent Host.
const TRY_AGAIN_AFTER: Duration = Duration::from_millis(100);

/// That the Host was frozen when its Stream was lost, for the Stream started in its place. Clones share it.
#[derive(Clone, Debug, Default)]
pub struct FrozeBefore(Arc<AtomicBool>);

impl FrozeBefore {
    pub fn remember(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether it was; not remembered after this.
    pub fn take(&self) -> bool {
        self.0.swap(false, Ordering::Relaxed)
    }
}

/// Watches the Host of a running Stream for a freeze.
pub struct FreezeWatch {
    client: HostClient,
    addr: SocketAddr,
    /// Asks the Host while its acknowledgements are missing.
    asking: Option<JoinHandle<()>>,
    /// Set once the Host turned out to be frozen in this gap.
    frozen: Arc<AtomicBool>,
}

impl FreezeWatch {
    /// `None` when a freeze costs `request`'s Stream nothing that lumen can bring back ([`needs_relaunch`]).
    pub fn new(request: &StreamRequest, running: Option<&HostApp>) -> Option<FreezeWatch> {
        let client = request.connected.client.clone();
        let addr = (request.connected.ip, client.https_port()).into();
        needs_relaunch(request, running).then(|| FreezeWatch { client, addr, asking: None, frozen: Arc::default() })
    }

    /// Call every [`LOOK_EVERY`]. `true` once after a freeze, when the Host goes on.
    pub fn look(&mut self, link: &LinkStats) -> bool {
        if link.last_gap.is_some_and(|at| at.elapsed() < GAP_LASTS) {
            if self.asking.is_none() {
                let (client, addr, frozen) = (self.client.clone(), self.addr, self.frozen.clone());
                self.asking = Some(tokio::spawn(async move {
                    let answers = || async { drop(client.server_info().await) };
                    if stands_still(|| connects_in(addr), answers).await {
                        tracing::info!("the Host takes connections but answers nothing: it is frozen");
                        frozen.store(true, Ordering::Relaxed);
                    }
                }));
            }
            return false;
        }
        if let Some(asking) = self.asking.take() {
            asking.abort();
        }
        self.frozen.swap(false, Ordering::Relaxed)
    }

    /// Whether the Host is frozen, as far as is known.
    pub fn is_frozen(&self) -> bool {
        self.frozen.load(Ordering::Relaxed)
    }
}

impl Drop for FreezeWatch {
    fn drop(&mut self) {
        if let Some(asking) = &self.asking {
            asking.abort();
        }
    }
}

/// Whether a silent Host is frozen: `connect` opens before and after a wait in which `answer` does not come. While no
/// connection opens it tries again, until its caller gives up.
async fn stands_still<C, A>(connect: impl Fn() -> C, answer: impl Fn() -> A) -> bool
where
    C: Future<Output = Option<Duration>>,
    A: Future<Output = ()>,
{
    loop {
        if let Some(connected_in) = connect().await {
            if timeout(answers_within(connected_in), answer()).await.is_ok() {
                return false;
            }
            // Else the network went away meanwhile.
            if connect().await.is_some() {
                return true;
            }
        }
        sleep(TRY_AGAIN_AFTER).await;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::future::{pending, ready};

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

    #[tokio::test]
    async fn a_silent_host_is_frozen_only_when_connections_open_and_no_answer_comes() {
        assert!(stands_still(|| ready(Some(MS)), pending).await, "frozen");
        assert!(!stands_still(|| ready(Some(MS)), || ready(())).await, "it answers");
        let away = stands_still(|| ready(None), pending);
        assert!(timeout(1000 * MS, away).await.is_err(), "the network is away: nothing is known");
        // The network goes away while lumen waits for the answer, and comes back.
        let (connects, asks) = (Cell::new(0), Cell::new(0));
        let connect = || {
            connects.set(connects.get() + 1);
            ready((connects.get() != 2).then_some(MS))
        };
        let answer = || {
            asks.set(asks.get() + 1);
            let answers = asks.get() == 2;
            async move { if !answers { pending().await } }
        };
        assert!(!stands_still(connect, answer).await, "a gap in the network");
    }
}
