//! Pairing with Apollo's one-time PIN against an in-test mock Host.
//!
//! The mock does Apollo's side (`APO nvhttp.cpp pair`, `getservercert`): a first request with `otpauth`
//! is answered at once when the hash of the one-time PIN, the salt and the passphrase matches, with a random
//! PIN when it does not or when no one-time PIN is live (Apollo sets 503 there, then overwrites it with the
//! same random-PIN answer). A first request without `otpauth` waits
//! for a person at the Host, who never comes. The rest of pairing is the usual one, with lumen-crypto.

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use lumen_crypto::pairing::{
    cert_pem_to_der, cert_public_key, cert_signature, challenge_hash, derive_aes_key, sign_sha256,
    verify_sha256,
};
use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::http::{hex, unhex};
use lumen_proto::pair_otp::otp_auth;
use lumen_proto::{HostClient, PairError, UniqueId, pair_otp};
use rand_core::{OsRng, RngCore};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

const DEVICE: &str = "lumen test";
const OTP: &str = "4821";
const PASSPHRASE: &str = "correct horse";

/// (Client, Host) identities, RSA 2048 (ring's TLS needs at least 2048 bits), made once per test run.
fn identities() -> &'static (ClientIdentity, ClientIdentity) {
    static IDS: OnceLock<(ClientIdentity, ClientIdentity)> = OnceLock::new();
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

struct Session {
    client_cert_pem: Vec<u8>,
    aes: AesKey,
    server_secret: [u8; 16],
    server_challenge: [u8; 16],
    client_hash: Vec<u8>,
}

#[derive(Default)]
struct State {
    /// The live one-time PIN and its passphrase; `None` when there is none or it expired.
    otp: Option<(String, String)>,
    sessions: HashMap<String, Session>,
    paired: Vec<Vec<u8>>,
    /// Every `/pair` request's query, in order.
    log: Vec<HashMap<String, String>>,
    https_port: u16,
}

struct MockApollo {
    state: Arc<Mutex<State>>,
    http: SocketAddr,
}

impl MockApollo {
    async fn start(otp: Option<(&str, &str)>) -> Self {
        install_crypto_provider();
        let state = Arc::new(Mutex::new(State {
            otp: otp.map(|(p, s)| (p.to_string(), s.to_string())),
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
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), svc)
                        .await;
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
                    let Ok(tls) = acceptor.accept(stream).await else {
                        return;
                    };
                    let peer = tls
                        .get_ref()
                        .1
                        .peer_certificates()
                        .and_then(|c| c.first())
                        .map(|c| c.as_ref().to_vec());
                    let svc = service_fn(move |req| {
                        let st = st.clone();
                        let peer = peer.clone();
                        async move { Ok::<_, Infallible>(handle(&st, req, true, peer).await) }
                    });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(tls), svc)
                        .await;
                });
            }
        });
        Self {
            state,
            http: http_addr,
        }
    }

    fn client(&self) -> HostClient {
        HostClient::new("127.0.0.1", self.http.port(), UniqueId::random()).unwrap()
    }

    fn log(&self) -> Vec<HashMap<String, String>> {
        self.state.lock().unwrap().log.clone()
    }

    /// The first request of each pairing.
    fn getservercerts(&self) -> Vec<HashMap<String, String>> {
        self.log()
            .into_iter()
            .filter(|q| q.get("phrase").is_some_and(|p| p == "getservercert"))
            .collect()
    }

    /// The pairing cancel request: a `clientpairingsecret` too short to be valid.
    fn cancels(&self) -> usize {
        self.log()
            .iter()
            .filter(|q| q.get("clientpairingsecret").is_some_and(|s| s.len() <= 32))
            .count()
    }

    fn otp_live(&self) -> bool {
        self.state.lock().unwrap().otp.is_some()
    }

    fn paired(&self) -> usize {
        self.state.lock().unwrap().paired.len()
    }
}

