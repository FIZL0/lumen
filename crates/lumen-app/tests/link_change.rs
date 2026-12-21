//! A Stream across a link change: a phone that moves between Wi-Fi and mobile data reaches its Host over
//! Tailscale from a new address, and for a few seconds reaches nothing at all.
//!
//! Offline: a mock Host serves the ENet control stream on a local UDP port. The link change is played by
//! closing the mock's socket (the Host's address is gone), waiting a few seconds, and serving again on the same
//! port with no memory of the old peer, as the Host sees a Client that comes back from a new address.
//!
//! What a person wants: the Stream notices (through `link_watch`), the window says it is reconnecting, and a new
//! Stream starts without the person picking the Host again. The window shows its reconnecting notice and starts
//! the Stream again exactly when [`StreamRestarts::after`] answers [`AfterStream::Restart`] (shell/stream.rs), so
//! that answer stands in for the window here: the shell itself needs a real window.

use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use lumen_app::session::{AfterStream, SessionEvent, StreamRestarts};
use lumen_crypto::AesKey;
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream, PEER_TIMEOUT};
use rusty_enet::{Event, Host, HostSettings};

/// How long the Host's address is gone: a phone switching from Wi-Fi to mobile data.
const LINK_DOWN: Duration = Duration::from_secs(3);
/// Slack on top of [`PEER_TIMEOUT`] for the test machine being busy.
const SLACK: Duration = Duration::from_secs(5);

/// A mock Host's control server: accepts ENet peers and answers them (ENet acknowledges every reliable ping)
/// until stopped, then closes its socket.
struct MockControl {
    stop: Arc<AtomicBool>,
    /// Control messages received from the Client (START A, START B, pings).
    received: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

impl MockControl {
    /// Serves on `socket`. Returns the address it serves on.
    fn serve(socket: UdpSocket) -> (MockControl, SocketAddr) {
        let addr = socket.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let received = Arc::new(AtomicUsize::new(0));
        let flag = stop.clone();
        let count = received.clone();
        let thread = thread::spawn(move || {
            let settings = HostSettings {
                peer_limit: 4,
                channel_limit: 0x30,
                ..Default::default()
            };
            let mut host = Host::new(socket, settings).unwrap();
            while !flag.load(Ordering::Relaxed) {
                match host.service() {
                    Ok(Some(Event::Receive { .. })) => {
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                    Ok(Some(Event::Connect { .. } | Event::Disconnect { .. })) => {}
                    Ok(None) => thread::sleep(Duration::from_millis(1)),
                    Err(_) => break,
                }
            }
            // Dropping the host closes the socket: the Host's address no longer answers.
        });
        (
            MockControl {
                stop,
                received,
                thread: Some(thread),
            },
            addr,
        )
    }

    /// Stops serving and closes the socket.
    fn close(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.join().unwrap();
        }
    }
}

impl Drop for MockControl {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Serves on the same port again, with no memory of the old peer. A closed UDP socket's port is free at once,
/// but retry briefly in case another test took it meanwhile and lets it go.
fn serve_again(addr: SocketAddr) -> MockControl {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match UdpSocket::bind(addr) {
            Ok(socket) => return MockControl::serve(socket).0,
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Err(e) => panic!("the mock Host could not serve again on {addr}: {e}"),
        }
    }
}

/// Starts a control stream against a mock Host, takes the Host's address away for [`LINK_DOWN`], brings it
/// back on the same port, and returns the first event the control stream reports (or `None` when it reported
/// nothing in [`PEER_TIMEOUT`] + [`SLACK`] after the link went down), with how long after the drop it came.
async fn link_change() -> (Option<ControlEvent>, Duration) {
    let socket = UdpSocket::bind("127.0.0.1:0").expect("bind the mock Host's control port");
    let (mock, addr) = MockControl::serve(socket);
    let mut stream = ControlStream::connect(ControlConfig {
        addr,
        connect_data: 0,
        key: AesKey::from_bytes([0x5a; 16]),
    })
    .await
    .expect("control connect to the mock Host");
    stream.video_seen();
    // The Stream runs: pings go out every 100 ms and the Host acknowledges them.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let received = mock.received.load(Ordering::Relaxed);
    assert!(
        received >= 3,
        "the mock Host gets START A, START B and pings before the link changes, got {received} messages"
    );

    let dropped = Instant::now();
    mock.close();
    tokio::time::sleep(LINK_DOWN).await;
    let mock = serve_again(addr);

    let event = tokio::time::timeout(
        (PEER_TIMEOUT + SLACK).saturating_sub(dropped.elapsed()),
        stream.next_event(),
    )
    .await
    .ok()
    .flatten();
    let after = dropped.elapsed();
    stream.disconnect();
    mock.close();
    (event, after)
}

/// The window's answer to the event a Stream sends after its control stream reported `event`, as session.rs
/// maps them: a `Lost` link becomes [`SessionEvent::Dropped`], any other end [`SessionEvent::Ended`].
fn window_answer(event: &ControlEvent) -> Option<AfterStream> {
    let ended = match event {
        ControlEvent::Lost { stalled } => SessionEvent::Dropped { stalled: *stalled },
        ControlEvent::Terminated(reason) => {
            SessionEvent::Ended(Err(format!("the Host ended the Stream: {reason:?}")))
        }
        ControlEvent::Disconnected => {
            SessionEvent::Ended(Err("the control stream disconnected".into()))
        }
        ControlEvent::Message { .. } => return None,
    };
    StreamRestarts::new().after(&ended, Instant::now())
}

/// Today's floor, which a fix must keep: a Stream whose Host went away does not hang for ever. The control
/// stream reports the end within ENet's peer timeout.
#[tokio::test(flavor = "multi_thread")]
async fn a_link_change_ends_the_old_control_stream() {
    let (event, after) = link_change().await;
    let event = event.unwrap_or_else(|| {
        panic!("the control stream reported nothing {after:?} after the link changed")
    });
    assert!(
        matches!(
            event,
            ControlEvent::Disconnected | ControlEvent::Lost { .. }
        ),
        "the old control stream ends after the link change, got {event:?}"
    );
}

/// What a person wants: the link change is noticed through `link_watch` (a `Lost` link, not ENet's generic
/// disconnect), and the window starts a new Stream with its reconnecting notice instead of going back to the
/// Hosts screen.
///
/// B26: before its fix, `link_watch` only reported a Host that went quiet after lumen itself was starved of
/// CPU, so a link change reached the window as "the control stream disconnected" after ENet's 10 s peer
/// timeout, and the window ended the Stream.
#[tokio::test(flavor = "multi_thread")]
async fn a_link_change_reconnects_the_stream() {
    let (event, after) = link_change().await;
    let event = event.unwrap_or_else(|| {
        panic!("the control stream reported nothing {after:?} after the link changed")
    });
    assert!(
        matches!(event, ControlEvent::Lost { .. }),
        "link_watch notices the link change: got {event:?} {after:?} after the drop"
    );
    assert!(
        after < PEER_TIMEOUT,
        "the link change is noticed before ENet's peer timeout, got {after:?}"
    );
    assert_eq!(
        window_answer(&event),
        Some(AfterStream::Restart),
        "the window shows its reconnecting notice and starts a new Stream on the same Host"
    );
}
