//! The control stream while the Host's port refuses its datagrams (B101).
//!
//! Windows gives a UDP socket `ConnectionReset` (WSAECONNRESET) on its next receive after a datagram reached a
//! closed port; Linux and macOS give an unconnected socket nothing. [`RefusingSocket`] plays Windows on every OS.
//!
//! It also plays a link that is down, where every OS refuses the send itself (B104).

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

use rusty_enet::{MTU_MAX, PacketReceived, SocketOptions};

use super::*;

/// How the socket reports a datagram that did not get through.
#[derive(Clone, Copy)]
enum Refusal {
    /// As on Windows for a closed port: the send works, and a later receive gives `ConnectionReset`.
    OnReceive,
    /// As on a link that is down: the send itself fails with this error.
    OnSend(io::ErrorKind),
}

/// A UDP socket that refuses each datagram sent while `port_closed`, in the way `refusal` says.
struct RefusingSocket {
    udp: UdpSocket,
    port_closed: Arc<AtomicBool>,
    refusal: Refusal,
    refusals: usize,
}

impl Socket for RefusingSocket {
    type Address = SocketAddr;
    type Error = io::Error;

    fn init(&mut self, options: SocketOptions) -> io::Result<()> {
        self.udp.init(options)
    }

    fn send(&mut self, address: SocketAddr, buffer: &[u8]) -> io::Result<usize> {
        if self.port_closed.load(Ordering::Relaxed) {
            match self.refusal {
                Refusal::OnReceive => self.refusals += 1,
                Refusal::OnSend(kind) => return Err(kind.into()),
            }
            return Ok(buffer.len());
        }
        Socket::send(&mut self.udp, address, buffer)
    }

    fn receive(&mut self, buffer: &mut [u8; MTU_MAX]) -> io::Result<Option<(SocketAddr, PacketReceived)>> {
        if self.refusals > 0 {
            self.refusals -= 1;
            return Err(io::ErrorKind::ConnectionReset.into());
        }
        self.udp.receive(buffer)
    }
}

/// Runs a control stream against a mock Host whose port refuses datagrams, as `refusal` says, for `closed_for`
/// (for good when `None`), and returns the first event within `wait` of that, with how long after it came.
fn first_event(refusal: Refusal, closed_for: Option<Duration>, wait: Duration) -> Option<(ControlEvent, Duration)> {
    let host_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let addr = host_socket.local_addr().unwrap();
    let stop_host = Arc::new(AtomicBool::new(false));
    let stop = stop_host.clone();
    let host_thread = std::thread::spawn(move || {
        let settings = HostSettings { peer_limit: 1, channel_limit: CHANNEL_COUNT, ..Default::default() };
        let mut host = Host::new(host_socket, settings).unwrap();
        while !stop.load(Ordering::Relaxed) {
            if host.service().unwrap().is_none() {
                std::thread::sleep(POLL_INTERVAL);
            }
        }
    });

    let port_closed = Arc::new(AtomicBool::new(false));
    let socket = RefusingSocket {
        udp: UdpSocket::bind("127.0.0.1:0").unwrap(),
        port_closed: port_closed.clone(),
        refusal,
        refusals: 0,
    };
    let config = ControlConfig { addr, connect_data: 0, key: AesKey::from_bytes([0x5a; 16]) };
    let (commands, command_rx) = std_mpsc::channel();
    let (event_tx, mut events) = mpsc::unbounded_channel();
    let (ready_tx, ready_rx) = oneshot::channel();
    let client = std::thread::spawn(move || run(socket, config, command_rx, event_tx, ready_tx, Arc::default()));
    ready_rx.blocking_recv().unwrap().unwrap();

    let closed = Instant::now();
    port_closed.store(true, Ordering::Relaxed);
    let mut first = None;
    while first.is_none() && closed.elapsed() < wait {
        if closed_for.is_some_and(|d| closed.elapsed() >= d) {
            port_closed.store(false, Ordering::Relaxed);
        }
        first = events.try_recv().ok().map(|event| (event, closed.elapsed()));
        std::thread::sleep(POLL_INTERVAL);
    }

    let _ = commands.send(Command::Disconnect);
    client.join().unwrap();
    stop_host.store(true, Ordering::Relaxed);
    host_thread.join().unwrap();
    first
}

#[test]
fn a_refused_port_is_a_lost_link_not_a_disconnect() {
    let (event, after) = first_event(Refusal::OnReceive, None, PEER_TIMEOUT).expect("the lost link is reported before ENet's timeout");
    assert!(matches!(event, ControlEvent::Lost { .. }), "got {event:?} {after:?} after the port closed");
    // link_watch counts from the last datagram it heard, which can be a while before this thread saw the port close.
    assert!(after >= HOST_SILENT / 2, "link_watch decides, after its silence: got {after:?}");
}

#[test]
fn a_port_refused_for_a_moment_keeps_the_stream() {
    let event = first_event(Refusal::OnReceive, Some(Duration::from_secs(1)), HOST_SILENT + Duration::from_secs(2));
    assert_eq!(event, None, "the Host answered again before link_watch gave it up");
}

#[test]
fn a_link_that_refuses_sends_is_a_lost_link_not_a_disconnect() {
    let refusal = Refusal::OnSend(io::ErrorKind::NetworkUnreachable);
    let (event, after) = first_event(refusal, None, PEER_TIMEOUT).expect("the lost link is reported before ENet's timeout");
    assert!(matches!(event, ControlEvent::Lost { .. }), "got {event:?} {after:?} after the link went down");
    assert!(after >= HOST_SILENT / 2, "link_watch decides, after its silence: got {after:?}");
}

#[test]
fn a_link_that_refuses_sends_for_a_moment_keeps_the_stream() {
    let refusal = Refusal::OnSend(io::ErrorKind::NetworkUnreachable);
    let event = first_event(refusal, Some(Duration::from_secs(1)), HOST_SILENT + Duration::from_secs(2));
    assert_eq!(event, None, "the link came back before link_watch gave the Host up");
}

#[test]
fn only_errors_of_the_link_count_as_a_lost_datagram() {
    use io::ErrorKind::*;
    for kind in [ConnectionReset, NetworkUnreachable, HostUnreachable, NetworkDown, AddrNotAvailable] {
        assert!(is_link_error(&kind.into()), "{kind:?}");
    }
    for kind in [PermissionDenied, InvalidInput, NotConnected, Other] {
        assert!(!is_link_error(&kind.into()), "{kind:?}");
    }
}
