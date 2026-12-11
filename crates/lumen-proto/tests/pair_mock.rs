//! Pairing and the HTTP API against an in-test mock Host.
//!
//! The mock Host does the Host side of pairing with lumen-crypto, as Sunshine does (`SUN nvhttp.cpp`): one
//! pending session per `uniqueid` (409 for a second one), any failed step drops the session, and HTTPS needs
//! a client certificate stored at pairing. The person typing the PIN is simulated: the mock knows its PIN.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use lumen_crypto::pairing::{
    cert_pem_to_der, cert_public_key, cert_signature, challenge_hash, derive_aes_key, sign_sha256, verify_sha256,
};
use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::http::{HostError, LaunchRequest, hex, unhex};
use lumen_proto::{HostClient, PairError, UniqueId, pair};
use rand_core::{OsRng, RngCore};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

const DEVICE: &str = "lumen test";

/// (Client, Host) identities, RSA 2048 (ring's TLS needs at least 2048 bits), made once per test run.
fn identities() -> &'static (ClientIdentity, ClientIdentity) {
    static IDS: OnceLock<(ClientIdentity, ClientIdentity)> = OnceLock::new();
    // Two threads: 2048-bit key generation is the slow part of this test in a debug build.
    IDS.get_or_init(|| {
        std::thread::scope(|s| {
            let host = s.spawn(|| ClientIdentity::generate().unwrap());
            (ClientIdentity::generate().unwrap(), host.join().unwrap())
        })
    })
}

fn client_identity() -> &'static ClientIdentity {
    &identities().0
}

fn host_identity() -> &'static ClientIdentity {
    &identities().1
}

fn nonce() -> [u8; 16] {
    let mut n = [0u8; 16];
    OsRng.fill_bytes(&mut n);
    n
}

#[derive(Clone, Debug)]
struct Logged {
    https: bool,
    path: String,
    query: HashMap<String, String>,
}

impl Logged {
    fn is_cancel(&self) -> bool {
        self.path == "/pair" && self.query.get("clientpairingsecret").is_some_and(|s| s.len() <= 32)
    }

    fn pair_step(&self) -> Option<&str> {
        if self.path != "/pair" {
            return None;
        }
        if self.is_cancel() {
            return Some("cancel");
        }
        if let Some(p) = self.query.get("phrase") {
            return Some(p.as_str());
        }
        ["clientchallenge", "serverchallengeresp", "clientpairingsecret"].into_iter().find(|k| self.query.contains_key(*k))
    }
}

struct Session {
    client_cert_pem: Vec<u8>,
    aes: Option<AesKey>,
    phase: u8,
    server_secret: [u8; 16],
    server_challenge: [u8; 16],
    client_hash: Vec<u8>,
}

#[derive(Default)]
struct State {
    pin: String,
    app_version: String,
    hold_step1: bool,
    sessions: HashMap<String, Session>,
    paired: Vec<Vec<u8>>,
    log: Vec<Logged>,
    running: Option<u32>,
    last_launch: Option<HashMap<String, String>>,
    https_port: u16,
}

struct MockHost {
    state: Arc<Mutex<State>>,
    http: SocketAddr,
}

#[derive(Clone, Copy)]
struct Options {
    pin: &'static str,
    app_version: &'static str,
    /// Step 1 never answers, as when nobody types the PIN.
    hold_step1: bool,
}

const SUNSHINE: Options = Options { pin: "4821", app_version: "7.1.431.-1", hold_step1: false };

