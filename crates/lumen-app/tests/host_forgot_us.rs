//! B48: a Host that no longer knows this Client (its Clients were all unpaired there) answers every HTTPS request
//! with 401. Its row then is not a paired, green one: it says so in plain words, and its details offer Pair.
//!
//! Offline: a mock Host on 127.0.0.1 answers `serverinfo` over HTTP, and 401 over HTTPS once it forgot the Client,
//! as Sunshine does (R55 saw that answer). The Host list is drawn without a GPU.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use egui::epaint::MarginF32;
use lumen_app::config::{AppConfig, ConfigStore, SavedHost};
use lumen_app::hosts::{self, ConnectError, HostRow, merge_hosts};
use lumen_app::shell::connecting::{Answer, Connect};
use lumen_app::shell::phone_shots::{HostListFrame, HostListRun, painted};
use lumen_app::shell::transition;
use lumen_crypto::ClientIdentity;
use lumen_proto::ServerInfo;
use lumen_proto::discover::{DiscoveredHost, HostAddress, Source};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

const ID: &str = "ID-STUDIO";
/// The dot of a Host that is on and ready.
const GREEN: egui::Color32 = egui::Color32::from_rgb(90, 200, 120);

// ---- The mock Host ----

struct MockHost {
    port: u16,
    /// The Host still knows the Client.
    knows_us: Arc<AtomicBool>,
}

impl MockHost {
    async fn start() -> MockHost {
        lumen_app::install_tls_provider();
        let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let https = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = http.local_addr().unwrap().port();
        let https_port = https.local_addr().unwrap().port();
        let knows_us = Arc::new(AtomicBool::new(true));
        tokio::spawn(async move {
            loop {
                let (stream, _) = http.accept().await.unwrap();
                tokio::spawn(answer(stream, https_port, None));
            }
        });
        let acceptor = TlsAcceptor::from(Arc::new(server_tls_config()));
        let knows = knows_us.clone();
        tokio::spawn(async move {
            loop {
                let (stream, _) = https.accept().await.unwrap();
                let (acceptor, knows) = (acceptor.clone(), knows.clone());
                tokio::spawn(async move {
                    if let Ok(tls) = acceptor.accept(stream).await {
                        answer(tls, https_port, Some(knows)).await;
                    }
                });
            }
        });
        MockHost { port, knows_us }
    }

    fn forget_us(&self) {
        self.knows_us.store(false, Ordering::Relaxed);
    }

    fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// What a search finds: the Host answers, forgotten or not.
    fn found(&self) -> Vec<DiscoveredHost> {
        vec![DiscoveredHost {
            unique_id: ID.into(),
            info: ServerInfo {
                hostname: "studio".into(),
                unique_id: ID.into(),
                ..Default::default()
            },
            addresses: vec![HostAddress {
                address: "127.0.0.1".into(),
                port: self.port,
                source: Source::Manual,
                label: None,
            }],
        }]
    }
}

/// Answers one request and closes. `knows_us`: over HTTPS, whether the Host knows the Client.
async fn answer(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    https_port: u16,
    knows_us: Option<Arc<AtomicBool>>,
) {
    let mut request = Vec::new();
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read_buf(&mut request).await {
            Ok(n) if n > 0 => {}
            _ => return,
        }
    }
    let request = String::from_utf8_lossy(&request).into_owned();
    let https = knows_us.is_some();
    let forgot = knows_us.is_some_and(|k| !k.load(Ordering::Relaxed));
    let (status, message, body) = if forgot {
        let why = "The client is not authorized. Certificate verification failed.";
        (401, why, String::new())
    } else if request.starts_with("GET /serverinfo") {
        let body = format!(
            "<hostname>studio</hostname><appversion>7.1.431.-1</appversion><uniqueid>{ID}</uniqueid>\
             <HttpsPort>{https_port}</HttpsPort><PairStatus>{}</PairStatus><currentgame>0</currentgame>\
             <state>SUNSHINE_SERVER_FREE</state>",
            u8::from(https)
        );
        (200, "OK", body)
    } else if request.starts_with("GET /applist") {
        let app = "<App><AppTitle>Desktop</AppTitle><ID>1</ID></App>";
        (200, "OK", app.to_string())
    } else {
        (404, "Not Found", String::new())
    };
    let xml = format!("<root status_code=\"{status}\" status_message=\"{message}\">{body}</root>");
    let reply = format!(
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{xml}",
        xml.len()
    );
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn host_identity() -> &'static ClientIdentity {
    static ID: OnceLock<ClientIdentity> = OnceLock::new();
    ID.get_or_init(|| ClientIdentity::generate().unwrap())
}

