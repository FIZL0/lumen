//! A fake Host run inside lumen for the UI lab: a whole Sunshine or Apollo Host on 127.0.0.1, enough for the real
//! app to find it, pair with it, list its apps and Stream from it.
//!
//! * HTTP and pinned HTTPS (Sunshine's `nvhttp.cpp` replies): `serverinfo`, the four pairing steps, `applist`,
//!   `launch`, `resume`, `cancel`. HTTPS takes any client certificate and checks it against the paired ones.
//! * Pairing waits, as a real Host does, until the person types the PIN: in the lab panel ([`FakeHost::type_pin`]).
//!   An Apollo Host also takes a one-time PIN made beforehand ([`FakeHost::one_time_pin`]).
//! * The Stream: plain RTSP, the ENet control stream (acknowledged; only key presses are read), an open audio port
//!   and video: the test pattern of [`super::pattern`], one IDR frame after another, without FEC parity,
//!   at the size and frame rate the Client asks for in `launch` or `resume` and then in RTSP ANNOUNCE.
//! * A slow link: every reply waits [`SLOW_REPLY`], video runs at [`SLOW_FPS`] at most and loses one frame in 4.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use lumen_crypto::pairing::{
    cert_pem_to_der, cert_public_key, cert_signature, challenge_hash, derive_aes_key, sign_sha256, verify_sha256,
};
use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::control::{ControlCipher, message_type};
use lumen_proto::http::{hex, unhex};
use lumen_proto::input::magic;
use lumen_proto::pair_otp::otp_auth;
use rand_core::{OsRng, RngCore};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{DigitallySignedStruct, DistinguishedName, SignatureScheme};
use serde::{Deserialize, Serialize};

use super::pattern::Pattern;

/// How long each reply of a Host on a slow link waits.
pub const SLOW_REPLY: Duration = Duration::from_millis(400);
/// The most frames a second a Host on a slow link sends.
pub const SLOW_FPS: u32 = 15;
/// How long Apollo's one-time PIN lasts (`OTP_EXPIRE_DURATION`).
pub const ONE_TIME_PIN_LASTS: Duration = Duration::from_secs(180);
/// Video packets are sent in groups of this many, [`PACE`] apart.
const PACE_PACKETS: usize = 8;
const PACE: Duration = Duration::from_micros(400);
/// How often the server threads look whether their Host was stopped.
const POLL: Duration = Duration::from_millis(20);

/// Which Host software a fake Host plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HostKind {
    #[default]
    Sunshine,
    Apollo,
}

impl HostKind {
    pub fn label(self) -> &'static str {
        match self {
            HostKind::Sunshine => "Sunshine",
            HostKind::Apollo => "Apollo",
        }
    }
}

/// What a fake Host is, as the lab keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FakeHostSpec {
    pub name: String,
    pub unique_id: String,
    pub kind: HostKind,
    pub slow: bool,
}

/// One pairing in progress, as Sunshine keeps it per Client `uniqueid`.
struct PairSession {
    client_cert_pem: Vec<u8>,
    aes: AesKey,
    phase: u8,
    server_secret: [u8; 16],
    server_challenge: [u8; 16],
    client_hash: Vec<u8>,
}

