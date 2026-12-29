//! Host discovery against fake `serverinfo` responders and a synthetic `tailscale status --json`
//! (tests/fixtures/tailscale-status.json): Tailscale peer selection, dedupe by `uniqueid`, timeouts.
//! No mDNS and no real Tailscale: both are switched off or fed from the fixture.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use lumen_proto::HostError;
use lumen_proto::discover::{
    Candidate, DiscoverConfig, Source, TAILSCALE_APP_CLI, TailscaleSource, discover, probe, tailscale_candidates,
    tailscale_clis,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const FIXTURE: &str = include_str!("../../../tests/fixtures/tailscale-status.json");

const UNIQUE_A: &str = "AAAA0000-1111-2222-3333-444455556666";
const UNIQUE_B: &str = "BBBB0000-1111-2222-3333-444455556666";

fn serverinfo(hostname: &str, unique_id: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><root status_code="200"><hostname>{hostname}</hostname><appversion>7.1.431.-1</appversion><GfeVersion>3.23.0.74</GfeVersion><uniqueid>{unique_id}</uniqueid><HttpsPort>47984</HttpsPort><PairStatus>0</PairStatus><state>SUNSHINE_SERVER_FREE</state></root>"#
    )
}

fn install_provider() {
    #[allow(deprecated)] // rustls: ring has no post-quantum key exchange; irrelevant to plain-HTTP probes.
    let _ = rustls::crypto::ring::default_provider().install_default();
}

async fn read_head(sock: &mut TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = sock.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// A fake Host on 127.0.0.1 that answers `/serverinfo` with `body`; returns its port and a request counter.
async fn responder(body: String) -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = hits.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { return };
            let body = body.clone();
            let counter = counter.clone();
            tokio::spawn(async move {
                let Some(head) = read_head(&mut sock).await else { return };
                let path = head.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = if path.starts_with("/serverinfo?") {
                    counter.fetch_add(1, Ordering::SeqCst);
                    ("200 OK", body)
                } else {
                    ("404 Not Found", String::new())
                };
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(reply.as_bytes()).await;
            });
        }
    });
    (port, hits)
}

/// Accepts connections and never answers: a Host that hangs.
async fn silent_responder() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((sock, _)) = listener.accept().await {
            held.push(sock);
        }
    });
    port
}

/// Like [`silent_responder`], but once `release` fires it closes every held connection without answering
/// and stops listening, so the probe ends at once instead of waiting out its timeout.
async fn silent_until(release: tokio::sync::oneshot::Receiver<()>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let mut held = Vec::new();
        tokio::pin!(release);
        loop {
            tokio::select! {
                _ = &mut release => return,
                accepted = listener.accept() => match accepted {
                    Ok((sock, _)) => held.push(sock),
                    Err(_) => return,
                },
            }
        }
    });
    port
}

/// Wait until every counter has reached its expected count. Polls: the counters belong to the responders.
async fn wait_for_hits(want: &[(&Arc<AtomicUsize>, usize)]) {
    while want.iter().any(|(hits, n)| hits.load(Ordering::SeqCst) < *n) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// A probe timeout for Hosts that do answer: long enough that a loaded machine never misses one. Tests that
/// use it never wait it out, since no probe in them is left to time out.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

/// A port nothing listens on.
async fn closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().port()
}

