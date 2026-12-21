//! B69: a Host saved with a LAN and a Tailscale address, reached over Tailscale, can be paired again although its
//! LAN address does not answer: Pair tries the row's addresses in order, as Connect does.
//!
//! Offline: a mock Host on 127.0.0.1 does the Host side of Pairing, as Sunshine does; nothing listens on the row's
//! first address. The PIN typed on the Host is the one the mock was made with.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use lumen_app::config::{AppConfig, ConfigStore, SavedHost};
use lumen_app::hosts::{self, HostRow, PairTarget, merge_hosts};
use lumen_crypto::pairing::{
    cert_pem_to_der, cert_public_key, cert_signature, challenge_hash, derive_aes_key, sign_sha256,
    verify_sha256,
};
use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::http::{hex, unhex};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

const PIN: &str = "4821";
const ID: &str = "ID-STUDIO";

// ---- The mock Host ----

struct MockHost {
    address: String,
    session: Arc<Mutex<Session>>,
}

/// The pairing session, and how many `/pair` requests came.
#[derive(Default)]
struct Session {
    requests: usize,
    client_cert: Vec<u8>,
    key: Option<AesKey>,
    client_hash: Vec<u8>,
}

const SERVER_SECRET: [u8; 16] = [7; 16];
const SERVER_CHALLENGE: [u8; 16] = [9; 16];

impl MockHost {
    async fn start(unique_id: &'static str) -> MockHost {
        lumen_app::install_tls_provider();
        let http = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let https = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = http.local_addr().unwrap().to_string();
        let https_port = https.local_addr().unwrap().port();
        let session = Arc::new(Mutex::new(Session::default()));
        let served = session.clone();
        tokio::spawn(async move {
            loop {
                let (stream, _) = http.accept().await.unwrap();
                tokio::spawn(answer(stream, unique_id, https_port, served.clone()));
            }
        });
        let acceptor = TlsAcceptor::from(Arc::new(server_tls_config()));
        let served = session.clone();
        tokio::spawn(async move {
            loop {
                let (stream, _) = https.accept().await.unwrap();
                let (acceptor, served) = (acceptor.clone(), served.clone());
                tokio::spawn(async move {
                    if let Ok(tls) = acceptor.accept(stream).await {
                        answer(tls, unique_id, https_port, served).await;
                    }
                });
            }
        });
        MockHost { address, session }
    }

    fn pair_requests(&self) -> usize {
        self.session.lock().unwrap().requests
    }
}

/// Answers one request and closes.
async fn answer(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    unique_id: &str,
    https_port: u16,
    session: Arc<Mutex<Session>>,
) {
    let mut request = Vec::new();
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read_buf(&mut request).await {
            Ok(n) if n > 0 => {}
            _ => return,
        }
    }
    let request = String::from_utf8_lossy(&request).into_owned();
    let target = request.split(' ').nth(1).unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let body = match path {
        "/serverinfo" => format!(
            "<hostname>studio</hostname><appversion>7.1.431.-1</appversion><uniqueid>{unique_id}</uniqueid>\
             <HttpsPort>{https_port}</HttpsPort><PairStatus>0</PairStatus><currentgame>0</currentgame>\
             <state>SUNSHINE_SERVER_FREE</state>"
        ),
        "/pair" => {
            let query = query
                .split('&')
                .filter_map(|kv| kv.split_once('='))
                .collect();
            pair_step(&mut session.lock().unwrap(), &query)
        }
        _ => String::new(),
    };
    let xml = format!("<root status_code=\"200\">{body}</root>");
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{xml}",
        xml.len()
    );
    let _ = stream.write_all(reply.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// The Host side of one `/pair` request.
fn pair_step(session: &mut Session, query: &HashMap<&str, &str>) -> String {
    session.requests += 1;
    let bytes = |name: &str| query.get(name).and_then(|v| unhex(v));
    let host = host_identity();
    let key = session.key.clone();
    let (paired, extra) = if let (Some(salt), Some(cert)) = (bytes("salt"), bytes("clientcert")) {
        session.key = Some(derive_aes_key(&salt.try_into().unwrap(), PIN));
        session.client_cert = cert_pem_to_der(&cert).unwrap();
        let cert = hex(host.cert_pem().as_bytes());
        (true, format!("<plaincert>{cert}</plaincert>"))
    } else if query.get("phrase") == Some(&"pairchallenge") {
        (true, String::new())
    } else if let (Some(c), Some(key)) = (bytes("clientchallenge"), &key) {
        let challenge = key.decrypt(&c).unwrap();
        let hash = challenge_hash(&challenge[..16], &host.cert_signature(), &SERVER_SECRET);
        let mut plain = hash.to_vec();
        plain.extend(SERVER_CHALLENGE);
        let reply = hex(&key.encrypt(&plain));
        (
            true,
            format!("<challengeresponse>{reply}</challengeresponse>"),
        )
    } else if let (Some(r), Some(key)) = (bytes("serverchallengeresp"), &key) {
        session.client_hash = key.decrypt(&r).unwrap()[..32].to_vec();
        let mut secret = SERVER_SECRET.to_vec();
        secret.extend(sign_sha256(host.private_key(), &SERVER_SECRET));
        (
            true,
            format!("<pairingsecret>{}</pairingsecret>", hex(&secret)),
        )
    } else if let Some(s) = bytes("clientpairingsecret").filter(|s| s.len() > 16) {
        let (secret, signature) = s.split_at(16);
        let cert = &session.client_cert;
        let hash = challenge_hash(&SERVER_CHALLENGE, &cert_signature(cert).unwrap(), secret);
        let signed = verify_sha256(&cert_public_key(cert).unwrap(), secret, signature);
        (hash == session.client_hash[..] && signed, String::new())
    } else {
        (false, String::new())
    };
    format!("<paired>{}</paired>{extra}", u8::from(paired))
}

fn host_identity() -> &'static ClientIdentity {
    static ID: OnceLock<ClientIdentity> = OnceLock::new();
    ID.get_or_init(|| ClientIdentity::generate().unwrap())
}