#[derive(Default)]
struct State {
    /// Client certificates (DER) this Host paired with.
    paired: Vec<Vec<u8>>,
    sessions: HashMap<String, PairSession>,
    /// A first pairing step waits for the PIN typed at the Host: its Client's `uniqueid`.
    waiting: Option<String>,
    /// How many waits for the PIN there have been. A Client that gives up and pairs again has the same `uniqueid`, so
    /// this tells its new wait from the old one.
    waits: u64,
    /// The PIN typed for the waiting step.
    typed: Option<String>,
    /// Apollo: the one-time PIN, its passphrase and when it was made.
    one_time: Option<(String, String, Instant)>,
    /// The app that runs (its id), if any.
    running: Option<u32>,
    /// The announced video packet size of the Stream set up last.
    packet_size: usize,
    /// The size and frame rate asked for last, in `launch`, `resume` or ANNOUNCE.
    width: u32,
    height: u32,
    fps: u32,
    /// Whether each ANNOUNCE so far asked for 4:4:4, in order.
    asked_444: Vec<bool>,
    /// Opens the control messages of the Stream launched or resumed last.
    cipher: Option<ControlCipher>,
    /// The Windows virtual keys pressed in Streams, in order.
    keys: Vec<u8>,
    /// Called when something the lab panel shows changes (a pairing starts waiting, a Stream starts).
    waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl State {
    /// Takes the size and frame rate of a `launch` or `resume` `mode` (`1280x720x60`); a bad one changes nothing.
    fn take_mode(&mut self, mode: Option<&String>) {
        let numbers: Option<Vec<u32>> = mode.and_then(|m| m.split('x').map(|v| v.parse().ok()).collect());
        if let Some([width, height, fps]) = numbers.as_deref() {
            (self.width, self.height, self.fps) = (*width, *height, *fps);
        }
    }

    /// Takes the Stream's key (`rikey`) from a `launch` or `resume`.
    fn take_key(&mut self, rikey: Option<&String>) {
        let key = rikey.and_then(|k| <[u8; 16]>::try_from(unhex(k)?).ok());
        self.cipher = key.map(|k| ControlCipher::new(&AesKey::from_bytes(k)));
    }

    /// Notes the key press in the control message `packet`, if it is one.
    fn take_control(&mut self, packet: &[u8]) {
        let Some(Ok((message_type::INPUT, input))) = self.cipher.as_ref().map(|c| c.open_from_client(packet)) else {
            return;
        };
        // size, magic, flags, then the virtual key's low byte.
        if input.len() >= 10 && input[4..8] == magic::KEY_DOWN.to_le_bytes() {
            self.keys.push(input[9]);
        }
    }

    fn wake(&self) {
        if let Some(w) = &self.waker {
            w();
        }
    }
}

struct Shared {
    spec: FakeHostSpec,
    identity: Arc<ClientIdentity>,
    state: Mutex<State>,
    stop: AtomicBool,
    https_port: u16,
    rtsp_port: u16,
    video_port: u16,
    audio_port: u16,
    control_port: u16,
    frames_sent: AtomicU64,
}

impl Shared {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// A running fake Host; dropping it stops it.
pub struct FakeHost {
    shared: Arc<Shared>,
    http_port: u16,
    threads: Vec<thread::JoinHandle<()>>,
}

/// The apps each kind of Host lists: (id, title, Apollo's UUID).
const APPS: [(u32, &str, &str); 2] = [
    (1, "Desktop", "8E1C3E4A-1111-4222-8333-944455556666"),
    (2, "Virtual Desktop", "0B9E0F5C-7777-4888-8999-AAAABBBBCCCC"),
];

/// Apollo's permissions for a fully allowed Client (input, clipboard, list and launch).
const ALL_PERMISSIONS: u32 = 0x03FF_FF00;

impl FakeHost {
    /// Starts the Host with `identity` as its certificate, on `http_port` (0 for any free port), already paired with
    /// the Clients whose certificates are in `paired`.
    pub fn start(
        spec: FakeHostSpec,
        identity: Arc<ClientIdentity>,
        http_port: u16,
        paired: Vec<Vec<u8>>,
    ) -> io::Result<FakeHost> {
        Self::start_on(spec, identity, TcpListener::bind(("127.0.0.1", http_port))?, paired)
    }

    /// Like [`FakeHost::start`], with its HTTP port already bound, so that no other program can have taken it.
    pub fn start_on(
        spec: FakeHostSpec,
        identity: Arc<ClientIdentity>,
        http: TcpListener,
        paired: Vec<Vec<u8>>,
    ) -> io::Result<FakeHost> {
        let _ = crate::install_tls_provider();
        // 5 below, as Sunshine has it, so that it is the same after an off and on: a Stream that reconnects asks the
        // port it knows. Any free port when another program has that one.
        let https = TcpListener::bind(("127.0.0.1", http.local_addr()?.port().saturating_sub(5)))
            .or_else(|_| TcpListener::bind("127.0.0.1:0"))?;
        let rtsp = TcpListener::bind("127.0.0.1:0")?;
        let video = UdpSocket::bind("127.0.0.1:0")?;
        let audio = UdpSocket::bind("127.0.0.1:0")?;
        let control = UdpSocket::bind("127.0.0.1:0")?;
        let http_port = http.local_addr()?.port();
        let shared = Arc::new(Shared {
            https_port: https.local_addr()?.port(),
            rtsp_port: rtsp.local_addr()?.port(),
            video_port: video.local_addr()?.port(),
            audio_port: audio.local_addr()?.port(),
            control_port: control.local_addr()?.port(),
            spec,
            identity,
            state: Mutex::new(State {
                paired,
                packet_size: 1024,
                width: 1280,
                height: 720,
                fps: 60,
                ..State::default()
            }),
            stop: AtomicBool::new(false),
            frames_sent: AtomicU64::new(0),
        });
        let tls = Arc::new(server_tls(&shared.identity).map_err(io::Error::other)?);
        let mut threads = Vec::new();
        let s = shared.clone();
        threads.push(thread::spawn(move || {
            accept(http, &s, |tcp, s| serve_http(tcp, s, None))
        }));
        let s = shared.clone();
        threads.push(thread::spawn(move || {
            accept(https, &s, move |tcp, s| serve_http(tcp, s, Some(tls.clone())))
        }));
        let s = shared.clone();
        threads.push(thread::spawn(move || accept(rtsp, &s, serve_rtsp)));
        let s = shared.clone();
        threads.push(thread::spawn(move || send_video(video, &s)));
        let s = shared.clone();
        threads.push(thread::spawn(move || {
            // Nothing reads audio pings; the port only has to be open.
            let _audio = audio;
            while !s.stopped() {
                thread::sleep(POLL * 5);
            }
        }));
        let s = shared.clone();
        threads.push(thread::spawn(move || serve_control(control, &s)));
        Ok(FakeHost {
            shared,
            http_port,
            threads,
        })
    }

