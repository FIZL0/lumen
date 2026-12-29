//! A mock Host for one whole Stream setup on 127.0.0.1: serverinfo, `/launch` and `/resume` over pinned HTTPS,
//! RTSP (plain, or encrypted with a pending session), and the ENet control stream. It sends no video, which a Stream does not need to start.

mod media;
mod pending;

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use lumen_app::hosts::Connected;
use lumen_crypto::ClientIdentity;
use lumen_proto::http::{HostClient, ServerInfo, UniqueId};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rusty_enet::{Host, HostSettings};

pub use media::MediaPort;
use pending::{PendingSession, read_sealed};

const SERVER_INFO: &str =
    include_str!("../../../lumen-proto/tests/fixtures/sunshine-serverinfo-https.xml");
const DESCRIBE: &str = "v=0\r\na=x-ss-general.featureFlags:1\r\na=x-ss-general.encryptionSupported:7\r\n\
    a=x-ss-general.encryptionRequested:0\r\n";

/// How the mock answers one serverinfo request.
#[derive(Clone, Copy, Debug)]
pub enum Info {
    /// Not at all, as a frozen Host: the connection stays open.
    Silent,
    /// It closes the connection unanswered.
    HangUp,
    /// No app runs.
    Free,
    /// An app runs.
    Running,
    /// This Client is not paired any more.
    Unpaired,
}

struct State {
    /// The answers to the next serverinfo requests; the last one stays.
    info: VecDeque<Info>,
    app_running: bool,
    /// How many more `/cancel` requests it refuses.
    cancels_refused: usize,
    /// Set: the code and message it refuses every `/launch` and `/resume` with.
    start_refused: Option<(u32, &'static str)>,
    /// The path of each request, in order.
    paths: Vec<String>,
    /// Set: RTSP is encrypted, and only for the pending session.
    pending: Option<PendingSession>,
    /// The body of each ANNOUNCE, in order.
    announced: Vec<String>,
    /// How many more ANNOUNCEs it refuses.
    announces_refused: usize,
    /// The sequence number and contents of each encrypted RTSP message, in order.
    sealed: Vec<(u32, Vec<u8>)>,
}

pub struct MockHost {
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
    frozen: Arc<AtomicBool>,
    pub connected: Connected,
    // Not every test closes these ports.
    #[allow(dead_code)]
    pub video: MediaPort,
    #[allow(dead_code)]
    pub audio: MediaPort,
}

impl MockHost {
    /// A Host that answered serverinfo with "no app runs" when the Client connected, and answers `info` from now
    /// on. `app_running`: whether an app really runs, which decides what `/launch` and `/resume` answer.
    pub fn start(info: &[Info], app_running: bool) -> MockHost {
        assert!(lumen_app::install_tls_provider());
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::new(Mutex::new(State {
            info: info.iter().copied().collect(),
            app_running,
            cancels_refused: 0,
            start_refused: None,
            paths: Vec::new(),
            pending: None,
            announced: Vec::new(),
            announces_refused: 0,
            sealed: Vec::new(),
        }));
        let frozen = Arc::new(AtomicBool::new(false));
        let control_port = serve_control(stop.clone(), frozen.clone());
        let (video, audio) = (MediaPort::open(), MediaPort::open());
        let rtsp_port = serve_rtsp(state.clone(), control_port, video.port(), audio.port());

        let (client_identity, host_identity) = identities();
        let tls = Arc::new(server_tls(host_identity));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let https_port = listener.local_addr().unwrap().port();
        let (served, held) = (state.clone(), frozen.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (tls, state, frozen) = (tls.clone(), served.clone(), held.clone());
                thread::spawn(move || {
                    while frozen.load(Ordering::Relaxed) {
                        thread::sleep(Duration::from_millis(1));
                    }
                    serve_https(stream.unwrap(), tls, &state, rtsp_port)
                });
            }
        });

