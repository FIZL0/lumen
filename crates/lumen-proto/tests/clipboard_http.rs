//! Apollo's clipboard (`/actions/clipboard?type=text`, docs/protocol.md 9.5) against an in-test mock Host.
//!
//! The mock answers as `APO nvhttp.cpp getClipboard/setClipboard` does: 401 when the Client lacks the
//! clipboard permission, 400 for a `type` other than `text`, 403 when the Client has no connected Stream,
//! else the clipboard text as a plain body (GET) or an empty 200 (POST). Its HTTPS takes only the paired
//! Client certificate.

use std::convert::Infallible;
use std::sync::{Arc, Mutex, OnceLock};

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::service::service_fn;
use hyper::{Method, Request, Response};
use hyper_util::rt::TokioIo;
use lumen_crypto::ClientIdentity;
use lumen_proto::http::{ClipboardRefusal, HostError};
use lumen_proto::{HostClient, UniqueId};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// Install the process-wide rustls provider, as the application does at start-up. Every test that builds a
/// `HostClient` or a TLS config calls it itself: tests run in parallel in any order, so none may count on
/// another having installed it first.
fn install_crypto_provider() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// (Client, Host) identities, RSA 2048, made once per test run on two threads.
fn identities() -> &'static (ClientIdentity, ClientIdentity) {
    static IDS: OnceLock<(ClientIdentity, ClientIdentity)> = OnceLock::new();
    IDS.get_or_init(|| {
        std::thread::scope(|s| {
            let host = s.spawn(|| ClientIdentity::generate().unwrap());
            (ClientIdentity::generate().unwrap(), host.join().unwrap())
        })
    })
}

struct State {
    clipboard_read: bool,
    clipboard_set: bool,
    stream_connected: bool,
    clipboard: String,
    /// (method, query) of each request the mock saw.
    log: Vec<(Method, String)>,
}

impl Default for State {
    fn default() -> Self {
        Self { clipboard_read: true, clipboard_set: true, stream_connected: true, clipboard: String::new(), log: Vec::new() }
    }
}

struct MockApollo {
    state: Arc<Mutex<State>>,
    https_port: u16,
}

impl MockApollo {
    async fn start() -> Self {
        install_crypto_provider();
        let state = Arc::new(Mutex::new(State::default()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let https_port = listener.local_addr().unwrap().port();
        let acceptor = TlsAcceptor::from(Arc::new(server_tls_config()));
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { return };
                let st = st.clone();
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let Ok(tls) = acceptor.accept(stream).await else { return };
                    let peer = tls.get_ref().1.peer_certificates().and_then(|c| c.first()).map(|c| c.as_ref().to_vec());
                    let svc = service_fn(move |req| {
                        let st = st.clone();
                        let peer = peer.clone();
                        async move { Ok::<_, Infallible>(handle(&st, req, peer).await) }
                    });
                    let _ = hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(tls), svc).await;
                });
            }
        });
        Self { state, https_port }
    }

    /// A Client pinned to this Host, as after pairing. Its HTTP port is never used.
    fn client(&self) -> HostClient {
        let (client, host) = identities();
        HostClient::new("127.0.0.1", 1, UniqueId::random())
            .unwrap()
            .pinned(client, host.cert_der(), Some(self.https_port))
            .unwrap()
    }

    fn set(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap());
    }

    fn clipboard(&self) -> String {
        self.state.lock().unwrap().clipboard.clone()
    }

    fn log(&self) -> Vec<(Method, String)> {
        self.state.lock().unwrap().log.clone()
    }
}

fn reply(status: u16, body: String) -> Response<Full<Bytes>> {
    Response::builder().status(status).body(Full::new(Bytes::from(body))).unwrap()
}

async fn handle(state: &Mutex<State>, req: Request<Incoming>, peer: Option<Vec<u8>>) -> Response<Full<Bytes>> {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let query = req.uri().query().unwrap_or("").to_string();
    let body = req.into_body().collect().await.unwrap().to_bytes();
    let mut st = state.lock().unwrap();
    st.log.push((method.clone(), query.clone()));
    if peer.as_deref() != Some(identities().0.cert_der()) {
        return reply(401, String::new());
    }
    if path != "/actions/clipboard" {
        return reply(404, String::new());
    }
    let allowed = match method {
        Method::GET => st.clipboard_read,
        Method::POST => st.clipboard_set,
        _ => return reply(405, String::new()),
    };
    if !allowed {
        return reply(401, String::new());
    }
    if !query.split('&').any(|kv| kv == "type=text") {
        return reply(400, String::new());
    }
    if !st.stream_connected {
        return reply(403, String::new());
    }
    if method == Method::GET {
        reply(200, st.clipboard.clone())
    } else {
        st.clipboard = String::from_utf8(body.to_vec()).unwrap();
        reply(200, String::new())
    }
}