    pub fn spec(&self) -> &FakeHostSpec {
        &self.shared.spec
    }

    pub fn http_port(&self) -> u16 {
        self.http_port
    }

    /// Where the Client reaches it: `127.0.0.1:<http port>`.
    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.http_port)
    }

    /// The Host's certificate (DER), which a Client pins once paired.
    pub fn cert_der(&self) -> Vec<u8> {
        self.shared.identity.cert_der().to_vec()
    }

    /// A pairing waits for the PIN to be typed at the Host.
    pub fn waiting_for_pin(&self) -> bool {
        self.shared.state.lock().unwrap().waiting.is_some()
    }

    /// Types `pin` at the Host, for the pairing that waits.
    pub fn type_pin(&self, pin: &str) {
        let mut st = self.shared.state.lock().unwrap();
        if st.waiting.is_some() {
            st.typed = Some(pin.to_string());
        }
    }

    /// Apollo: makes a one-time PIN for `passphrase`, which lasts [`ONE_TIME_PIN_LASTS`]. `None` on Sunshine.
    pub fn one_time_pin(&self, passphrase: &str) -> Option<String> {
        if self.shared.spec.kind != HostKind::Apollo {
            return None;
        }
        let pin = format!("{:04}", OsRng.next_u32() % 10_000);
        self.shared.state.lock().unwrap().one_time =
            Some((pin.clone(), passphrase.to_string(), Instant::now()));
        Some(pin)
    }

    /// The one-time PIN made last and its passphrase, while it lasts.
    pub fn current_one_time_pin(&self) -> Option<(String, String)> {
        let st = self.shared.state.lock().unwrap();
        st.one_time
            .as_ref()
            .filter(|(_, _, made)| made.elapsed() < ONE_TIME_PIN_LASTS)
            .map(|(p, s, _)| (p.clone(), s.clone()))
    }

    /// The certificates (DER) of the Clients paired with it.
    pub fn paired_clients(&self) -> Vec<Vec<u8>> {
        self.shared.state.lock().unwrap().paired.clone()
    }

    /// Pairs the Client with this certificate (DER) without asking.
    pub fn add_paired(&self, cert_der: Vec<u8>) {
        let mut st = self.shared.state.lock().unwrap();
        if !st.paired.contains(&cert_der) {
            st.paired.push(cert_der);
        }
    }

    /// Forgets every paired Client, as Unpair all on the Host's page does.
    pub fn unpair_all(&self) {
        self.shared.state.lock().unwrap().paired.clear();
    }

    /// The id of the app that runs, if one does.
    pub fn running_app(&self) -> Option<u32> {
        self.shared.state.lock().unwrap().running
    }

    /// Whether each Stream set up so far was asked for in 4:4:4 (else 4:2:0), in order. The test pattern is 4:2:0
    /// either way.
    pub fn asked_444(&self) -> Vec<bool> {
        self.shared.state.lock().unwrap().asked_444.clone()
    }

    /// The Windows virtual keys pressed in its Streams so far, in order (letters are their capitals' ASCII codes).
    pub fn keys_pressed(&self) -> Vec<u8> {
        self.shared.state.lock().unwrap().keys.clone()
    }

    /// The Stream size asked for last.
    pub fn size_asked(&self) -> (u32, u32) {
        let st = self.shared.state.lock().unwrap();
        (st.width, st.height)
    }

    /// Video frames sent so far.
    pub fn frames_sent(&self) -> u64 {
        self.shared.frames_sent.load(Ordering::Relaxed)
    }

    /// `wake` is called whenever what the lab panel shows of this Host changes.
    pub fn set_waker(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.shared.state.lock().unwrap().waker = Some(wake);
    }
}

