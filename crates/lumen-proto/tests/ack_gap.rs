//! After a Wi-Fi roam the Wi-Fi can hold what lumen sends for some seconds while the Host's packets still arrive
//! (B134). The Control stream must know that as a gap in the link, or the Stream's bitrate is lowered for it (B133).
//!
//! Offline: a relay on loopback stands between the Control stream and a mock Host, and drops only what lumen sends.

use std::net::UdpSocket;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lumen_crypto::AesKey;
use lumen_proto::ack_watch::GAP;
use lumen_proto::control::{CHANNEL_COUNT, ControlConfig, ControlStream};
use rusty_enet::{Host, HostSettings, Packet, PeerID};

const POLL: Duration = Duration::from_millis(1);

#[tokio::test]
async fn packets_that_do_not_get_to_the_host_are_a_gap_although_the_host_is_heard() {
    let held = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));

    let host_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let host_addr = host_socket.local_addr().unwrap();
    let host_stop = stop.clone();
    std::thread::spawn(move || {
        let settings = HostSettings { peer_limit: 1, channel_limit: CHANNEL_COUNT, ..Default::default() };
        let mut host = Host::new(host_socket, settings).unwrap();
        let mut next = Instant::now();
        while !host_stop.load(Ordering::Relaxed) {
            while host.service().unwrap().is_some() {}
            // The Host has something to say all the time.
            if Instant::now() >= next {
                next = Instant::now() + Duration::from_millis(50);
                let _ = host.peer_mut(PeerID(0)).send(0, &Packet::unreliable(&[0u8; 32][..]));
            }
            std::thread::sleep(POLL);
        }
    });

    let relay = UdpSocket::bind("127.0.0.1:0").unwrap();
    relay.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    let addr = relay.local_addr().unwrap();
    let (relay_held, relay_stop) = (held.clone(), stop.clone());
    std::thread::spawn(move || {
        let mut client = None;
        let mut buffer = [0u8; 4096];
        while !relay_stop.load(Ordering::Relaxed) {
            let Ok((len, from)) = relay.recv_from(&mut buffer) else { continue };
            if from == host_addr {
                if let Some(client) = client {
                    let _ = relay.send_to(&buffer[..len], client);
                }
            } else {
                client = Some(from);
                if !relay_held.load(Ordering::Relaxed) {
                    let _ = relay.send_to(&buffer[..len], host_addr);
                }
            }
        }
    });

    let config = ControlConfig { addr, connect_data: 0, key: AesKey::from_bytes([0x5a; 16]) };
    let control = ControlStream::connect(config).await.unwrap();
    // Every ping is acknowledged: also after longer than a gap takes, none is seen. (On a machine too busy to run
    // this for a second one is, rightly: start the hold after it.)
    tokio::time::sleep(GAP + GAP / 2).await;
    let before = control.stats().last_gap;
    assert!(before.is_none_or(|at| at.elapsed() > POLL), "the Host acknowledges, and that is not seen");

    let start = Instant::now();
    held.store(true, Ordering::Relaxed);
    tokio::time::sleep(GAP + GAP / 2).await;
    held.store(false, Ordering::Relaxed);
    assert!(control.stats().last_gap.is_some_and(|at| at > start), "the hold is not seen");

    let deadline = Instant::now() + Duration::from_secs(8);
    while control.stats().last_gap.is_some_and(|at| at.elapsed() < GAP / 4) {
        assert!(Instant::now() < deadline, "the gap does not end");
        tokio::time::sleep(POLL).await;
    }
    stop.store(true, Ordering::Relaxed);
}
