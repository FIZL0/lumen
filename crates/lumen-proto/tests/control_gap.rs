//! A short gap in the link (a Wi-Fi roam) must not hold back the frame requests on the Control stream: until the
//! Host gets one, the picture stands still although video arrives again (B134). Nor may it hold back key presses and
//! clicks, which must also stay in order and come once (B141).
//!
//! Offline: a relay on loopback stands between lumen's Control stream and a mock Host, and drops every datagram
//! both ways while the link is "down".

use std::net::UdpSocket;
use std::sync::{Arc, Mutex};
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
/// How soon after the link is back a frame request, a key press or a click must be at the Host.
const PROMPT: Duration = Duration::from_millis(200);

/// The type and payload of a message the Client sealed (docs/protocol.md section 6.2).
fn open(packet: &[u8]) -> (u16, Vec<u8>) {
    let mut iv = [0u8; 12];
    iv[..4].copy_from_slice(&packet[4..8]);
    iv[10] = b'C';
    iv[11] = b'C';
    let mut inner = packet[24..].to_vec();
    Aes128Gcm::new(&KEY.into())
        .decrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner, Tag::from_slice(&packet[8..24]))
        .unwrap();
    (u16::from_le_bytes([inner[0], inner[1]]), inner[4..].to_vec())
}

/// A Control stream to a mock Host over a link that can go down.
struct Link {
    control: ControlStream,
    down: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    /// When each frame request got to the Host, and its place among all the messages lumen sealed.
    requests: Mutex<Receiver<(Instant, u32)>>,
    /// When each input packet got to the Host, and the packet.
    inputs: Mutex<Receiver<(Instant, Vec<u8>)>>,
}