impl Drop for FakeHost {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // The listeners close with their threads, so the HTTP port is free again for the Host's next start.
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// Takes connections on `listener` until the Host stops, each in a thread of its own.
fn accept(listener: TcpListener, shared: &Arc<Shared>, serve: impl Fn(TcpStream, &Shared) + Send + Clone + 'static) {
    if listener.set_nonblocking(true).is_err() {
        return;
    }
    while !shared.stopped() {
        match listener.accept() {
            Ok((tcp, _)) => {
                let _ = tcp.set_nonblocking(false);
                let _ = tcp.set_read_timeout(Some(Duration::from_secs(30)));
                let (shared, serve) = (shared.clone(), serve.clone());
                thread::spawn(move || serve(tcp, &shared));
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(POLL),
            Err(_) => thread::sleep(POLL),
        }
    }
}

/// Mutual TLS as Sunshine does it: any client certificate is let through the handshake, HTTP checks it.
fn server_tls(identity: &ClientIdentity) -> Result<rustls::ServerConfig, String> {
    let provider = rustls::crypto::CryptoProvider::get_default()
        .ok_or("no TLS provider")?
        .clone();
    let verifier = AnyClientCert {
        algorithms: provider.signature_verification_algorithms,
    };
    let key = identity.key_pkcs8_der().map_err(|e| e.to_string())?.to_vec();
    rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_client_cert_verifier(Arc::new(verifier))
        .with_single_cert(
            vec![CertificateDer::from(identity.cert_der().to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        )
        .map_err(|e| e.to_string())
}

#[derive(Debug)]
struct AnyClientCert {
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl ClientCertVerifier for AnyClientCert {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn client_auth_mandatory(&self) -> bool {
        false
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

/// Reads up to the blank line after the headers.
fn read_head(stream: &mut impl Read) -> Option<String> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
        if head.len() > 64 * 1024 {
            return None;
        }
    }
    String::from_utf8(head).ok()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s.get(i + 1..i + 3).and_then(unhex)
        {
            out.push(v[0]);
            i += 3;
            continue;
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn xml(status: u32, message: &str, body: &str) -> String {
    let msg = if message.is_empty() {
        String::new()
    } else {
        format!(" status_message=\"{message}\"")
    };
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<root status_code=\"{status}\"{msg}>{body}</root>")
}

/// One HTTP request (over TLS when `tls` is given), answered as Sunshine does, then the connection closes.
fn serve_http(tcp: TcpStream, shared: &Shared, tls: Option<Arc<rustls::ServerConfig>>) {
    match tls {
        None => {
            let mut tcp = tcp;
            if let Some(reply) = read_head(&mut tcp).and_then(|head| answer(shared, &head, false, None)) {
                write_reply(&mut tcp, shared, &reply);
            }
        }
        Some(tls) => {
            let Ok(session) = rustls::ServerConnection::new(tls) else {
                return;
            };
            let mut stream = rustls::StreamOwned::new(session, tcp);
            let Some(head) = read_head(&mut stream) else {
                return;
            };
            let peer = stream
                .conn
                .peer_certificates()
                .and_then(|c| c.first())
                .map(|c| c.as_ref().to_vec());
            if let Some(reply) = answer(shared, &head, true, peer) {
                write_reply(&mut stream, shared, &reply);
                stream.conn.send_close_notify();
                let _ = stream.flush();
            }
        }
    }
}

fn write_reply(stream: &mut impl Write, shared: &Shared, body: &str) {
    if shared.spec.slow {
        thread::sleep(SLOW_REPLY);
    }
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all((head + body).as_bytes());
    let _ = stream.flush();
}

/// The reply to one request; `None` when the Host stopped while the reply waited.
fn answer(shared: &Shared, head: &str, https: bool, peer: Option<Vec<u8>>) -> Option<String> {
    let target = head.split(' ').nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let query: HashMap<String, String> = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), percent_decode(v)))
        .collect();
    let mut st = shared.state.lock().unwrap();
    let paired_peer = peer.as_ref().is_some_and(|p| st.paired.contains(p));
    if https && path != "/serverinfo" && path != "/pair" && !paired_peer {
        return Some(xml(401, "The client is not authorized. Certificate verification failed.", ""));
    }
    Some(match path {
        "/serverinfo" => server_info(shared, &st, https && paired_peer),
        "/pair" => return pair_step(shared, st, &query, https),
        "/applist" => app_list(shared.spec.kind),
        "/launch" => {
            if st.running.is_some() {
                xml(400, "An app is already running on this host", "<gamesession>0</gamesession>")
            } else {
                let id = query
                    .get("appid")
                    .and_then(|a| a.parse().ok())
                    .or_else(|| {
                        let uuid = query.get("appuuid")?;
                        APPS.iter().find(|a| a.2.eq_ignore_ascii_case(uuid)).map(|a| a.0)
                    })
                    .unwrap_or(1);
                st.running = Some(id);
                st.take_mode(query.get("mode"));
                st.take_key(query.get("rikey"));
                st.wake();
                started(shared, "gamesession")
            }
        }
        "/resume" => match st.running {
            Some(_) => {
                st.take_mode(query.get("mode"));
                st.take_key(query.get("rikey"));
                started(shared, "resume")
            }
            None => xml(503, "No running app to resume", "<resume>0</resume>"),
        },
        "/cancel" => {
            st.running = None;
            st.wake();
            xml(200, "", "<cancel>1</cancel>")
        }
        _ => xml(404, "Not Found", ""),
    })
}

fn started(shared: &Shared, tag: &str) -> String {
    let body = format!("<sessionUrl0>rtsp://127.0.0.1:{}</sessionUrl0><{tag}>1</{tag}>", shared.rtsp_port);
    xml(200, "", &body)
}

/// A MAC address made from the Host's `uniqueid`, so each fake Host has its own.
fn mac(unique_id: &str) -> String {
    let sum = unique_id.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(u32::from(b)));
    let [a, b, c, d] = sum.to_be_bytes();
    format!("02:00:{a:02X}:{b:02X}:{c:02X}:{d:02X}")
}

fn server_info(shared: &Shared, st: &State, paired: bool) -> String {
    let spec = &shared.spec;
    let busy = st.running.is_some();
    let running = st.running.unwrap_or(0);
    // Over plain HTTP a Host hides its MAC address.
    let mac = if paired { mac(&spec.unique_id) } else { "00:00:00:00:00:00".to_string() };
    let mut body = format!(
        "<hostname>{}</hostname><appversion>7.1.431.-1</appversion><GfeVersion>3.23.0.74</GfeVersion>\
         <uniqueid>{}</uniqueid><HttpsPort>{}</HttpsPort><ExternalPort>0</ExternalPort>\
         <MaxLumaPixelsHEVC>0</MaxLumaPixelsHEVC><mac>{mac}</mac><LocalIP>127.0.0.1</LocalIP>\
         <ServerCodecModeSupport>1</ServerCodecModeSupport><PairStatus>{}</PairStatus><currentgame>{running}</currentgame>",
        xml_text(&spec.name),
        spec.unique_id,
        shared.https_port,
        u8::from(paired),
    );
    if spec.kind == HostKind::Apollo {
        body.push_str("<ServerCommand>Lock screen</ServerCommand><ServerCommand>Sleep</ServerCommand>");
        body.push_str(&format!(
            "<Permission>{ALL_PERMISSIONS}</Permission><VirtualDisplayCapable>true</VirtualDisplayCapable>\
             <VirtualDisplayDriverReady>true</VirtualDisplayDriverReady>"
        ));
        let uuid = APPS.iter().find(|a| a.0 == running).map_or("", |a| a.2);
        body.push_str(&format!("<currentgameuuid>{uuid}</currentgameuuid>"));
    }
    body.push_str(if busy {
        "<state>SUNSHINE_SERVER_BUSY</state>"
    } else {
        "<state>SUNSHINE_SERVER_FREE</state>"
    });
    xml(200, "", &body)
}

fn xml_text(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn app_list(kind: HostKind) -> String {
    let apps: String = APPS
        .iter()
        .enumerate()
        .map(|(i, (id, title, uuid))| match kind {
            HostKind::Sunshine => {
                format!("<App><IsHdrSupported>0</IsHdrSupported><AppTitle>{title}</AppTitle><ID>{id}</ID></App>")
            }
            HostKind::Apollo => format!(
                "<App><IsHdrSupported>0</IsHdrSupported><AppTitle>{title}</AppTitle><UUID>{uuid}</UUID>\
                 <IDX>{i}</IDX><ID>{id}</ID></App>"
            ),
        })
        .collect();
    xml(200, "", &apps)
}

fn nonce() -> [u8; 16] {
    let mut n = [0u8; 16];
    OsRng.fill_bytes(&mut n);
    n
}

/// The Host side of one `/pair` request. `None` when the Host stopped while the first step waited for the PIN.
fn pair_step<'a>(
    shared: &'a Shared,
    mut st: std::sync::MutexGuard<'a, State>,
    q: &HashMap<String, String>,
    https: bool,
) -> Option<String> {
    let Some(uid) = q.get("uniqueid").cloned() else {
        return Some(xml(400, "Missing uniqueid parameter", ""));
    };
    let fail = |st: &mut State, msg: &str| {
        st.sessions.remove(&uid);
        if st.waiting.as_deref() == Some(uid.as_str()) {
            st.waiting = None;
            st.wake();
        }
        Some(xml(400, msg, "<paired>0</paired>"))
    };
    match q.get("phrase").map(String::as_str) {
        Some("getservercert") => {
            let (Some(salt), Some(cert)) = (q.get("salt"), q.get("clientcert")) else {
                return fail(&mut st, "Missing salt or clientcert");
            };
            let Some(salt_bytes) = unhex(salt).and_then(|s| <[u8; 16]>::try_from(s).ok()) else {
                return fail(&mut st, "Bad salt");
            };
            let Some(client_cert_pem) = unhex(cert) else {
                return fail(&mut st, "Bad clientcert");
            };
            st.sessions.remove(&uid);
            let one_time = st
                .one_time
                .clone()
                .filter(|(_, _, made)| made.elapsed() < ONE_TIME_PIN_LASTS);
            let pin = match (shared.spec.kind, q.get("otpauth")) {
                (HostKind::Apollo, Some(auth)) => match one_time {
                    Some((pin, pass, _)) if otp_auth(&pin, salt, &pass) == *auth => {
                        st.one_time = None;
                        pin
                    }
                    // A wrong or expired one-time PIN: a random PIN, so the pairing fails later as a wrong PIN.
                    _ => format!("{:04}", OsRng.next_u32() % 10_000),
                },
                _ => {
                    // Wait for the person at the Host, as long as they take, or until the Client gives up.
                    st.waiting = Some(uid.clone());
                    st.waits += 1;
                    let this_wait = st.waits;
                    st.typed = None;
                    st.wake();
                    loop {
                        if shared.stopped() {
                            st.waiting = None;
                            return None;
                        }
                        if st.waits != this_wait || st.waiting.is_none() {
                            // Cancelled by the Client, which may already wait again in a new pairing.
                            return Some(xml(400, "Pairing cancelled", "<paired>0</paired>"));
                        }
                        if let Some(pin) = st.typed.take() {
                            st.waiting = None;
                            st.wake();
                            break pin;
                        }
                        drop(st);
                        thread::sleep(POLL);
                        st = shared.state.lock().unwrap();
                    }
                }
            };
            st.sessions.insert(
                uid,
                PairSession {
                    client_cert_pem,
                    aes: derive_aes_key(&salt_bytes, &pin),
                    phase: 1,
                    server_secret: nonce(),
                    server_challenge: nonce(),
                    client_hash: Vec::new(),
                },
            );
            let body = format!(
                "<paired>1</paired><plaincert>{}</plaincert>",
                hex(shared.identity.cert_pem().as_bytes())
            );
            return Some(xml(200, "", &body));
        }
        Some("pairchallenge") if https => return Some(xml(200, "", "<paired>1</paired>")),
        _ => {}
    }
    // The Client's cancel (a short pairing secret, or a step out of order) ends a waiting first step too.
    let short_secret = q.get("clientpairingsecret").is_some_and(|s| s.len() <= 32);
    if short_secret || !st.sessions.contains_key(&uid) {
        if st.waiting.as_deref() == Some(uid.as_str()) {
            st.waiting = None;
            st.wake();
        }
        st.sessions.remove(&uid);
        return Some(xml(400, "Invalid uniqueid", "<paired>0</paired>"));
    }
    let host_sig = shared.identity.cert_signature();
    let sess = st.sessions.get_mut(&uid).unwrap();
    if let Some(c) = q.get("clientchallenge") {
        if sess.phase != 1 {
            return fail(&mut st, "Out of order call to clientchallenge");
        }
        let Some(challenge) = unhex(c).and_then(|c| sess.aes.decrypt(&c).ok()).filter(|c| c.len() >= 16) else {
            return fail(&mut st, "Bad client challenge");
        };
        let mut plain = challenge_hash(&challenge[..16], &host_sig, &sess.server_secret).to_vec();
        plain.extend(sess.server_challenge);
        sess.phase = 2;
        let body = format!(
            "<paired>1</paired><challengeresponse>{}</challengeresponse>",
            hex(&sess.aes.encrypt(&plain))
        );
        Some(xml(200, "", &body))
    } else if let Some(r) = q.get("serverchallengeresp") {
        if sess.phase != 2 {
            return fail(&mut st, "Out of order call to serverchallengeresp");
        }
        let Some(hash) = unhex(r).and_then(|r| sess.aes.decrypt(&r).ok()).filter(|h| h.len() >= 32) else {
            return fail(&mut st, "Bad challenge response");
        };
        sess.client_hash = hash[..32].to_vec();
        let mut secret = sess.server_secret.to_vec();
        secret.extend(sign_sha256(shared.identity.private_key(), &sess.server_secret));
        sess.phase = 3;
        Some(xml(200, "", &format!("<paired>1</paired><pairingsecret>{}</pairingsecret>", hex(&secret))))
    } else if let Some(s) = q.get("clientpairingsecret") {
        if sess.phase != 3 {
            return fail(&mut st, "Out of order call to clientpairingsecret");
        }
        let data = unhex(s).unwrap_or_default();
        let (secret, sig) = data.split_at(16.min(data.len()));
        let checked = cert_pem_to_der(&sess.client_cert_pem).ok().and_then(|der| {
            let hash_ok = challenge_hash(&sess.server_challenge, &cert_signature(&der).ok()?, secret)
                == sess.client_hash[..];
            let sig_ok = verify_sha256(&cert_public_key(&der).ok()?, secret, sig);
            (hash_ok && sig_ok).then_some(der)
        });
        st.sessions.remove(&uid);
        match checked {
            Some(der) => {
                if !st.paired.contains(&der) {
                    st.paired.push(der);
                }
                st.wake();
                Some(xml(200, "", "<paired>1</paired>"))
            }
            None => Some(xml(200, "", "<paired>0</paired>")),
        }
    } else {
        fail(&mut st, "Invalid pairing request")
    }
}

/// The SDP of DESCRIBE: the control stream encrypted (lumen needs it), video and audio in clear.
const DESCRIBE: &str = "v=0\r\na=x-ss-general.featureFlags:1\r\na=x-ss-general.encryptionSupported:1\r\n\
    a=x-ss-general.encryptionRequested:0\r\n";

/// Plain RTSP, one request per connection, as Sunshine does.
fn serve_rtsp(mut tcp: TcpStream, shared: &Shared) {
    let Some(head) = read_head(&mut tcp) else {
        return;
    };
    let header = |name: &str| {
        head.lines().find_map(|l| {
            let (n, v) = l.split_once(':')?;
            n.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
        })
    };
    let length = header("Content-length").and_then(|v| v.parse().ok()).unwrap_or(0usize);
    let mut body = vec![0; length.min(1 << 20)];
    if tcp.read_exact(&mut body).is_err() {
        return;
    }
    let method = head.split(' ').next().unwrap_or("");
    let target = head.split(' ').nth(1).unwrap_or("");
    let (extra, reply_body) = match method {
        "DESCRIBE" => (String::new(), DESCRIBE),
        "SETUP" => {
            let port = if target.contains("streamid=control") {
                shared.control_port
            } else if target.contains("streamid=video") {
                shared.video_port
            } else {
                shared.audio_port
            };
            (format!("Session: CAFE;timeout = 90\r\nTransport: server_port={port}\r\n"), "")
        }
        "ANNOUNCE" => {
            let sdp = String::from_utf8_lossy(&body);
            let attr = |name: &str| -> Option<u32> {
                sdp.lines()
                    .find_map(|l| l.trim().strip_prefix("a=")?.strip_prefix(name)?.strip_prefix(':')?.trim().parse().ok())
            };
            let mut st = shared.state.lock().unwrap();
            st.packet_size = attr("x-nv-video[0].packetSize").unwrap_or(1024).clamp(64, 4096) as usize;
            st.width = attr("x-nv-video[0].clientViewportWd").unwrap_or(st.width);
            st.height = attr("x-nv-video[0].clientViewportHt").unwrap_or(st.height);
            st.fps = attr("x-nv-video[0].maxFPS").unwrap_or(st.fps);
            st.asked_444.push(attr("x-ss-video[0].chromaSamplingType") == Some(1));
            (String::new(), "")
        }
        _ => (String::new(), ""),
    };
    let cseq = header("CSeq").unwrap_or_else(|| "0".into());
    let reply = format!("RTSP/1.0 200 OK\r\nCSeq: {cseq}\r\n{extra}\r\n{reply_body}");
    let _ = tcp.write_all(reply.as_bytes());
}

/// The control stream: takes the Client, acknowledges what it sends and notes its key presses, until the Host stops.
fn serve_control(socket: UdpSocket, shared: &Shared) {
    let settings = rusty_enet::HostSettings {
        peer_limit: 4,
        channel_limit: 0x30,
        ..Default::default()
    };
    let Ok(mut host) = rusty_enet::Host::new(socket, settings) else {
        return;
    };
    while !shared.stopped() {
        match host.service() {
            Ok(None) => thread::sleep(Duration::from_millis(1)),
            Ok(Some(rusty_enet::Event::Receive { packet, .. })) => {
                shared.state.lock().unwrap().take_control(packet.data());
            }
            _ => {}
        }
    }
}

/// The video stream: once the Client's pings arrive and an app runs, the test pattern at the size and frame
/// rate asked for, to where the pings come from; it stops when they do.
fn send_video(socket: UdpSocket, shared: &Shared) {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(5)));
    let mut peer: Option<SocketAddr> = None;
    let mut last_ping = Instant::now();
    let mut next_frame = Instant::now();
    let mut frame_index: u32 = 0;
    let mut sequence: u16 = 0;
    let mut buf = [0u8; 2048];
    while !shared.stopped() {
        if let Ok((_, from)) = socket.recv_from(&mut buf) {
            peer = Some(from);
            last_ping = Instant::now();
        }
        let (running, packet_size, (width, height, fps)) = {
            let st = shared.state.lock().unwrap();
            (st.running.is_some(), st.packet_size, (st.width, st.height, st.fps))
        };
        let fps = fps.clamp(1, if shared.spec.slow { SLOW_FPS } else { 240 });
        let Some(to) = peer.filter(|_| running && last_ping.elapsed() < Duration::from_secs(3)) else {
            frame_index = 0;
            continue;
        };
        if Instant::now() < next_frame {
            continue;
        }
        next_frame = Instant::now().max(next_frame) + Duration::from_secs(1) / fps;
        frame_index += 1;
        let data = Pattern::new(width, height, fps).frame(frame_index);
        // A slow link loses a packet of every 4th frame (no FEC here, so the frame is lost).
        let lose = shared.spec.slow && frame_index % 4 == 0;
        for (i, packet) in packetize(&data, frame_index, &mut sequence, packet_size).iter().enumerate() {
            if !(lose && i == 1) {
                let _ = socket.send_to(packet, to);
            }
            // Paced, as a Host paces them: a whole frame at once overflows the Client's receive buffer.
            if i % PACE_PACKETS == PACE_PACKETS - 1 {
                thread::sleep(PACE);
            }
        }
        shared.frames_sent.fetch_add(1, Ordering::Relaxed);
        // The lab panel's frame count: at the first frame, then once a second or so.
        if frame_index % 60 == 1 {
            shared.state.lock().unwrap().wake();
        }
    }
}

