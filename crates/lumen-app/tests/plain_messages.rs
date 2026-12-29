//! B136: the Host list's messages after a failed Pairing and after a Stream that ended say in plain words that the
//! Host cannot be reached, as the Cannot Connect alert does (tests/connect_alert.rs). The log keeps the technical
//! reason (`on_paired` in src/shell/host_list.rs, `on_session_event` in src/shell/stream.rs).
#![cfg(not(any(target_os = "ios", target_os = "android")))]

use lumen_app::config::{AppConfig, ConfigStore};
use lumen_app::hosts::pair_host;
use lumen_app::shell::connecting::{pairing_failed, stream_ended};
use lumen_proto::http::{HostClient, HostError, LAUNCH_TIMEOUT, UniqueId};
use lumen_proto::rtsp::RtspError;
use tokio::net::TcpListener;

const UNREACHABLE: &str = "Cannot reach the computer. Check that it is on and connected to the network, and that \
    Sunshine or Apollo is running on it.";

/// A Host that goes away: it closes each connection without an answer, and after [`Gone::stop`] refuses them.
struct Gone {
    port: u16,
    closing: tokio::task::JoinHandle<()>,
}

impl Gone {
    async fn start() -> Gone {
        assert!(lumen_app::install_tls_provider());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let closing = tokio::spawn(async move {
            loop {
                drop(listener.accept().await);
            }
        });
        Gone { port, closing }
    }

    async fn stop(&mut self) {
        self.closing.abort();
        let _ = (&mut self.closing).await;
    }
}

/// The reasons come from the calls the app makes, so a change of their words shows here.
#[tokio::test]
async fn a_pairing_with_a_host_that_went_away_says_so_in_plain_words() {
    let mut host = Gone::start().await;
    let dir = tempfile::tempdir().unwrap();
    let (store, config) = (ConfigStore::at(dir.path()), AppConfig::default());
    let address = format!("127.0.0.1:{}", host.port);
    let hung_up = pair_host(&store, &config, &address, "1234").await.unwrap_err();
    host.stop().await;
    let refused = pair_host(&store, &config, &address, "1234").await.unwrap_err();
    for why in [hung_up, refused] {
        assert!(why.contains("client error"), "not the technical reason: {why}");
        assert_eq!(pairing_failed(&why), format!("Pairing failed. {UNREACHABLE}"));
    }
}

#[tokio::test]
async fn a_stream_whose_host_went_away_says_so_in_plain_words() {
    let mut host = Gone::start().await;
    let client = HostClient::new("127.0.0.1", host.port, UniqueId::random()).unwrap();
    let hung_up = client.server_info_http().await.unwrap_err();
    host.stop().await;
    let refused = client.server_info_http().await.unwrap_err();
    for error in [hung_up, refused] {
        // As launch_or_resume::running_app says it, which first asks again for 30 s.
        let why = format!("serverinfo: {error}");
        assert!(why.contains("client error"), "not the technical reason: {why}");
        assert_eq!(
            stream_ended("studio", &why),
            format!("Stream with studio ended. {UNREACHABLE}")
        );
    }
}

/// The Host answered `/resume` and was gone before RTSP.
#[tokio::test]
async fn a_host_that_goes_away_before_rtsp_says_so_in_plain_words() {
    let mut host = Gone::start().await;
    host.stop().await;
    let source = tokio::net::TcpStream::connect(("127.0.0.1", host.port)).await.unwrap_err();
    // As session.rs says it.
    let why = format!("RTSP: {}", RtspError::Io { step: "OPTIONS", source });
    assert!(why.contains("os error"), "not the technical reason: {why}");
    assert_eq!(
        stream_ended("studio", &why),
        format!("Stream with studio ended. {UNREACHABLE}")
    );
}

/// "Check that it is on" would be wrong for these: the computer answered.
#[test]
fn other_reasons_keep_their_words() {
    let pin = "the PIN typed on the Host did not match";
    assert_eq!(pairing_failed(pin), format!("Pairing failed: {pin}"));
    let slow = format!("resume: {}", HostError::Timeout(LAUNCH_TIMEOUT));
    let rtsp = format!("RTSP: {}", RtspError::Timeout { step: "OPTIONS" });
    for why in ["the Host stopped and did not come back", &slow, &rtsp] {
        assert_eq!(stream_ended("studio", why), format!("Stream with studio ended: {why}"));
    }
}