        let client = HostClient::new("127.0.0.1", 1, UniqueId::random())
            .unwrap()
            .pinned(client_identity, host_identity.cert_der(), Some(https_port))
            .unwrap();
        MockHost {
            state,
            stop,
            frozen,
            connected: Connected {
                client,
                info: ServerInfo::parse(SERVER_INFO).unwrap(),
                ip: IpAddr::V4(Ipv4Addr::LOCALHOST),
                refused_444: Default::default(),
                unseen_app: Default::default(),
                froze_before: Default::default(),
            },
            video,
            audio,
        }
    }

    /// Freezes the Host, or lets it go on: frozen, it takes HTTPS connections but answers nothing, there or on the
    /// control stream.
    #[allow(dead_code)]
    pub fn freeze(&self, frozen: bool) {
        self.frozen.store(frozen, Ordering::Relaxed);
    }

    /// Refuses the next `times` `/cancel` requests.
    #[allow(dead_code)]
    pub fn refuse_cancels(&self, times: usize) {
        self.state.lock().unwrap().cancels_refused = times;
    }

    /// Refuses every `/launch` and `/resume` from now on, as Apollo does for a Client that may not start a Stream.
    #[allow(dead_code)]
    pub fn refuse_start(&self, code: u32, message: &'static str) {
        self.state.lock().unwrap().start_refused = Some((code, message));
    }

    /// Encrypts RTSP, and keeps a session whose Stream never came for `hold`, ignoring later ones meanwhile.
    #[allow(dead_code)]
    pub fn hold_pending_session(&self, hold: Duration) {
        self.state.lock().unwrap().pending = Some(PendingSession::new(hold));
    }

    /// Lets go of the held session just after ignoring the next `/launch` or `/resume`.
    #[allow(dead_code)]
    pub fn let_go_at_next_request(&self) {
        self.state.lock().unwrap().pending.as_mut().unwrap().lets_go_at_next = true;
    }

    /// The Streams the Client set up so far: the body of each ANNOUNCE.
    #[allow(dead_code)]
    pub fn announced(&self) -> Vec<String> {
        self.state.lock().unwrap().announced.clone()
    }

    /// Refuses the next `times` ANNOUNCEs, as a Host whose encoder cannot do what they ask.
    #[allow(dead_code)]
    pub fn refuse_announces(&self, times: usize) {
        self.state.lock().unwrap().announces_refused = times;
    }

    /// The encrypted RTSP messages so far: the sequence number and contents of each.
    #[allow(dead_code)]
    pub fn sealed(&self) -> Vec<(u32, Vec<u8>)> {
        self.state.lock().unwrap().sealed.clone()
    }

    /// The requests so far, such as `/serverinfo`, in order.
    pub fn paths(&self) -> Vec<String> {
        self.state.lock().unwrap().paths.clone()
    }
}

impl Drop for MockHost {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// (Client, Host) identities, made once per test run: RSA keys are slow to make.
fn identities() -> &'static (ClientIdentity, ClientIdentity) {
    static IDS: OnceLock<(ClientIdentity, ClientIdentity)> = OnceLock::new();
    IDS.get_or_init(|| {
        thread::scope(|s| {
            let host = s.spawn(|| ClientIdentity::generate().unwrap());
            (ClientIdentity::generate().unwrap(), host.join().unwrap())
        })
    })
}

fn server_tls(identity: &ClientIdentity) -> rustls::ServerConfig {
    let key = identity.key_pkcs8_der().unwrap().to_vec();
    rustls::ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(identity.cert_der().to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        )
        .unwrap()
}

/// Reads up to the blank line after the headers.
fn read_head(stream: &mut impl Read) -> Option<String> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
    }
    String::from_utf8(head).ok()
}