/// One IDR frame cut into video packets of `packet_size` (video header and payload), without FEC parity: the RTP
/// header with its 4 extra bytes, the video header, then the payload; the first payload starts with the frame
/// header. Up to 4 FEC blocks of at most 255 packets each.
pub fn packetize(frame: &[u8], frame_index: u32, sequence: &mut u16, packet_size: usize) -> Vec<Vec<u8>> {
    const PREFIX: usize = 32;
    let payload_len = packet_size - 16;
    let mut stream = Vec::with_capacity(frame.len() + 8);
    let mut last = (frame.len() + 8) % payload_len;
    if last == 0 {
        last = payload_len;
    }
    // Frame header: type 1, the Host's latency (1 ms, in 0.1 ms), an IDR frame, the last packet's payload length.
    stream.extend_from_slice(&[0x01, 10, 0, 2]);
    stream.extend_from_slice(&(last as u16).to_le_bytes());
    stream.extend_from_slice(&[0, 0]);
    stream.extend_from_slice(frame);
    let chunks: Vec<&[u8]> = stream.chunks(payload_len).collect();
    let blocks = chunks.len().div_ceil(255).clamp(1, 4);
    let per_block = chunks.len().div_ceil(blocks);
    let timestamp = frame_index.wrapping_mul(1500);
    let mut packets = Vec::with_capacity(chunks.len());
    for (b, block) in chunks.chunks(per_block).enumerate() {
        let multi_fec_blocks = ((b << 4) | ((blocks - 1) << 6)) as u8;
        let data_shards = block.len();
        for (x, chunk) in block.iter().enumerate() {
            let mut p = vec![0u8; PREFIX + payload_len];
            p[0] = 0x90;
            p[2..4].copy_from_slice(&sequence.to_be_bytes());
            p[4..8].copy_from_slice(&timestamp.to_be_bytes());
            p[16..20].copy_from_slice(&(u32::from(*sequence) << 8).to_le_bytes());
            p[20..24].copy_from_slice(&frame_index.to_le_bytes());
            let mut flags = 0x1;
            if x == 0 {
                flags |= 0x4;
            }
            if x + 1 == data_shards {
                flags |= 0x2;
            }
            p[24] = flags;
            p[26] = 0x10;
            p[27] = multi_fec_blocks;
            let fec_info = ((x << 12) | (data_shards << 22)) as u32;
            p[28..32].copy_from_slice(&fec_info.to_le_bytes());
            p[PREFIX..PREFIX + chunk.len()].copy_from_slice(chunk);
            *sequence = sequence.wrapping_add(1);
            packets.push(p);
        }
    }
    packets
}
