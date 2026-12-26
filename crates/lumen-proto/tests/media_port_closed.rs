//! The Host's video or audio port is closed for a moment during a Stream (B103).
//!
//! The receivers' sockets are connected, so after a ping reaches a closed port the next receive gives
//! `ConnectionRefused` (`ConnectionReset` on Windows). Those pings are lost, as on a silent link, and the receiver
//! must go on: `link_watch` says when the Host has been gone too long.

use std::net::SocketAddr;
use std::time::Duration;

use lumen_proto::audio::{AudioEvent, receive_audio};
use lumen_proto::video::{PING_INTERVAL, VideoConfig, VideoEvent, receive_video};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep, timeout};

const PACKET_SIZE: usize = 1024;
/// Long enough for two pings or more to be refused.
const CLOSED_FOR: Duration = PING_INTERVAL.saturating_mul(3);
/// A time no working receiver comes near.
const WAIT: Duration = Duration::from_secs(20);

/// A Host socket and a Client socket connected to it.
async fn pair() -> (UdpSocket, UdpSocket) {
    let host = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    client.connect(host.local_addr().unwrap()).await.unwrap();
    (host, client)
}

/// Waits for a ping on `host` and gives the Client's address.
async fn ping_from(host: &UdpSocket) -> SocketAddr {
    let received = timeout(WAIT, host.recv_from(&mut [0; 64])).await;
    received.expect("the Client pings the Host's port").unwrap().1
}

/// Closes the port of `host` for [`CLOSED_FOR`] after a first ping, then opens it again.
async fn close_for_a_moment(host: UdpSocket) -> UdpSocket {
    ping_from(&host).await;
    let addr = host.local_addr().unwrap();
    drop(host);
    sleep(CLOSED_FOR).await;
    // Another test may have taken the free port meanwhile, and lets it go soon.
    let deadline = Instant::now() + WAIT;
    loop {
        match UdpSocket::bind(addr).await {
            Ok(host) => return host,
            Err(e) if Instant::now() > deadline => panic!("could not open {addr} again: {e}"),
            Err(_) => sleep(Duration::from_millis(20)).await,
        }
    }
}

/// An IDR frame of one packet.
fn video_packet() -> Vec<u8> {
    let mut p = vec![0u8; PACKET_SIZE + 16];
    p[0] = 0x90; // RTP with the extension
    p[24] = 1 | 4 | 2; // picture data, first and last packet of the frame
    p[28..32].copy_from_slice(&(1u32 << 22).to_le_bytes());
    p[32] = 1;
    p[35] = 2; // an IDR frame
    p[36..38].copy_from_slice(&100u16.to_le_bytes());
    p
}

/// The first audio packet of a Stream, not encrypted.
fn audio_packet() -> Vec<u8> {
    let mut p = vec![0u8; 12];
    p[0] = 0x80;
    p[1] = 97;
    p.extend_from_slice(b"opus");
    p
}

#[tokio::test]
async fn video_goes_on_after_the_hosts_port_was_closed() {
    let (host, client) = pair().await;
    let (events_tx, mut events) = mpsc::channel(8);
    let config = VideoConfig { packet_size: PACKET_SIZE };
    let receiver = tokio::spawn(receive_video(client, config, None, events_tx));

    let host = close_for_a_moment(host).await;
    assert!(!receiver.is_finished(), "the receiver ended: {:?}", receiver.await);
    let client_addr = ping_from(&host).await;
    host.send_to(&video_packet(), client_addr).await.unwrap();
    let event = timeout(WAIT, events.recv()).await.expect("a frame arrives");
    assert!(matches!(event, Some(VideoEvent::Frame(_))), "got {event:?}");
}

#[tokio::test]
async fn audio_goes_on_after_the_hosts_port_was_closed() {
    let (host, client) = pair().await;
    let (events_tx, mut events) = mpsc::channel(8);
    let receiver = tokio::spawn(receive_audio(client, None, None, events_tx));

    let host = close_for_a_moment(host).await;
    assert!(!receiver.is_finished(), "the receiver ended: {:?}", receiver.await);
    let client_addr = ping_from(&host).await;
    host.send_to(&audio_packet(), client_addr).await.unwrap();
    let event = timeout(WAIT, events.recv()).await.expect("audio arrives");
    assert!(matches!(event, Some(AudioEvent::Frame(_))), "got {event:?}");
}