/// Mutual TLS like Apollo: any client certificate passes the handshake, the HTTP layer checks it.
fn server_tls_config() -> rustls::ServerConfig {
    let provider = rustls::crypto::CryptoProvider::get_default().unwrap().clone();
    let verifier = AnyClientCert { algorithms: provider.signature_verification_algorithms };
    let host = &identities().1;
    let key = host.key_pkcs8_der().unwrap().to_vec();
    rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(Arc::new(verifier))
        .with_single_cert(
            vec![CertificateDer::from(host.cert_der().to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        )
        .unwrap()
}

#[derive(Debug)]
struct AnyClientCert {
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl ClientCertVerifier for AnyClientCert {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn get_returns_the_host_clipboard_text() {
    let host = MockApollo::start().await;
    host.set(|s| s.clipboard = "héllo\nwörld ✓".into());
    assert_eq!(host.client().clipboard_text().await.unwrap(), "héllo\nwörld ✓");
    let log = host.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert_eq!(log[0].0, Method::GET);
    assert!(log[0].1.split('&').any(|kv| kv == "type=text"), "{log:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn get_of_an_empty_clipboard_is_empty_text() {
    let host = MockApollo::start().await;
    assert_eq!(host.client().clipboard_text().await.unwrap(), "");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn set_posts_the_text_as_the_body() {
    let host = MockApollo::start().await;
    let client = host.client();
    let text = "line one\r\nline two & more = 100% ✓";
    client.set_clipboard_text(text).await.unwrap();
    assert_eq!(host.clipboard(), text);
    assert_eq!(host.log()[0].0, Method::POST);
    // And it reads back.
    assert_eq!(client.clipboard_text().await.unwrap(), text);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_connected_stream_is_a_typed_403() {
    let host = MockApollo::start().await;
    host.set(|s| {
        s.stream_connected = false;
        s.clipboard = "secret".into();
    });
    let client = host.client();
    let get = client.clipboard_text().await;
    assert!(matches!(get, Err(HostError::ClipboardRefused(ClipboardRefusal::NoStream))), "{get:?}");
    let set = client.set_clipboard_text("x").await;
    assert!(matches!(set, Err(HostError::ClipboardRefused(ClipboardRefusal::NoStream))), "{set:?}");
    assert_eq!(host.clipboard(), "secret", "a refused set must not change the clipboard");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn missing_permission_is_a_typed_401() {
    let host = MockApollo::start().await;
    host.set(|s| {
        s.clipboard_read = false;
        s.clipboard_set = false;
    });
    let client = host.client();
    let get = client.clipboard_text().await;
    assert!(matches!(get, Err(HostError::ClipboardRefused(ClipboardRefusal::NoPermission))), "{get:?}");
    let set = client.set_clipboard_text("x").await;
    assert!(matches!(set, Err(HostError::ClipboardRefused(ClipboardRefusal::NoPermission))), "{set:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn read_only_permission_allows_get_but_not_set() {
    let host = MockApollo::start().await;
    host.set(|s| {
        s.clipboard_set = false;
        s.clipboard = "kept".into();
    });
    let client = host.client();
    assert_eq!(client.clipboard_text().await.unwrap(), "kept");
    let set = client.set_clipboard_text("x").await;
    assert!(matches!(set, Err(HostError::ClipboardRefused(ClipboardRefusal::NoPermission))), "{set:?}");
    assert_eq!(host.clipboard(), "kept");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unpinned_client_needs_pairing_first() {
    install_crypto_provider();
    let client = HostClient::new("127.0.0.1", 1, UniqueId::random()).unwrap();
    assert!(matches!(client.clipboard_text().await, Err(HostError::NotPinned)));
    assert!(matches!(client.set_clipboard_text("x").await, Err(HostError::NotPinned)));
}