fn server_tls_config() -> rustls::ServerConfig {
    let key = host_identity().key_pkcs8_der().unwrap().to_vec();
    rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(host_identity().cert_der().to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        )
        .unwrap()
}

// ---- The Client ----

/// An address of this computer that nothing listens on.
async fn dead_address() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    listener.local_addr().unwrap().to_string()
}

/// A Host saved with these addresses that no longer knows this Client: its row offers Pair.
fn forgotten(addresses: &[&str]) -> (AppConfig, Vec<HostRow>) {
    let mut config = AppConfig::default();
    config.upsert_host(SavedHost {
        name: "studio".into(),
        unique_id: ID.into(),
        addresses: addresses.iter().map(|a| a.to_string()).collect(),
        paired: true,
        mac: None,
    });
    config.host_forgot_us(ID);
    let rows = merge_hosts(&config, &[]);
    (config, rows)
}

/// What Pair on the row does: it names the row by its first address.
async fn pair_row(config: &AppConfig, rows: &[HostRow]) -> Result<SavedHost, String> {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    let target = PairTarget::new(rows, &rows[0].addresses[0]);
    let address = hosts::address_to_pair(config, &target).await?;
    hosts::pair_host(&store, config, &address, PIN).await
}

#[tokio::test(flavor = "multi_thread")]
async fn pair_reaches_the_host_on_its_second_address() {
    let host = MockHost::start(ID).await;
    let (mut config, rows) = forgotten(&[&dead_address().await, &host.address]);
    let paired = pair_row(&config, &rows).await.expect("Pair gave up");
    assert!(paired.paired);
    assert_eq!(paired.unique_id, ID);
    assert_eq!(paired.addresses, [host.address.clone()]);
    assert!(host.pair_requests() > 0);

    // It is one saved Host still, with both addresses, paired again.
    config.upsert_host(paired);
    assert_eq!(config.hosts.len(), 1);
    assert_eq!(config.hosts[0].addresses, rows[0].addresses);
    assert!(config.hosts[0].paired);
}

/// Another Host answers at the LAN address (somebody else's LAN): Pair goes on to the row's own Host.
#[tokio::test(flavor = "multi_thread")]
async fn pair_passes_over_another_host() {
    let other = MockHost::start("ID-OTHER").await;
    let host = MockHost::start(ID).await;
    let (config, rows) = forgotten(&[&other.address, &host.address]);
    let paired = pair_row(&config, &rows).await.unwrap();
    assert_eq!(paired.unique_id, ID);
    assert_eq!(other.pair_requests(), 0);
}

/// A Host installed again has a new `uniqueid`: with no other Host answering, Pair takes it, as it did before.
#[tokio::test(flavor = "multi_thread")]
async fn pair_takes_a_host_installed_again() {
    let host = MockHost::start("ID-NEW").await;
    let (config, rows) = forgotten(&[&dead_address().await, &host.address]);
    let paired = pair_row(&config, &rows).await.unwrap();
    assert_eq!(paired.unique_id, "ID-NEW");
}

#[tokio::test(flavor = "multi_thread")]
async fn no_address_answers() {
    lumen_app::install_tls_provider();
    let (first, last) = (dead_address().await, dead_address().await);
    let (config, rows) = forgotten(&[&first, &last]);
    let why = pair_row(&config, &rows).await.unwrap_err();
    assert!(why.starts_with(&last), "{why}");
}

/// The address asked for goes first, then the row's others; an address no row has is tried alone.
#[test]
fn addresses_to_try() {
    let (_, rows) = forgotten(&["192.168.1.20:47989", "100.64.0.7:47989"]);
    let target = PairTarget::new(&rows, "100.64.0.7:47989");
    assert_eq!(target.addresses, ["100.64.0.7:47989", "192.168.1.20:47989"]);
    assert_eq!(target.unique_id, ID);
    // Typed with no port, it is the row's address still.
    let typed = PairTarget::new(&rows, "100.64.0.7");
    assert_eq!(typed.addresses, ["100.64.0.7", "192.168.1.20:47989"]);
    assert_eq!(typed.unique_id, ID);
    let typed = PairTarget::new(&rows, "10.0.0.9");
    assert_eq!(typed.addresses, ["10.0.0.9"]);
    assert_eq!(typed.unique_id, "");
}