/// Any client certificate passes the handshake, as on Sunshine: the 401 comes after it.
fn server_tls_config() -> rustls::ServerConfig {
    let provider = rustls::crypto::CryptoProvider::get_default().unwrap().clone();
    let verifier = AnyClientCert(provider.signature_verification_algorithms);
    let key = host_identity().key_pkcs8_der().unwrap().to_vec();
    rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(Arc::new(verifier))
        .with_single_cert(
            vec![CertificateDer::from(host_identity().cert_der().to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        )
        .unwrap()
}

#[derive(Debug)]
struct AnyClientCert(rustls::crypto::WebPkiSupportedAlgorithms);

impl ClientCertVerifier for AnyClientCert {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.0)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.0)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.supported_schemes()
    }
}

// ---- The app ----

/// A config dir and config in which the mock Host is paired.
fn paired_with(host: &MockHost) -> (tempfile::TempDir, ConfigStore, AppConfig) {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    store
        .save_host_cert(ID, host_identity().cert_der())
        .unwrap();
    let mut config = AppConfig::default();
    config.upsert_host(SavedHost {
        name: "studio".into(),
        unique_id: ID.into(),
        addresses: vec![host.address()],
        paired: true,
        mac: None,
    });
    (dir, store, config)
}

fn click(pos: egui::Pos2) -> Vec<egui::Event> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    vec![egui::Event::PointerMoved(pos), button(true), button(false)]
}

/// The Host list with `rows` on an upright phone, and then with the first Host's details open.
fn list_and_details(rows: &[HostRow]) -> (HostListFrame, HostListFrame) {
    // An iPhone's status bar and home indicator.
    let insets = MarginF32 { left: 0.0, right: 0.0, top: 59.0, bottom: 34.0 };
    let mut run = HostListRun::new(egui::vec2(390.0, 844.0), insets);
    for i in 0..3 {
        run.frame(f64::from(i), false, rows, vec![]);
    }
    let list = run.frame(3.0, false, rows, vec![]);
    let more = list.all("Details")[0].center();
    run.frame(4.0, false, rows, click(more));
    run.frame(5.0, false, rows, vec![]);
    (list, run.frame(6.0, false, rows, vec![]))
}

fn says(frame: &HostListFrame, words: &str) -> bool {
    frame.painted.iter().any(|(t, _)| t.contains(words))
}

#[tokio::test]
async fn a_401_makes_the_row_unpaired_and_its_details_offer_pair() {
    let host = MockHost::start().await;
    let (_dir, store, mut config) = paired_with(&host);
    let saved = config.host(ID).unwrap().clone();
    assert!(hosts::connect(&store, &config, &saved).await.is_ok());

    host.forget_us();
    let error = hosts::connect(&store, &config, &saved).await.err().unwrap();
    assert_eq!(error, ConnectError::ForgotUs);
    let rows = hosts::host_forgot_us(&mut config, &host.found(), ID);

    let (list, details) = list_and_details(&rows);
    assert!(!list.dots.contains(&GREEN), "the Host keeps its green dot");
    assert!(!rows[0].paired);
    assert!(says(&list, "No longer knows this device"));
    assert!(!details.all("Pair").is_empty(), "no Pair in the details");
    assert!(details.all("Connect").is_empty(), "Connect in the details");
    assert!(!details.all("Forget").is_empty(), "no Forget in the details");
    assert!(says(&details, "no longer knows this device"));

    // After a restart and another search too.
    store.save(&config).unwrap();
    let mut config = store.load().unwrap();
    assert_eq!(merge_hosts(&config, &host.found()), rows);

    // Paired again: Connect is back, and nothing of it stays.
    config.upsert_host(saved);
    let rows = merge_hosts(&config, &host.found());
    let (list, details) = list_and_details(&rows);
    assert!(list.dots.contains(&GREEN));
    assert!(!details.all("Connect").is_empty());
    assert!(!says(&details, "no longer knows this device"));
}