impl MockHost {
    async fn start(opts: Options) -> Self {
        install_crypto_provider();
        let state = Arc::new(Mutex::new(State {
            pin: opts.pin.into(),
            app_version: opts.app_version.into(),
            hold_step1: opts.hold_step1,
            ..State::default()
        }));
        let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let https = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let http_addr = http.local_addr().unwrap();
        state.lock().unwrap().https_port = https.local_addr().unwrap().port();

        let st = state.clone();
        tokio::spawn(async move {
            loop {
                let (stream, _) = http.accept().await.unwrap();
                let st = st.clone();
                tokio::spawn(async move {
                    let svc = service_fn(move |req| {
                        let st = st.clone();
                        async move { Ok::<_, Infallible>(handle(&st, req, false, None).await) }
                    });
                    let _ = hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), svc).await;
                });
            }
        });

        let acceptor = TlsAcceptor::from(Arc::new(server_tls_config()));
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                let (stream, _) = https.accept().await.unwrap();
                let st = st.clone();
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let Ok(tls) = acceptor.accept(stream).await else { return };
                    let peer = tls.get_ref().1.peer_certificates().and_then(|c| c.first()).map(|c| c.as_ref().to_vec());
                    let svc = service_fn(move |req| {
                        let st = st.clone();
                        let peer = peer.clone();
                        async move { Ok::<_, Infallible>(handle(&st, req, true, peer).await) }
                    });
                    let _ = hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(tls), svc).await;
                });
            }
        });
        Self { state, http: http_addr }
    }

    fn client(&self) -> HostClient {
        HostClient::new("127.0.0.1", self.http.port(), UniqueId::random()).unwrap()
    }

    fn log(&self) -> Vec<Logged> {
        self.state.lock().unwrap().log.clone()
    }

    fn pair_steps(&self) -> Vec<String> {
        self.log().iter().filter_map(|l| l.pair_step().map(str::to_string)).collect()
    }

    fn pending_sessions(&self) -> usize {
        self.state.lock().unwrap().sessions.len()
    }

    /// Wait (at most 5 s) until `f` holds.
    async fn wait_for(&self, what: &str, f: impl Fn(&State) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !f(&self.state.lock().unwrap()) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

/// What a lumen app does at start-up: lumen-proto uses rustls's process-wide provider.
fn install_crypto_provider() {
    #[allow(deprecated)] // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Mutual TLS like Sunshine: any client certificate is let through the handshake, the HTTP layer checks it.
fn server_tls_config() -> rustls::ServerConfig {
    let provider = rustls::crypto::CryptoProvider::get_default().unwrap().clone();
    let verifier = AnyClientCert { algorithms: provider.signature_verification_algorithms };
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

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = unhex(&s[i + 1..i + 3])
        {
            out.push(v[0]);
            i += 3;
            continue;
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

fn xml(status: u32, message: &str, body: &str) -> String {
    let msg = if message.is_empty() { String::new() } else { format!(" status_message=\"{message}\"") };
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<root status_code=\"{status}\"{msg}>{body}</root>")
}

fn reply(http_status: u16, body: String) -> Response<Full<Bytes>> {
    Response::builder().status(http_status).body(Full::new(Bytes::from(body))).unwrap()
}

async fn handle(
    state: &Mutex<State>,
    req: Request<Incoming>,
    https: bool,
    peer: Option<Vec<u8>>,
) -> Response<Full<Bytes>> {
    let path = req.uri().path().to_string();
    let query: HashMap<String, String> = req
        .uri()
        .query()
        .unwrap_or("")
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), percent_decode(v)))
        .collect();
    let hold = {
        let mut st = state.lock().unwrap();
        st.log.push(Logged { https, path: path.clone(), query: query.clone() });
        let paired_peer = peer.as_ref().is_some_and(|p| st.paired.contains(p));
        if https && path != "/serverinfo" && path != "/pair" && !paired_peer {
            return reply(401, xml(401, "The client is not authorized. Certificate verification failed.", ""));
        }
        match path.as_str() {
            "/serverinfo" => {
                let busy = st.running.is_some();
                let body = format!(
                    "<hostname>mock</hostname><appversion>{}</appversion><GfeVersion>3.23.0.74</GfeVersion>\
                     <uniqueid>MOCK</uniqueid><HttpsPort>{}</HttpsPort><ExternalPort>{}</ExternalPort>\
                     <mac>{}</mac><PairStatus>{}</PairStatus><currentgame>{}</currentgame><state>{}</state>",
                    st.app_version,
                    st.https_port,
                    0,
                    if https { "02:00:00:00:00:01" } else { "00:00:00:00:00:00" },
                    u8::from(https && paired_peer),
                    st.running.unwrap_or(0),
                    if busy { "SUNSHINE_SERVER_BUSY" } else { "SUNSHINE_SERVER_FREE" },
                );
                return reply(200, xml(200, "", &body));
            }
            "/pair" => match pair_step(&mut st, &query, https) {
                Some(body) => return reply(200, body),
                None => true,
            },
            "/applist" => {
                return reply(200, xml(200, "", "<App><IsHdrSupported>0</IsHdrSupported><AppTitle>Desktop</AppTitle><ID>1</ID></App>"));
            }
            "/launch" => {
                if st.running.is_some() {
                    return reply(200, xml(400, "An app is already running on this host", "<gamesession>0</gamesession>"));
                }
                st.running = query.get("appid").and_then(|a| a.parse().ok());
                st.last_launch = Some(query.clone());
                return reply(200, xml(200, "", "<sessionUrl0>rtspenc://127.0.0.1:48010</sessionUrl0><gamesession>1</gamesession>"));
            }
            "/resume" => {
                if st.running.is_none() {
                    return reply(200, xml(503, "No running app to resume", "<resume>0</resume>"));
                }
                st.last_launch = Some(query.clone());
                return reply(200, xml(200, "", "<sessionUrl0>rtspenc://127.0.0.1:48010</sessionUrl0><resume>1</resume>"));
            }
            "/cancel" => {
                st.running = None;
                return reply(200, xml(200, "", "<cancel>1</cancel>"));
            }
            _ => return reply(404, xml(404, "Not Found", "")),
        }
    };
    // Step 1 held: nobody types the PIN.
    assert!(hold);
    std::future::pending::<()>().await;
    unreachable!()
}

