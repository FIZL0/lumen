//! iOS LAN discovery through Bonjour, without Bonjour: synthetic DNS-SD answers (resolved services and the
//! BSD `sockaddr` bytes `DNSServiceGetAddrInfo` hands over) mapped to discovery candidates.

use std::net::IpAddr;
use std::time::Duration;

use lumen_proto::bonjour::{
    BONJOUR_SERVICE, BonjourService, Browser, bonjour_candidates, bsd_sockaddr_ip, candidates,
};
use lumen_proto::discover::{Candidate, Source};

fn ip(s: &str) -> IpAddr {
    s.parse().unwrap()
}

fn mdns(address: &str, port: u16, label: &str) -> Candidate {
    Candidate { address: address.into(), port, source: Source::Mdns, label: Some(label.into()) }
}

#[test]
fn sockaddr_in_gives_its_ipv4_address() {
    // len 16, AF_INET (2), port 47989 big-endian, 192.168.1.20, 8 bytes of zero.
    let mut b = vec![16, 2, 0xbb, 0x75, 192, 168, 1, 20];
    b.extend([0; 8]);
    assert_eq!(bsd_sockaddr_ip(&b), Some(ip("192.168.1.20")));
}

#[test]
fn sockaddr_in6_gives_its_ipv6_address() {
    // len 28, AF_INET6 (30 on Apple), port, flow info, fd00::5, scope id.
    let mut b = vec![28, 30, 0xbb, 0x75, 0, 0, 0, 0];
    b.extend([0xfd, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5]);
    b.extend([0, 0, 0, 4]);
    assert_eq!(bsd_sockaddr_ip(&b), Some(ip("fd00::5")));
}

#[test]
fn other_or_short_sockaddrs_give_nothing() {
    assert_eq!(bsd_sockaddr_ip(&[]), None);
    assert_eq!(bsd_sockaddr_ip(&[16]), None);
    assert_eq!(bsd_sockaddr_ip(&[16, 2, 0, 0, 10, 0]), None, "short sockaddr_in");
    assert_eq!(bsd_sockaddr_ip(&[28, 30, 0, 0, 0, 0, 0, 0, 0xfd]), None, "short sockaddr_in6");
    // AF_LINK (18) and Linux's AF_INET6 (10) are not addresses here.
    assert_eq!(bsd_sockaddr_ip(&[20, 18, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]), None);
    assert_eq!(bsd_sockaddr_ip(&[28, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]), None);
}

#[test]
fn services_map_to_mdns_candidates() {
    let services = vec![
        BonjourService {
            instance: "Desk PC".into(),
            host_target: "desk.local.".into(),
            port: 47989,
            // IPv6 found first, a link-local one and a repeat: IPv4 goes first, link-local and repeats go.
            addresses: vec![ip("fd00::5"), ip("fe80::1"), ip("192.168.1.20"), ip("192.168.1.20")],
        },
        BonjourService {
            instance: "box".into(),
            host_target: "box.local.".into(),
            port: 48010,
            addresses: vec![ip("192.168.1.30")],
        },
        // The same Host seen on a second interface: kept once.
        BonjourService {
            instance: "Desk PC".into(),
            host_target: "desk.local.".into(),
            port: 47989,
            addresses: vec![ip("192.168.1.20")],
        },
    ];
    assert_eq!(
        candidates(&services),
        vec![
            mdns("192.168.1.20", 47989, "Desk PC"),
            mdns("fd00::5", 47989, "Desk PC"),
            mdns("192.168.1.30", 48010, "box"),
        ]
    );
}

#[test]
fn a_service_without_a_name_has_no_label() {
    let services =
        vec![BonjourService { addresses: vec![ip("10.0.0.2")], port: 47989, ..BonjourService::default() }];
    let c = candidates(&services);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].label, None);
}

/// A browser that answers from a list, as the system's would, and checks what it was asked.
struct FakeBrowser(Result<Vec<BonjourService>, String>);

impl Browser for FakeBrowser {
    fn browse(&self, service_type: &str, wait: Duration) -> Result<Vec<BonjourService>, String> {
        assert_eq!(service_type, BONJOUR_SERVICE);
        assert_eq!(service_type, "_nvstream._tcp");
        assert_eq!(wait, Duration::from_millis(5));
        self.0.clone()
    }
}

#[tokio::test]
async fn bonjour_candidates_come_from_the_browser() {
    let services = vec![BonjourService {
        instance: "desk".into(),
        host_target: "desk.local.".into(),
        port: 47989,
        addresses: vec![ip("192.168.1.20")],
    }];
    let got = bonjour_candidates(FakeBrowser(Ok(services)), Duration::from_millis(5)).await.unwrap();
    assert_eq!(got, vec![mdns("192.168.1.20", 47989, "desk")]);

    let failed = bonjour_candidates(FakeBrowser(Err("no Bonjour".into())), Duration::from_millis(5)).await;
    assert_eq!(failed, Err("no Bonjour".to_string()));
}

/// Live, by hand, on a Mac or iPhone on a LAN where a Host announces `_nvstream._tcp`: the real DNS-SD
/// browser finds it. Only browses (multicast DNS through mDNSResponder); it sends the Host nothing.
/// `cargo test -p lumen-proto --test bonjour -- --ignored --nocapture`
#[cfg(target_vendor = "apple")]
#[test]
#[ignore = "needs a Host announcing on this machine's LAN"]
fn dns_sd_finds_hosts_on_the_lan() {
    let wait = Duration::from_secs(
        std::env::var("LUMEN_BONJOUR_WAIT").ok().and_then(|s| s.parse().ok()).unwrap_or(3),
    );
    let services = lumen_proto::bonjour::DnsSd.browse(BONJOUR_SERVICE, wait).unwrap();
    for s in &services {
        println!("{} at {} port {}: {:?}", s.instance, s.host_target, s.port, s.addresses);
    }
    assert!(!services.is_empty(), "no Host found in {wait:?}");
    assert!(!candidates(&services).is_empty(), "Hosts found, but no usable address");
}
