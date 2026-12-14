//! Wake: the magic packet's bytes, MAC parsing, where it is sent, and a send over loopback.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use lumen_proto::wake::{MAGIC_PACKET_LEN, MacAddress, magic_packet, wake, wake_targets};

const MAC: MacAddress = MacAddress([0x16, 0x00, 0x18, 0x77, 0x44, 0x06]);

#[test]
fn magic_packet_is_six_ff_then_sixteen_macs() {
    let packet = magic_packet(MAC);
    assert_eq!(packet.len(), 102);
    assert_eq!(MAGIC_PACKET_LEN, 102);
    assert_eq!(&packet[..6], &[0xFF; 6]);
    for copy in packet[6..].chunks(6) {
        assert_eq!(copy, &[0x16, 0x00, 0x18, 0x77, 0x44, 0x06]);
    }
    // The same bytes, written out by hand.
    let mut expected = vec![0xFFu8; 6];
    for _ in 0..16 {
        expected.extend_from_slice(&[0x16, 0x00, 0x18, 0x77, 0x44, 0x06]);
    }
    assert_eq!(packet.to_vec(), expected);
}

#[test]
fn mac_parses_the_usual_spellings() {
    for s in [
        "16:00:18:77:44:06",
        "16-00-18-77-44-06",
        "160018774406",
        " 16:00:18:77:44:06 ",
    ] {
        assert_eq!(s.parse::<MacAddress>().unwrap(), MAC, "{s}");
    }
    assert_eq!(
        "AA:bb:CC:dd:EE:ff".parse::<MacAddress>().unwrap().0,
        [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]
    );
    assert_eq!(MAC.to_string(), "16:00:18:77:44:06");
}

#[test]
fn mac_refuses_bad_strings() {
    for s in [
        "",
        "16:00:18:77:44",
        "16:00:18:77:44:06:07",
        "16:0:18:77:44:006",
        "16:00:18:77:44:0g",
        "1600187744",
        "00:00:00:00:00:00",
    ] {
        assert!(s.parse::<MacAddress>().is_err(), "{s:?} should not parse");
    }
}

#[test]
fn targets_cover_known_addresses_and_broadcast() {
    let host: SocketAddr = "192.168.1.20:47989".parse().unwrap();
    let targets = wake_targets(&[host]);
    let ip = host.ip();
    let bc = IpAddr::V4(Ipv4Addr::BROADCAST);
    for port in [9, 47009, 47998, 47999, 48000, 48002, 48010] {
        assert!(targets.contains(&SocketAddr::new(ip, port)), "{ip}:{port}");
        assert!(
            targets.contains(&SocketAddr::new(bc, port)),
            "broadcast:{port}"
        );
    }
    assert_eq!(targets.len(), 14, "no target twice: {targets:?}");
}

#[test]
fn targets_follow_a_moved_http_port() {
    let host: SocketAddr = "10.0.0.5:50000".parse().unwrap();
    let targets = wake_targets(&[host]);
    // 47998 is 9 above the default HTTP port, so it becomes 50009.
    assert!(targets.contains(&"10.0.0.5:50009".parse().unwrap()));
    assert!(targets.contains(&"255.255.255.255:50009".parse().unwrap()));
    assert!(!targets.contains(&"10.0.0.5:47998".parse().unwrap()));
}

#[test]
fn targets_with_nothing_known_still_broadcast() {
    let targets = wake_targets(&[]);
    assert!(
        targets
            .iter()
            .all(|t| t.ip() == IpAddr::V4(Ipv4Addr::BROADCAST))
    );
    assert!(targets.contains(&"255.255.255.255:9".parse().unwrap()));
    assert!(targets.contains(&"255.255.255.255:47998".parse().unwrap()));
}

#[tokio::test]
async fn wake_sends_the_magic_packet_to_a_known_address() {
    let listener = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    // The first stream port is the HTTP port + 9; pick the HTTP port that puts it on the listener.
    let known: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port - 9);
    let sent = wake(MAC, &[known]).await.unwrap();
    assert!(sent >= 1);
    let mut buf = [0u8; 256];
    let (n, _) = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        listener.recv_from(&mut buf),
    )
    .await
    .expect("a magic packet within 5 s")
    .unwrap();
    assert_eq!(&buf[..n], &magic_packet(MAC)[..]);
}