/// The Host forgets the Client after `connect` reached it: any later request tells.
#[tokio::test]
async fn a_later_401_tells_too() {
    let host = MockHost::start().await;
    let (_dir, store, config) = paired_with(&host);
    let saved = config.host(ID).unwrap().clone();
    let connected = hosts::connect(&store, &config, &saved).await.ok().unwrap();
    let client = connected.client.clone();
    assert!(hosts::desktop_app(&connected.client).await.is_ok());
    assert!(!client.host_forgot_us());

    host.forget_us();
    let error = hosts::desktop_app(&connected.client).await.unwrap_err();
    assert_eq!(error, ConnectError::ForgotUs);
    assert!(client.host_forgot_us(), "a clone of the client knows");
}

/// A Host that does not answer is still paired.
#[tokio::test]
async fn no_answer_is_not_forgotten() {
    let host = MockHost::start().await;
    let (_dir, store, config) = paired_with(&host);
    let mut saved = config.host(ID).unwrap().clone();
    // Nothing listens on port 1.
    saved.addresses = vec!["127.0.0.1:1".into()];
    let error = hosts::connect(&store, &config, &saved).await.err().unwrap();
    assert!(matches!(error, ConnectError::Other(_)), "{error:?}");
}

/// Another device at the Host's old address answers 401 over plain HTTP: nothing says it is the Host, so the Host
/// stays paired, and its next address is tried.
#[tokio::test]
async fn a_401_over_plain_http_is_not_the_hosts() {
    let host = MockHost::start().await;
    let (_dir, store, config) = paired_with(&host);
    let other = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let other_address = other.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        loop {
            let (stream, _) = other.accept().await.unwrap();
            tokio::spawn(answer(stream, 1, Some(Arc::new(AtomicBool::new(false)))));
        }
    });
    let mut saved = config.host(ID).unwrap().clone();
    saved.addresses = vec![other_address.clone()];
    let error = hosts::connect(&store, &config, &saved).await.err().unwrap();
    assert!(matches!(error, ConnectError::Other(_)), "{error:?}");
    saved.addresses = vec![other_address, host.address()];
    assert!(hosts::connect(&store, &config, &saved).await.is_ok());
}

/// The alert of a connect to a Host that forgot this Client says so and offers Pair, not Try Again.
#[test]
fn the_alert_offers_pair() {
    let ctx = egui::Context::default();
    let mut connect = Connect::new(ID.into(), "studio".into());
    connect.fail_forgotten();
    let frame = |time: f64, events: Vec<egui::Event>| {
        let raw = egui::RawInput {
            time: Some(time),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(390.0, 844.0),
            )),
            events,
            ..Default::default()
        };
        let mut answer = None;
        let mut out = ctx.run_ui(raw, |ui| {
            answer = connect.show(ui);
            transition::end_frame(ui.ctx());
        });
        std::mem::take(&mut out.textures_delta).clear();
        (answer, painted(&out))
    };
    for i in 0..3 {
        frame(f64::from(i), vec![]);
    }
    let (_, texts) = frame(3.0, vec![]);
    let find = |words: &str| texts.iter().find(|(t, _)| t.contains(words));
    assert!(find("no longer knows this device").is_some());
    assert!(find("Try Again").is_none());
    let pair = texts.iter().find(|(t, _)| t == "Pair").unwrap().1.center();
    assert_eq!(frame(4.0, click(pair)).0, Some(Answer::Pair));
}
