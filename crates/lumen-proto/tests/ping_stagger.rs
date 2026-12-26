//! The first video ping and the first audio ping must not reach the Host together.
//!
//! Apollo 0.4.6 receives video and audio pings into one shared peer address. When both first pings arrive at
//! once, it records one socket's port for both streams, and the Stream gets only video or only audio for its
//! whole length. Apollo reads only the first ping of each stream for the peer, so the Client sends its first
//! audio ping well after its first video ping, and keeps pinging each port every [`PING_INTERVAL`].
//!
//! The test runs on paused time, so the times it measures do not depend on the machine's load. They are rounded
//! up to the test's next look for pings, one every [`STEP`].
//! Paused time jumps to the next timer whenever the runtime is idle, even while a datagram is still on its way
//! over loopback (as seems to happen on macOS). So the Host's sockets block the test's only
//! thread, which holds the clock until every ping sent so far has arrived ([`HostPort::collect`]).

use std::time::Duration;

use lumen_proto::audio::receive_audio;
use lumen_proto::video::{PING_INTERVAL, VideoConfig, receive_video_with_key};
use tokio::sync::mpsc;
use tokio::time::Instant;

/// The least time between the first video ping and the first audio ping that keeps them apart at the Host.
const MIN_GAP: Duration = Duration::from_millis(100);

/// How often the test looks for pings.
const STEP: Duration = Duration::from_millis(10);

/// What the test sends itself to learn that all earlier datagrams have arrived. Not a ping's length.
const MARKER: &[u8] = b"marker";

/// One of the Host's media ports, and when each ping arrived there.
struct HostPort {
    socket: std::net::UdpSocket,
    marker: std::net::UdpSocket,
    pings: Vec<Instant>,
}

impl HostPort {
    /// A Host port and a Client socket connected to it.
    fn open() -> (Self, tokio::net::UdpSocket) {
        let bind = || std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let (socket, marker, client) = (bind(), bind(), bind());
        // Only reached when a marker is lost: fail instead of hanging.
        socket.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        marker.connect(socket.local_addr().unwrap()).unwrap();
        client.connect(socket.local_addr().unwrap()).unwrap();
        client.set_nonblocking(true).unwrap();
        let client = tokio::net::UdpSocket::from_std(client).unwrap();
        (Self { socket, marker, pings: Vec::new() }, client)
    }

    /// Records the pings sent before this call. This counts on loopback keeping the order of datagrams from two
    /// sockets to one port, so that they have all arrived once the marker has. Blocks the thread on
    /// purpose: paused time cannot move meanwhile.
    fn collect(&mut self) {
        self.marker.send(MARKER).unwrap();
        let mut buf = [0u8; 64];
        loop {
            let len = self.socket.recv(&mut buf).expect("the marker arrives");
            if &buf[..len] == MARKER {
                return;
            }
            assert_eq!(len, 20, "a ping is the 16-byte payload and a 4-byte counter");
            self.pings.push(Instant::now());
        }
    }
}

#[tokio::test(flavor = "current_thread", start_paused = true)]
async fn first_audio_ping_leaves_well_after_first_video_ping() {
    let (mut video_host, video_client) = HostPort::open();
    let (mut audio_host, audio_client) = HostPort::open();
    let (video_tx, _video_rx) = mpsc::channel(8);
    let (audio_tx, _audio_rx) = mpsc::channel(8);
    let payload = Some([7u8; 16]);

    // The Stream starts both receivers at the same instant, as lumen-app and the live examples do.
    let start = Instant::now();
    let video = tokio::spawn(receive_video_with_key(
        video_client,
        VideoConfig { packet_size: 1024 },
        None,
        payload,
        video_tx,
    ));
    let audio = tokio::spawn(receive_audio(audio_client, None, payload, audio_tx));

    // Look halfway between the steps, never at the instant a ping is due: the clock only gets there once the
    // receivers have sent what was due before.
    let mut look = tokio::time::interval_at(start + STEP / 2, STEP);
    while video_host.pings.len() < 3 || audio_host.pings.len() < 3 {
        look.tick().await;
        assert!(start.elapsed() < PING_INTERVAL * 4, "three pings on each port within four ping intervals");
        video_host.collect();
        audio_host.collect();
    }
    video.abort();
    audio.abort();

    let (video_times, audio_times) = (video_host.pings, audio_host.pings);
    let video_first = video_times[0] - start;
    let audio_first = audio_times[0] - start;
    assert!(
        audio_first >= video_first + MIN_GAP,
        "first audio ping at {audio_first:?}, first video ping at {video_first:?}: less than {MIN_GAP:?} apart"
    );
    // The audio ping also stays clear of the second video ping.
    assert!(
        audio_first + MIN_GAP <= video_times[1] - start,
        "first audio ping at {audio_first:?} is too close to the second video ping at {:?}",
        video_times[1] - start
    );
    // Both streams keep the 500 ms ping interval.
    for times in [&video_times, &audio_times] {
        for w in times.windows(2) {
            assert_eq!(w[1] - w[0], PING_INTERVAL);
        }
    }
}