impl Link {
    async fn up() -> Link {
        let down = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));

        let host_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let host_addr = host_socket.local_addr().unwrap();
        let (request_tx, requests) = queue();
        let (input_tx, inputs) = queue();
        let host_stop = stop.clone();
        std::thread::spawn(move || {
            let settings = HostSettings { peer_limit: 1, channel_limit: CHANNEL_COUNT, ..Default::default() };
            let mut host = Host::new(host_socket, settings).unwrap();
            while !host_stop.load(Ordering::Relaxed) {
                match host.service().unwrap() {
                    Some(Event::Receive { packet, .. }) => {
                        let (msg_type, payload) = open(packet.data());
                        if msg_type == message_type::REQUEST_IDR {
                            let sealed = u32::from_le_bytes(packet.data()[4..8].try_into().unwrap());
                            let _ = request_tx.send((Instant::now(), sealed));
                        } else if msg_type == message_type::INPUT {
                            let _ = input_tx.send((Instant::now(), payload));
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
        // It reads zero until the Control stream's thread first reports it. A link that goes down then, before the
        // Host has finished connecting, tests ENet's connect and not a gap in a Stream (B151).
        let settled = |round_trip: Duration| !round_trip.is_zero() && round_trip <= Duration::from_millis(15);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !settled(control.stats().round_trip_time) {
            assert!(Instant::now() < deadline, "the round trip never settled: {:?}", control.stats());
            tokio::time::sleep(POLL).await;
        }
        Link { control, down, stop, requests: Mutex::new(requests), inputs: Mutex::new(inputs) }
    }

    /// The next frame request that is at the Host already.
    fn next_request(&self) -> Option<(Instant, u32)> {
        self.requests.lock().unwrap().try_recv().ok()
    }

    /// Wait for a frame request at the Host that was sealed after message `newer_than`. Returns how long after `since`
    /// it came, without the time this machine was too busy to run this task, and its own number.
    async fn request_at_host(&self, since: Instant, newer_than: Option<u32>) -> (Duration, u32) {
        let mut busy = Duration::ZERO;
        let mut last = Instant::now();
        loop {
            while let Some((at, sealed)) = self.next_request() {
                if at >= since && newer_than.is_none_or(|n| sealed > n) {
                    return (at.saturating_duration_since(since).saturating_sub(busy), sealed);
                }
            }
            assert!(since.elapsed() < Duration::from_secs(8), "no frame request got to the Host");
            tokio::time::sleep(POLL).await;
            busy += last.elapsed().saturating_sub(5 * POLL);
            last = Instant::now();
        }
    }
}

impl Link {
    /// Wait until `count` input packets are at the Host, then a while longer for any that come twice. Returns the
    /// packets, and how long after `since` the last of the first `count` came, without the time this machine was too
    /// busy to run this task.
    async fn inputs_at_host(&self, since: Instant, count: usize) -> (Duration, Vec<Vec<u8>>) {
        let mut busy = Duration::ZERO;
        let stall = |from: Instant, to: Instant| to.saturating_duration_since(from).saturating_sub(5 * POLL);
        let mut last = Instant::now();
        let mut came = Vec::new();
        let mut wait = Duration::ZERO;
        let mut until = since + Duration::from_secs(8);
        while Instant::now() < until {
            let now = Instant::now();
            while let Ok((at, packet)) = self.inputs.lock().unwrap().try_recv() {
                came.push(packet);
                if came.len() == count {
                    // Of the last stall, only the part before the packet came.
                    wait = at.saturating_duration_since(since).saturating_sub(busy + stall(last, at));
                    until = Instant::now() + Duration::from_secs(1);
                }
            }
            busy += stall(last, now);
            last = now;
            tokio::time::sleep(POLL).await;
        }
        assert!(came.len() >= count, "input never got to the Host: {came:?}");
        (wait, came)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Requests a frame as the link goes down, for each of three lengths of gap at once: how long a held request waits
/// depends on where in ENet's resend backoff the gap ends. Returns how long after each gap the first request was at
/// the Host, and how long a new one, made then, took.
async fn waits_after_gaps() -> Vec<(Duration, Duration)> {
    let gaps = [1000, 1250, 1500].map(|ms| {
        // A task each: closing one stream blocks its thread for a moment.
        tokio::spawn(async move {
            let link = Link::up().await;
            link.down.store(true, Ordering::Relaxed);
            link.control.request_idr().unwrap();
            tokio::time::sleep(Duration::from_millis(ms)).await;
            assert!(link.next_request().is_none(), "a request got through while the link was down");
            let back = Instant::now();
            link.down.store(false, Ordering::Relaxed);
            // As lumen does when video arrives again and frames are missing.
            link.control.request_idr().unwrap();
            let (first, sealed) = link.request_at_host(back, None).await;
            let asked = Instant::now();
            link.control.request_idr().unwrap();
            let (next, _) = link.request_at_host(asked, Some(sealed)).await;
            (first, next)
        })
    });
    let mut waits = Vec::new();
    for gap in gaps {
        waits.push(gap.await.unwrap());
    }
    waits
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn frame_requests_reach_the_host_soon_after_a_gap() {
    let waits = waits_after_gaps().await;
    assert!(
        waits.iter().all(|(first, next)| *first <= PROMPT && *next <= PROMPT),
        "late (first after the gap, next one): {waits:?}"
    );
}

/// A key and a mouse button, pressed as the link goes down and let go while it is down, for three lengths of gap at
/// once (see [`waits_after_gaps`]).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn keys_and_clicks_made_in_a_gap_reach_the_host_once_in_order_and_soon_after_it() {
    let gaps = [1000, 1250, 1500].map(|ms| {
        tokio::spawn(async move {
            let link = Link::up().await;
            let send = |channel, packet: &[u8]| link.control.send_input(channel, packet.to_vec(), true).unwrap();
            link.down.store(true, Ordering::Relaxed);
            send(channel::KEYBOARD, b"key down");
            send(channel::MOUSE, b"button down");
            tokio::time::sleep(Duration::from_millis(ms / 2)).await;
            send(channel::KEYBOARD, b"key up");
            send(channel::MOUSE, b"button up");
            tokio::time::sleep(Duration::from_millis(ms / 2)).await;
            assert!(link.inputs.lock().unwrap().try_recv().is_err(), "input got through while the link was down");
            let back = Instant::now();
            link.down.store(false, Ordering::Relaxed);
            let (wait, came) = link.inputs_at_host(back, 4).await;
            let of = |what: &str| -> Vec<String> {
                let texts = came.iter().map(|p| String::from_utf8_lossy(p).into_owned());
                texts.filter(|t| t.starts_with(what)).collect()
            };
            assert_eq!(of("key"), ["key down", "key up"]);
            assert_eq!(of("button"), ["button down", "button up"]);
            wait
        })
    });
    let mut waits = Vec::new();
    for gap in gaps {
        waits.push(gap.await.unwrap());
    }
    println!("waits: {waits:?}");
    assert!(waits.iter().all(|wait| *wait <= PROMPT), "late: {waits:?}");
}