/// What a lumen app does at start-up: lumen-proto uses rustls's process-wide provider.
fn install_crypto_provider() {
    #[allow(deprecated)]
    // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Mutual TLS like Apollo: any client certificate is let through the handshake, the HTTP layer checks it.
fn server_tls_config() -> rustls::ServerConfig {
    let provider = rustls::crypto::CryptoProvider::get_default()
        .unwrap()
        .clone();
    let verifier = AnyClientCert {
        algorithms: provider.signature_verification_algorithms,
    };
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
    let msg = if message.is_empty() {
        String::new()
    } else {
        format!(" status_message=\"{message}\"")
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<root status_code=\"{status}\"{msg}>{body}</root>"
    )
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
    let body = {
        let mut st = state.lock().unwrap();
        let paired_peer = peer.as_ref().is_some_and(|p| st.paired.contains(p));
        match path.as_str() {
            "/serverinfo" => Some(xml(
                200,
                "",
                &format!(
                    "<hostname>mock</hostname><appversion>7.1.431.-1</appversion><uniqueid>MOCK</uniqueid>\
                     <HttpsPort>{}</HttpsPort><PairStatus>{}</PairStatus>",
                    st.https_port,
                    u8::from(https && paired_peer),
                ),
            )),
            "/pair" => {
                st.log.push(query.clone());
                if https && !paired_peer {
                    Some(xml(
                        401,
                        "The client is not authorized. Certificate verification failed.",
                        "",
                    ))
                } else {
                    pair_step(&mut st, &query, https)
                }
            }
            _ => Some(xml(404, "Not Found", "")),
        }
    };
    match body {
        Some(body) => Response::builder()
            .status(200)
            .body(Full::new(Bytes::from(body)))
            .unwrap(),
        // A first request without `otpauth`: nobody at the Host types the PIN.
        None => std::future::pending().await,
    }
}

/// Apollo's side of one `/pair` request. `None`: the reply waits for a person at the Host.
fn pair_step(st: &mut State, q: &HashMap<String, String>, https: bool) -> Option<String> {
    let uid = q.get("uniqueid").cloned().unwrap_or_default();
    let fail = |st: &mut State, msg: &str| {
        st.sessions.remove(&uid);
        Some(xml(400, msg, "<paired>0</paired>"))
    };
    match q.get("phrase").map(String::as_str) {
        Some("getservercert") => {
            let salt_hex = q["salt"].clone();
            let salt: [u8; 16] = unhex(&salt_hex).unwrap().try_into().unwrap();
            // No `otpauth`: the reply waits for a person at the Host.
            let otpauth = q.get("otpauth")?;
            let live = st.otp.clone();
            let pin = if let Some((pin, passphrase)) = live
                && otp_auth(&pin, &salt_hex, &passphrase) == *otpauth
            {
                st.otp = None;
                pin
            } else {
                // Always positive: a wrong code fails in the next steps.
                hex(&nonce())
            };
            st.sessions.insert(
                uid,
                Session {
                    client_cert_pem: unhex(&q["clientcert"]).unwrap(),
                    aes: derive_aes_key(&salt, &pin),
                    server_secret: nonce(),
                    server_challenge: nonce(),
                    client_hash: vec![],
                },
            );
            let body = format!(
                "<paired>1</paired><plaincert>{}</plaincert>",
                hex(host_identity().cert_pem().as_bytes())
            );
            return Some(xml(200, "", &body));
        }
        Some("pairchallenge") if https => return Some(xml(200, "", "<paired>1</paired>")),
        _ => {}
    }
    let Some(sess) = st.sessions.get_mut(&uid) else {
        return Some(xml(400, "Invalid uniqueid", ""));
    };
    if let Some(c) = q.get("clientchallenge") {
        let challenge = sess.aes.decrypt(&unhex(c).unwrap()).unwrap();
        let mut plain = challenge_hash(
            &challenge[..16],
            &host_identity().cert_signature(),
            &sess.server_secret,
        )
        .to_vec();
        plain.extend(sess.server_challenge);
        let body = format!(
            "<paired>1</paired><challengeresponse>{}</challengeresponse>",
            hex(&sess.aes.encrypt(&plain))
        );
        Some(xml(200, "", &body))
    } else if let Some(r) = q.get("serverchallengeresp") {
        sess.client_hash = sess.aes.decrypt(&unhex(r).unwrap()).unwrap()[..32].to_vec();
        let mut secret = sess.server_secret.to_vec();
        secret.extend(sign_sha256(
            host_identity().private_key(),
            &sess.server_secret,
        ));
        Some(xml(
            200,
            "",
            &format!(
                "<paired>1</paired><pairingsecret>{}</pairingsecret>",
                hex(&secret)
            ),
        ))
    } else if let Some(s) = q.get("clientpairingsecret") {
        let data = unhex(s).unwrap_or_default();
        if data.len() <= 16 {
            return fail(st, "Client pairing secret too short");
        }
        let (secret, sig) = data.split_at(16);
        let der = cert_pem_to_der(&sess.client_cert_pem).unwrap();
        let hash_ok = challenge_hash(
            &sess.server_challenge,
            &cert_signature(&der).unwrap(),
            secret,
        ) == sess.client_hash[..];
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

#[test]
fn otpauth_is_upper_case_sha256_of_pin_salt_and_passphrase() {
    // printf '%s' '4821a1b2c3d4e5f60718293a4b5c6d7e8f90secret pass' | sha256sum
    assert_eq!(
        otp_auth("4821", "a1b2c3d4e5f60718293a4b5c6d7e8f90", "secret pass"),
        "9DFAE9B6E80F0233AACFAC17099AC838BE8CE861417C9BF2C4CA18D5275D1932"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn pairs_with_the_one_time_pin_and_no_one_at_the_host() {
    let host = MockApollo::start(Some((OTP, PASSPHRASE))).await;
    let client = host.client();
    let paired = pair_otp(&client, client_identity(), OTP, PASSPHRASE, DEVICE)
        .await
        .unwrap();

    assert_eq!(paired.host_cert_der, host_identity().cert_der());
    assert_eq!(host.paired(), 1);
    assert!(!host.otp_live(), "the Host uses a one-time PIN once");
    assert_eq!(host.cancels(), 0);
    let first = &host.getservercerts()[0];
    assert_eq!(first["otpauth"], otp_auth(OTP, &first["salt"], PASSPHRASE));
    assert_eq!(first["devicename"], DEVICE);
    // The pinned client is accepted over HTTPS.
    assert!(paired.client.server_info().await.unwrap().paired);
}

/// The pairing screen's switch: the PIN pairing waits for a person, is given up, and the one-time PIN pairing
/// starts. The given-up pairing's cancel request reaches the Host before the one-time PIN request.
#[tokio::test(flavor = "multi_thread")]
async fn a_given_up_pin_pairing_is_cancelled_before_the_one_time_pin() {
    let host = MockApollo::start(Some((OTP, PASSPHRASE))).await;
    let client = host.client();
    let waiting = {
        let client = client.clone();
        tokio::spawn(
            async move { lumen_proto::pair(&client, client_identity(), "1111", DEVICE).await },
        )
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while host.getservercerts().is_empty() {
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for the PIN pairing's first request"
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    waiting.abort();
    let _ = waiting.await;
    pair_otp(&client, client_identity(), OTP, PASSPHRASE, DEVICE)
        .await
        .unwrap();

    let log = host.log();
    let cancel = log
        .iter()
        .position(|q| q.get("clientpairingsecret").is_some_and(|s| s.len() <= 32));
    let otp = log.iter().position(|q| q.contains_key("otpauth"));
    assert!(
        cancel.unwrap() < otp.unwrap(),
        "the cancel request goes first: {log:?}"
    );
    assert_eq!(host.paired(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_passphrase_is_a_wrong_pin_and_cancels() {
    let host = MockApollo::start(Some((OTP, PASSPHRASE))).await;
    let err = pair_otp(&host.client(), client_identity(), OTP, "not it", DEVICE)
        .await
        .unwrap_err();
    assert!(err.is_wrong_pin(), "{err:?}");
    assert_eq!(host.paired(), 0);
    assert_eq!(host.cancels(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_pin_is_a_wrong_pin() {
    let host = MockApollo::start(Some((OTP, PASSPHRASE))).await;
    let err = pair_otp(
        &host.client(),
        client_identity(),
        "1234",
        PASSPHRASE,
        DEVICE,
    )
    .await
    .unwrap_err();
    assert!(err.is_wrong_pin(), "{err:?}");
    assert_eq!(host.paired(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_expired_one_time_pin_is_a_wrong_pin() {
    let host = MockApollo::start(None).await;
    let err = pair_otp(&host.client(), client_identity(), OTP, PASSPHRASE, DEVICE)
        .await
        .unwrap_err();
    assert!(err.is_wrong_pin(), "{err:?}");
    assert_eq!(host.paired(), 0);
    assert_eq!(host.getservercerts().len(), 1);
    assert_eq!(host.cancels(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pin_that_is_not_digits_sends_nothing() {
    let host = MockApollo::start(Some((OTP, PASSPHRASE))).await;
    let err = pair_otp(
        &host.client(),
        client_identity(),
        "48a1",
        PASSPHRASE,
        DEVICE,
    )
    .await
    .unwrap_err();
    assert!(matches!(err, PairError::Crypto(_)), "{err:?}");
    assert!(host.log().is_empty());
}