/// One HTTPS request, answered as Sunshine's nvhttp.cpp does.
fn serve_https(tcp: TcpStream, tls: Arc<rustls::ServerConfig>, state: &Mutex<State>, rtsp: u16) {
    let session = rustls::ServerConnection::new(tls).unwrap();
    let mut stream = rustls::StreamOwned::new(session, tcp);
    let Some(head) = read_head(&mut stream) else {
        return;
    };
    let target = head.split(' ').nth(1).unwrap();
    let path = target.split('?').next().unwrap().to_string();
    let (info, app_running, cancel_refused, start_refused, scheme) = {
        let mut state = state.lock().unwrap();
        state.paths.push(path.clone());
        let info = match path.as_str() {
            "/serverinfo" if state.info.len() > 1 => state.info.pop_front(),
            _ => state.info.front().copied(),
        };
        let app_running = state.app_running;
        let cancel_refused = path == "/cancel" && state.cancels_refused > 0;
        let start_refused = state.start_refused.filter(|_| path == "/launch" || path == "/resume");
        match path.as_str() {
            "/launch" if start_refused.is_none() => state.app_running = true,
            "/cancel" if cancel_refused => state.cancels_refused -= 1,
            "/cancel" => state.app_running = false,
            _ => {}
        }
        let fits = path == "/launch" && !app_running || path == "/resume" && app_running;
        let taken = fits && start_refused.is_none();
        if let (true, Some(pending)) = (taken, &mut state.pending) {
            pending.raise(target);
        }
        let scheme = if state.pending.is_some() { "rtspenc" } else { "rtsp" };
        (info.unwrap(), app_running, cancel_refused, start_refused, scheme)
    };
    let refused = |code: u32, why: &str| {
        format!(r#"<root status_code="{code}" status_message="{why}"><resume>0</resume></root>"#)
    };
    let started = |tag: &str| {
        format!(
            r#"<root status_code="200"><sessionUrl0>{scheme}://127.0.0.1:{rtsp}</sessionUrl0><{tag}>1</{tag}></root>"#
        )
    };
    let xml = match (path.as_str(), info) {
        _ if start_refused.is_some() => start_refused.map(|(code, why)| refused(code, why)).unwrap(),
        ("/serverinfo", Info::Silent) => {
            // Until the Client gives up and closes the connection.
            let _ = stream.read(&mut [0]);
            return;
        }
        ("/serverinfo", Info::HangUp) => return,
        ("/serverinfo", Info::Free) => SERVER_INFO.to_string(),
        ("/serverinfo", Info::Running) => SERVER_INFO
            .replace("<currentgame>0<", "<currentgame>881448767<")
            .replace("SUNSHINE_SERVER_FREE", "SUNSHINE_SERVER_BUSY"),
        ("/serverinfo", Info::Unpaired) => refused(401, "The client is not authorized"),
        ("/launch", _) if app_running => refused(400, "An app is already running on this host"),
        ("/launch", _) => started("gamesession"),
        ("/resume", _) if app_running => started("resume"),
        ("/resume", _) => refused(503, "No running app to resume"),
        ("/cancel", _) if cancel_refused => refused(503, "A Stream is still ending"),
        ("/cancel", _) => r#"<root status_code="200"><cancel>1</cancel></root>"#.to_string(),
        _ => refused(404, "not in this mock"),
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        xml.len()
    );
    let _ = stream.write_all((head + &xml).as_bytes());
    stream.conn.send_close_notify();
    let _ = stream.flush();
}

/// RTSP, one request per connection, as Sunshine does. Returns its port.
fn serve_rtsp(state: Arc<Mutex<State>>, control_port: u16, video_port: u16, audio_port: u16) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let key = match &mut state.lock().unwrap().pending {
                None => None,
                Some(pending) => match pending.key() {
                    // No session is pending: Sunshine closes the connection unread.
                    None => continue,
                    key => key,
                },
            };
            let sealed = match &key {
                None => None,
                Some(key) => match read_sealed(&mut stream, key) {
                    Some((seq, message)) => {
                        state.lock().unwrap().sealed.push((seq, message.clone()));
                        Some(message)
                    }
                    None => {
                        if let Some(pending) = &mut state.lock().unwrap().pending {
                            pending.send(&mut stream, b"RTSP/1.0 400 BAD REQUEST\r\nCSeq: 0\r\n\r\n");
                        }
                        continue;
                    }
                },
            };
            let mut sealed = sealed.as_deref();
            let head = match &mut sealed {
                Some(message) => read_head(message),
                None => read_head(&mut stream),
            };
            let Some(head) = head else {
                continue;
            };
            let header = |name: &str| {
                head.lines().find_map(|l| {
                    let (n, v) = l.split_once(':')?;
                    n.eq_ignore_ascii_case(name).then(|| v.trim())
                })
            };
            let length = header("Content-length").map_or(0, |v| v.parse().unwrap());
            let mut body = vec![0; length];
            match &mut sealed {
                Some(message) => message.read_exact(&mut body).unwrap(),
                None => stream.read_exact(&mut body).unwrap(),
            }
            let method = head.split(' ').next().unwrap();
            let mut status = "200 OK";
            if method == "ANNOUNCE" {
                let mut state = state.lock().unwrap();
                state.announced.push(String::from_utf8(body).unwrap());
                if state.announces_refused > 0 {
                    state.announces_refused -= 1;
                    status = "400 BAD REQUEST";
                }
            }
            let port = if head.contains("streamid=control") {
                control_port
            } else if head.contains("streamid=audio") {
                audio_port
            } else {
                video_port
            };
            let (extra, body) = match method {
                "DESCRIBE" => (String::new(), DESCRIBE),
                "SETUP" => (
                    format!("Session: CAFE;timeout = 90\r\nTransport: server_port={port}\r\n"),
                    "",
                ),
                _ => (String::new(), ""),
            };
            let cseq = header("CSeq").unwrap();
            let reply = format!("RTSP/1.0 {status}\r\nCSeq: {cseq}\r\n{extra}\r\n{body}");
            match &mut state.lock().unwrap().pending {
                Some(pending) => {
                    pending.send(&mut stream, reply.as_bytes());
                    if method == "PLAY" {
                        // Sunshine does this once the Client's control stream connects, right after.
                        pending.clear();
                    }
                }
                None => stream.write_all(reply.as_bytes()).unwrap(),
            }
        }
    });
    port
}

/// The control stream: takes the Client and acknowledges what it sends, until `stop`; not while `frozen`. Returns its port.
fn serve_control(stop: Arc<AtomicBool>, frozen: Arc<AtomicBool>) -> u16 {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    thread::spawn(move || {
        let settings = HostSettings {
            peer_limit: 4,
            channel_limit: 0x30,
            ..Default::default()
        };
        let mut host = Host::new(socket, settings).unwrap();
        while !stop.load(Ordering::Relaxed) {
            if frozen.load(Ordering::Relaxed) || matches!(host.service(), Ok(None)) {
                thread::sleep(Duration::from_millis(1));
            }
        }
    });
    port
}