/// The Host side of one `/pair` request. `None`: hold the reply (step 1 with `hold_step1`).
fn pair_step(st: &mut State, q: &HashMap<String, String>, https: bool) -> Option<String> {
    let Some(uid) = q.get("uniqueid").cloned() else {
        return Some(xml(400, "Missing uniqueid parameter", ""));
    };
    let fail = |st: &mut State, msg: &str| {
        st.sessions.remove(&uid);
        Some(xml(400, msg, "<paired>0</paired>"))
    };
    match q.get("phrase").map(String::as_str) {
        Some("getservercert") => {
            if st.sessions.contains_key(&uid) {
                return Some(xml(409, "A pairing session with this uniqueid already exists", "<paired>0</paired>"));
            }
            let salt: [u8; 16] = unhex(&q["salt"]).unwrap().try_into().unwrap();
            let aes = (!st.hold_step1).then(|| derive_aes_key(&salt, &st.pin));
            let client_cert_pem = unhex(&q["clientcert"]).unwrap();
            st.sessions.insert(
                uid,
                Session {
                    client_cert_pem,
                    aes,
                    phase: 1,
                    server_secret: nonce(),
                    server_challenge: nonce(),
                    client_hash: vec![],
                },
            );
            if st.hold_step1 {
                return None;
            }
            let body = format!("<paired>1</paired><plaincert>{}</plaincert>", hex(host_identity().cert_pem().as_bytes()));
            return Some(xml(200, "", &body));
        }
        Some("pairchallenge") if https => return Some(xml(200, "", "<paired>1</paired>")),
        _ => {}
    }
    let Some(sess) = st.sessions.get_mut(&uid) else {
        return Some(xml(400, "Invalid uniqueid", ""));
    };
    let host_sig = host_identity().cert_signature();
    if let Some(c) = q.get("clientchallenge") {
        if sess.phase != 1 {
            return fail(st, "Out of order call to clientchallenge");
        }
        let aes = sess.aes.clone().unwrap();
        let challenge = aes.decrypt(&unhex(c).unwrap()).unwrap();
        let mut plain = challenge_hash(&challenge[..16], &host_sig, &sess.server_secret).to_vec();
        plain.extend(sess.server_challenge);
        sess.phase = 2;
        let body = format!("<paired>1</paired><challengeresponse>{}</challengeresponse>", hex(&aes.encrypt(&plain)));
        Some(xml(200, "", &body))
    } else if let Some(r) = q.get("serverchallengeresp") {
        if sess.phase != 2 {
            return fail(st, "Out of order call to serverchallengeresp");
        }
        let aes = sess.aes.clone().unwrap();
        sess.client_hash = aes.decrypt(&unhex(r).unwrap()).unwrap()[..32].to_vec();
        let mut secret = sess.server_secret.to_vec();
        secret.extend(sign_sha256(host_identity().private_key(), &sess.server_secret));
        sess.phase = 3;
        Some(xml(200, "", &format!("<paired>1</paired><pairingsecret>{}</pairingsecret>", hex(&secret))))
    } else if let Some(s) = q.get("clientpairingsecret") {
        if sess.phase != 3 {
            return fail(st, "Out of order call to clientpairingsecret");
        }
        let data = unhex(s).unwrap_or_default();
        if data.len() <= 16 {
            return fail(st, "Client pairing secret too short");
        }
        let (secret, sig) = data.split_at(16);
        let der = cert_pem_to_der(&sess.client_cert_pem).unwrap();
        let hash_ok = challenge_hash(&sess.server_challenge, &cert_signature(&der).unwrap(), secret) == sess.client_hash[..];
        let sig_ok = verify_sha256(&cert_public_key(&der).unwrap(), secret, sig);
        st.sessions.remove(&uid);
        if hash_ok && sig_ok {
            st.paired.push(der);
            Some(xml(200, "", "<paired>1</paired>"))
        } else {
            Some(xml(200, "", "<paired>0</paired>"))
        }
    } else {
        fail(st, "Invalid pairing request")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn pairs_then_calls_the_host_over_pinned_https() {
    let host = MockHost::start(SUNSHINE).await;
    let client = host.client();
    let paired = pair(&client, client_identity(), "4821", DEVICE).await.unwrap();

    assert_eq!(paired.host_cert_der, host_identity().cert_der());
    assert_eq!(paired.server_info.hostname, "mock");
    assert_eq!(
        host.pair_steps(),
        ["getservercert", "clientchallenge", "serverchallengeresp", "clientpairingsecret", "pairchallenge"]
    );
    let log = host.log();
    assert!(log.iter().all(|l| l.query.get("uniqueid") == Some(&client.unique_id().to_string())));
    assert!(log.iter().filter(|l| l.path == "/pair").all(|l| l.query["devicename"] == DEVICE));
    assert!(log.last().unwrap().https, "pairchallenge goes over HTTPS");
    assert_eq!(host.pending_sessions(), 0);

    let api = &paired.client;
    let info = api.server_info().await.unwrap();
    assert!(info.paired, "HTTPS serverinfo shows PairStatus 1");
    assert_eq!(info.mac.as_deref(), Some("02:00:00:00:00:01"));
    let apps = api.app_list().await.unwrap();
    assert_eq!(apps[0].title, "Desktop");

    let key = AesKey::from_bytes([0x5a; 16]);
    let req = LaunchRequest::new(apps[0].id, 1920, 1080, 60, key, 0x0102_0304);
    assert_eq!(api.launch(&req).await.unwrap().session_url, "rtspenc://127.0.0.1:48010");
    let sent = host.state.lock().unwrap().last_launch.clone().unwrap();
    assert_eq!(sent["rikey"], "5a".repeat(16));
    assert_eq!(sent["rikeyid"], "16909060");
    assert_eq!(sent["mode"], "1920x1080x60");
    assert!(api.server_info().await.unwrap().busy());
    assert!(matches!(api.launch(&req).await, Err(HostError::Status { code: 400, .. })));
    assert!(api.resume(&req).await.is_ok());
    assert!(api.cancel().await.unwrap());
    assert!(!api.server_info().await.unwrap().busy());
    assert!(matches!(api.resume(&req).await, Err(HostError::Status { code: 503, .. })));
    assert!(!host.log().iter().any(Logged::is_cancel));
}

#[tokio::test(flavor = "multi_thread")]
async fn wrong_pin_ends_with_the_cancel_request() {
    let host = MockHost::start(SUNSHINE).await;
    let client = host.client();
    let err = pair(&client, client_identity(), "1234", DEVICE).await.unwrap_err();
    assert!(err.is_wrong_pin(), "{err:?}");

    // The Client checks the PIN before step 4, so its secret never leaves; then it cancels.
    assert_eq!(host.pair_steps(), ["getservercert", "clientchallenge", "serverchallengeresp", "cancel"]);
    assert!(host.log().last().unwrap().is_cancel(), "the last request is the cancel request");
    assert_eq!(host.pending_sessions(), 0, "the Host dropped the half-finished session");
    assert!(host.state.lock().unwrap().paired.is_empty());

    // The same Client (same uniqueid) can try again at once: no 409.
    let paired = pair(&client, client_identity(), "4821", DEVICE).await.unwrap();
    assert!(paired.client.server_info().await.unwrap().paired);
}

#[tokio::test(flavor = "multi_thread")]
async fn stale_session_is_cancelled_and_step_one_retried() {
    let host = MockHost::start(SUNSHINE).await;
    let client = host.client();
    host.state.lock().unwrap().sessions.insert(
        client.unique_id().to_string(),
        Session {
            client_cert_pem: vec![],
            aes: None,
            phase: 1,
            server_secret: [0; 16],
            server_challenge: [0; 16],
            client_hash: vec![],
        },
    );
    pair(&client, client_identity(), "4821", DEVICE).await.unwrap();
    let steps = host.pair_steps();
    assert_eq!(steps[..3], ["getservercert", "cancel", "getservercert"]);
    assert_eq!(steps.last().unwrap(), "pairchallenge");
}

#[tokio::test(flavor = "multi_thread")]
async fn giving_up_while_waiting_for_the_pin_sends_the_cancel_request() {
    let host = MockHost::start(Options { hold_step1: true, ..SUNSHINE }).await;
    let client = host.client();
    let task = tokio::spawn({
        let client = client.clone();
        async move { pair(&client, client_identity(), "4821", DEVICE).await }
    });
    host.wait_for("the pending pairing", |s| !s.sessions.is_empty()).await;
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    host.wait_for("the cancel request", |s| s.log.iter().any(Logged::is_cancel)).await;
    assert_eq!(host.pending_sessions(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn hosts_older_than_gen_7_are_refused_before_pairing() {
    let host = MockHost::start(Options { app_version: "5.0.0.0", ..SUNSHINE }).await;
    let err = pair(&host.client(), client_identity(), "4821", DEVICE).await.unwrap_err();
    assert!(matches!(err, PairError::UnsupportedHost(_)), "{err:?}");
    assert!(host.pair_steps().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn invalid_pin_sends_nothing() {
    let host = MockHost::start(SUNSHINE).await;
    let err = pair(&host.client(), client_identity(), "12a4", DEVICE).await.unwrap_err();
    assert!(matches!(err, PairError::Crypto(lumen_crypto::PairingError::InvalidPin)), "{err:?}");
    assert!(host.log().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn https_accepts_only_the_pinned_host_certificate() {
    let host = MockHost::start(SUNSHINE).await;
    let client = host.client();
    let https_port = Some(host.state.lock().unwrap().https_port);

    // Pinned to some other certificate: the TLS handshake fails, no request reaches the Host.
    let wrong = client.pinned(client_identity(), client_identity().cert_der(), https_port).unwrap();
    let err = wrong.server_info().await.unwrap_err();
    assert!(matches!(err, HostError::Transport(_)), "{err:?}");
    assert!(host.log().iter().all(|l| !l.https));

    // The right certificate but a Client the Host never paired: the Host says 401.
    let unpaired = client.pinned(client_identity(), host_identity().cert_der(), https_port).unwrap();
    assert!(!unpaired.server_info().await.unwrap().paired);
    assert!(matches!(unpaired.app_list().await, Err(HostError::Status { code: 401, .. })));

    // HTTPS calls need pinning first.
    assert!(matches!(client.app_list().await, Err(HostError::NotPinned)));
}
