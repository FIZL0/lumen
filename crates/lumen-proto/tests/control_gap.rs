//! A short gap in the link (a Wi-Fi roam) must not hold back the frame requests on the Control stream: until the
//! Host gets one, the picture stands still although video arrives again (B134).
//!
//! Offline: a relay on loopback stands between lumen's Control stream and a mock Host, and drops every datagram
//! both ways while the link is "down".

use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel as queue};
use std::time::{Duration, Instant};

use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes128Gcm, KeyInit, Nonce, Tag};
use lumen_crypto::AesKey;
use lumen_proto::control::{CHANNEL_COUNT, ControlConfig, ControlStream, channel, message_type};
use rusty_enet::{Event, Host, HostSettings};

const KEY: [u8; 16] = [0x5a; 16];
const POLL: Duration = Duration::from_millis(1);
/// How soon after the link is back a frame request must be at the Host.
const PROMPT: Duration = Duration::from_millis(200);

/// The type of a message the Client sealed (docs/protocol.md section 6.2).
fn message_type_of(packet: &[u8]) -> u16 {
    let mut iv = [0u8; 12];
    iv[..4].copy_from_slice(&packet[4..8]);
    iv[10] = b'C';
    iv[11] = b'C';
    let mut inner = packet[24..].to_vec();
    Aes128Gcm::new(&KEY.into())
        .decrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner, Tag::from_slice(&packet[8..24]))
        .unwrap();
    u16::from_le_bytes([inner[0], inner[1]])
}

/// A Control stream to a mock Host over a link that can go down.
struct Link {
    control: ControlStream,
    down: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    /// When each frame request got to the Host.
    requests: Receiver<Instant>,
}

impl Link {
    async fn up() -> Link {
        let down = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));

        let host_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let host_addr = host_socket.local_addr().unwrap();
        let (request_tx, requests) = queue();
        let host_stop = stop.clone();
        std::thread::spawn(move || {
            let settings = HostSettings { peer_limit: 1, channel_limit: CHANNEL_COUNT, ..Default::default() };
            let mut host = Host::new(host_socket, settings).unwrap();
            while !host_stop.load(Ordering::Relaxed) {
                match host.service().unwrap() {
                    Some(Event::Receive { packet, .. }) => {
                        if message_type_of(packet.data()) == message_type::REQUEST_IDR {
                            let _ = request_tx.send(Instant::now());
                        }
                    }
                    Some(_) => {}
                    None => std::thread::sleep(POLL),
                }
            }
        });

        let relay = UdpSocket::bind("127.0.0.1:0").unwrap();
        relay.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        let addr = relay.local_addr().unwrap();
        let (relay_down, relay_stop) = (down.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut client = None;
            let mut buffer = [0u8; 4096];
            while !relay_stop.load(Ordering::Relaxed) {
                let Ok((len, from)) = relay.recv_from(&mut buffer) else { continue };
                if from != host_addr {
                    client = Some(from);
                }
                let to = if from == host_addr { client } else { Some(host_addr) };
                if let Some(to) = to
                    && !relay_down.load(Ordering::Relaxed)
                {
                    let _ = relay.send_to(&buffer[..len], to);
                }
            }
        });

        let config = ControlConfig { addr, connect_data: 0, key: AesKey::from_bytes(KEY) };
        let control = ControlStream::connect(config).await.unwrap();
        // ENet starts from a guessed round trip of 500 ms and learns from each acknowledgement: teach it the
        // link's own, as a Stream that has run for a while has.
        for _ in 0..80 {
            control.send(channel::GENERIC, message_type::LOSS_STATS, vec![0; 4], true).unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while control.stats().round_trip_time > Duration::from_millis(15) {
            assert!(Instant::now() < deadline, "the round trip never settled: {:?}", control.stats());
            tokio::time::sleep(POLL).await;
        }
        Link { control, down, stop, requests }
    }

    /// Bring the link back and wait for the next frame request at the Host. Returns how long it took, without the
    /// time this machine was too busy to run this thread.
    async fn back(&self, ask_now: bool) -> Duration {
        assert!(self.requests.try_recv().is_err(), "a request got through while the link was down");
        self.down.store(false, Ordering::Relaxed);
        let back = Instant::now();
        if ask_now {
            self.control.request_idr().unwrap();
        }
        let mut busy = Duration::ZERO;
        let mut last = back;
        loop {
            if let Ok(at) = self.requests.try_recv() {
                return at.saturating_duration_since(back).saturating_sub(busy);
            }
            assert!(back.elapsed() < Duration::from_secs(8), "no frame request got to the Host");
            tokio::time::sleep(POLL).await;
            busy += last.elapsed().saturating_sub(5 * POLL);
            last = Instant::now();
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Requests a frame as the link goes down, and again once it is back when `ask_again`, over three lengths of gap
/// at once: how long a held request waits depends on where in ENet's resend backoff the gap ends.
async fn waits_after_gaps(ask_again: bool) -> Vec<Duration> {
    let gap = |ms: u64| async move {
        let link = Link::up().await;
        link.down.store(true, Ordering::Relaxed);
        link.control.request_idr().unwrap();
        tokio::time::sleep(Duration::from_millis(ms)).await;
        link.back(ask_again).await
    };
    let (a, b, c) = tokio::join!(gap(1000), gap(1250), gap(1500));
    vec![a, b, c]
}

#[tokio::test]
async fn a_frame_request_lost_in_a_gap_reaches_the_host_soon_after_it() {
    let waits = waits_after_gaps(false).await;
    assert!(waits.iter().all(|w| *w <= PROMPT), "late: {waits:?}");
}

#[tokio::test]
async fn a_frame_request_made_after_a_gap_does_not_wait_behind_one_lost_in_it() {
    let waits = waits_after_gaps(true).await;
    assert!(waits.iter().all(|w| *w <= PROMPT), "late: {waits:?}");
}