#[test]
fn tailscale_fixture_gives_online_peers_at_ipv4_first() {
    let got = tailscale_candidates(FIXTURE, 47989).unwrap();
    let want = [
        ("desk-host", "100.64.0.10"),
        ("media-box", "100.64.0.11"),
        ("v6-only-host", "fd7a:115c:a1e0::d"),
    ];
    let want: Vec<Candidate> = want
        .iter()
        .map(|(label, ip)| Candidate {
            address: ip.to_string(),
            port: 47989,
            source: Source::Tailscale,
            label: Some(label.to_string()),
        })
        .collect();
    // Not this machine (`Self`), not the offline phone; the IPv4 address even when IPv6 is listed first;
    // the label from DNSName when HostName is empty.
    assert_eq!(got, want);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn discover_merges_by_unique_id_and_drops_silent_hosts() {
    install_provider();
    let (port_a, hits_a) = responder(serverinfo("desk", UNIQUE_A)).await;
    // The same Host on another address, sending its uniqueid in lower case.
    let (port_a2, hits_a2) = responder(serverinfo("desk", &UNIQUE_A.to_lowercase())).await;
    let (port_b, hits_b) = responder(serverinfo("box", UNIQUE_B)).await;
    // The silent Host hangs until every answering Host has been asked, then hangs up without answering: it
    // is dropped all the same, and the test does not wait out a probe timeout (that path has its own test).
    let (release, released) = tokio::sync::oneshot::channel();
    let silent = silent_until(released).await;
    let closed = closed_port().await;
    let watcher = {
        let (a, a2, b) = (hits_a.clone(), hits_a2.clone(), hits_b.clone());
        tokio::spawn(async move {
            wait_for_hits(&[(&a, 2), (&a2, 1), (&b, 1)]).await;
            let _ = release.send(());
        })
    };

    // Both IPv4 peers point at the fake Host A; the IPv6-only peer finds nothing there (A listens on IPv4).
    let status = FIXTURE
        .replace("\"100.64.0.10\"", "\"127.0.0.1\"")
        .replace("\"100.64.0.11\"", "\"127.0.0.1\"")
        .replace("\"fd7a:115c:a1e0::d\"", "\"::1\"");
    let config = DiscoverConfig {
        mdns: None,
        tailscale: TailscaleSource::StatusJson(status),
        tailscale_port: port_a,
        manual: vec![
            format!("127.0.0.1:{port_a}"),
            format!("localhost:{port_a}"),
            format!("127.0.0.1:{port_a2}"),
            format!("127.0.0.1:{port_b}"),
            format!("127.0.0.1:{silent}"),
            format!("127.0.0.1:{closed}"),
            "a:b:c".to_string(),
        ],
        tailnet_names: Vec::new(),
        probe_timeout: ANSWER_TIMEOUT,
    };

    let hosts = discover(&config).await;
    watcher.abort();
    let summary: Vec<_> = hosts
        .iter()
        .map(|h| {
            let addrs: Vec<_> = h.addresses.iter().map(|a| (a.address.clone(), a.port, a.source)).collect();
            (h.info.hostname.clone(), h.unique_id.clone(), addrs)
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("box".to_string(), UNIQUE_B.to_string(), vec![("127.0.0.1".to_string(), port_b, Source::Manual)]),
            (
                "desk".to_string(),
                UNIQUE_A.to_string(),
                vec![
                    // Also both Tailscale peers' candidate: probed once, kept as Manual.
                    ("127.0.0.1".to_string(), port_a, Source::Manual),
                    ("localhost".to_string(), port_a, Source::Manual),
                    ("127.0.0.1".to_string(), port_a2, Source::Manual),
                ],
            ),
        ],
    );
    // 127.0.0.1:A once (three candidates) plus localhost:A once.
    assert_eq!(hits_a.load(Ordering::SeqCst), 2);
    assert_eq!(hits_a2.load(Ordering::SeqCst), 1);
    assert_eq!(hits_b.load(Ordering::SeqCst), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tailscale_peer_found_only_by_tailscale() {
    install_provider();
    let (port, hits) = responder(serverinfo("desk", UNIQUE_A)).await;
    // Only desk-host reaches the fake Host; the others point at loopback IPv6, where nothing listens.
    let status = FIXTURE
        .replace("\"100.64.0.10\"", "\"127.0.0.1\"")
        .replace("\"100.64.0.11\"", "\"::1\"")
        .replace("\"fd7a:115c:a1e0::d\"", "\"::1\"");
    let config = DiscoverConfig {
        mdns: None,
        tailscale: TailscaleSource::StatusJson(status),
        tailscale_port: port,
        manual: Vec::new(),
        tailnet_names: Vec::new(),
        probe_timeout: ANSWER_TIMEOUT,
    };
    let hosts = discover(&config).await;
    assert_eq!(hosts.len(), 1, "{hosts:?}");
    let a = &hosts[0].addresses;
    assert_eq!(a.len(), 1);
    assert_eq!((a[0].address.as_str(), a[0].port, a[0].source), ("127.0.0.1", port, Source::Tailscale));
    assert_eq!(a[0].label.as_deref(), Some("desk-host"));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn probe_of_a_silent_host_times_out() {
    install_provider();
    let silent = silent_responder().await;
    let started = Instant::now();
    let timeout = Duration::from_millis(300);
    let result = probe("127.0.0.1", silent, timeout).await;
    let took = started.elapsed();
    assert!(matches!(result, Err(HostError::Timeout(t)) if t == timeout), "{result:?}");
    // A timer never fires early; how late it fires depends on the machine's load, so there is no upper bound.
    assert!(took >= timeout, "took {took:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn discover_drops_a_host_that_times_out() {
    install_provider();
    // Nothing here answers, so a short timeout cannot make a loaded machine miss a Host.
    let silent = silent_responder().await;
    let config = DiscoverConfig {
        mdns: None,
        tailscale: TailscaleSource::Off,
        manual: vec![format!("127.0.0.1:{silent}")],
        probe_timeout: Duration::from_millis(300),
        ..DiscoverConfig::default()
    };
    let started = Instant::now();
    let hosts = discover(&config).await;
    assert!(hosts.is_empty(), "{hosts:?}");
    assert!(started.elapsed() >= config.probe_timeout, "took {:?}", started.elapsed());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_to_probe_finds_nothing() {
    install_provider();
    let config = DiscoverConfig {
        mdns: None,
        tailscale: TailscaleSource::StatusJson("not json".into()),
        manual: Vec::new(),
        ..DiscoverConfig::default()
    };
    assert!(discover(&config).await.is_empty());
}

#[test]
fn magicdns_labels_follow_tailscale_naming() {
    use lumen_proto::discover::magicdns_label;
    assert_eq!(magicdns_label("DESKTOP-AB12").as_deref(), Some("desktop-ab12"));
    assert_eq!(magicdns_label("desk.local").as_deref(), Some("desk"));
    assert_eq!(magicdns_label(" Ryan's PC ").as_deref(), Some("ryan-s-pc"));
    assert_eq!(magicdns_label("-box-").as_deref(), Some("box"));
    assert_eq!(magicdns_label(&"a".repeat(80)).map(|l| l.len()), Some(63));
    for none in ["", "  ", "---", ".local", "!!"] {
        assert_eq!(magicdns_label(none), None, "{none:?}");
    }
}

#[test]
fn magicdns_candidates_are_one_per_label() {
    use lumen_proto::discover::magicdns_candidates;
    let names = ["Desk".to_string(), "desk.local".into(), String::new(), "Box".into()];
    let c = magicdns_candidates(&names, 47989);
    let got: Vec<_> = c.iter().map(|c| (c.address.as_str(), c.port, c.source, c.label.as_deref())).collect();
    assert_eq!(
        got,
        vec![
            ("desk", 47989, Source::Tailscale, Some("desk")),
            ("box", 47989, Source::Tailscale, Some("box")),
        ]
    );
}

/// iOS and Android: no tailscale CLI or LocalAPI, so a saved Host is probed at its MagicDNS name.
/// `localhost` stands in for the peer's name: it resolves offline, as MagicDNS resolves a peer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn magicdns_finds_a_saved_host_by_name() {
    install_provider();
    let (port, hits) = responder(serverinfo("localhost", UNIQUE_A)).await;
    let config = DiscoverConfig {
        mdns: None,
        tailscale: TailscaleSource::MagicDns,
        tailscale_port: port,
        tailnet_names: vec!["localhost".into(), "LocalHost.lan".into(), " ".into()],
        probe_timeout: ANSWER_TIMEOUT,
        ..DiscoverConfig::default()
    };
    let hosts = discover(&config).await;
    assert_eq!(hosts.len(), 1, "{hosts:?}");
    assert_eq!(hosts[0].unique_id, UNIQUE_A);
    let a = &hosts[0].addresses;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].address.as_str(), a[0].port, a[0].source), ("localhost", port, Source::Tailscale));
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    // Off skips the names.
    let off = DiscoverConfig { tailscale: TailscaleSource::Off, ..config };
    assert!(discover(&off).await.is_empty());
}

/// An app started from Finder has no `tailscale` on its PATH, so on macOS the Tailscale app's own command is next.
#[test]
fn macos_also_tries_the_tailscale_app() {
    assert_eq!(tailscale_clis("macos"), ["tailscale", TAILSCALE_APP_CLI]);
    for os in ["linux", "windows"] {
        assert_eq!(tailscale_clis(os), ["tailscale"], "{os}");
    }
}

/// The CLI on the PATH is missing: the next one is asked, as a command and not as the app.
#[cfg(unix)]
#[tokio::test]
async fn a_missing_tailscale_cli_falls_back_to_the_app() {
    use lumen_proto::discover::tailscale_cli_status;
    let app = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/fake-tailscale-app.sh");
    let json = tailscale_cli_status(&["lumen-test-no-such-tailscale", app]).await.unwrap();
    assert_eq!(json, FIXTURE);

    let err = tailscale_cli_status(&["lumen-test-no-such-tailscale", "/nonexistent/Tailscale"]).await.unwrap_err();
    assert!(err.contains("lumen-test-no-such-tailscale: ") && err.contains("/nonexistent/Tailscale: "), "{err}");
}
