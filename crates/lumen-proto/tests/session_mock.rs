//! Stream setup against an in-test mock Host: the encrypted RTSP handshake, then the ENet control stream.
//!
//! The mock does its own AES-GCM framing from docs/protocol.md (sections 4.1 and 6.2) instead of reusing
//! lumen's, and reads the ANNOUNCE the way Sunshine does (`a=name:value` lines into a map, with the
//! attributes Sunshine requires), so a mistake on lumen's side shows up here.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use lumen_crypto::AesKey;
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream, TerminationReason};
use lumen_proto::rtsp::{EncryptionFlags, RtspError, StreamConfig, VideoCodec, setup_stream};
use rusty_enet::{Event, Host, HostSettings, Packet};

const KEY: [u8; 16] = [0x5a; 16];
const CONNECT_DATA: u32 = 0x1234_abcd;
const AUDIO_PING: &str = "0123456789abcdef";
const VIDEO_PING: &str = "fedcba9876543210";
const VIDEO_PORT: u16 = 48998;
const AUDIO_PORT: u16 = 49000;

/// Attributes Sunshine reads with `args.at` and has no default for (`SUN rtsp.cpp cmd_announce`).
const REQUIRED: &[&str] = &[
    "x-nv-audio.surround.numChannels",
    "x-nv-audio.surround.channelMask",
    "x-nv-audio.surround.AudioQuality",
    "x-nv-video[0].packetSize",
    "x-nv-video[0].clientViewportHt",
    "x-nv-video[0].clientViewportWd",
    "x-nv-video[0].maxFPS",
    "x-nv-vqos[0].bw.maximumBitrateKbps",
    "x-nv-video[0].videoEncoderSlicesPerFrame",
    "x-nv-video[0].maxNumReferenceFrames",
];

fn aes() -> Aes128Gcm {
    Aes128Gcm::new((&KEY).into())
}

fn iv(seq: u32, origin: u8, purpose: u8) -> [u8; 12] {
    let mut iv = [0u8; 12];
    iv[..4].copy_from_slice(&seq.to_le_bytes());
    iv[10] = origin;
    iv[11] = purpose;
    iv
}

/// One request as the mock Host saw it.
#[derive(Debug, Clone)]
struct Request {
    seal_seq: u32,
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

struct MockHost {
    describe: String,
    control_port: u16,
    requests: Mutex<Vec<Request>>,
    announce: Mutex<Option<HashMap<String, String>>>,
}

/// Serve encrypted RTSP, one request per connection, as Sunshine does.
fn serve_rtsp(listener: TcpListener, host: Arc<MockHost>) {
    let mut host_seq = 0u32;
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else { return };
        let mut head = [0u8; 24];
        if stream.read_exact(&mut head).is_err() {
            continue;
        }
        let word = u32::from_be_bytes(head[0..4].try_into().unwrap());
        assert!(word & 0x8000_0000 != 0, "request is not encrypted");
        let len = (word & 0x7fff_ffff) as usize;
        let seq = u32::from_be_bytes(head[4..8].try_into().unwrap());
        let mut data = vec![0u8; len];
        stream.read_exact(&mut data).unwrap();
        aes()
            .decrypt_in_place_detached(
                Nonce::from_slice(&iv(seq, b'C', b'R')),
                &[],
                &mut data,
                Tag::from_slice(&head[8..24]),
            )
            .expect("Client RTSP message must decrypt with the Client IV");
        let text = String::from_utf8(data).unwrap();
        let (head_text, body) = text.split_once("\r\n\r\n").expect("request has a blank line");
        let mut lines = head_text.split("\r\n");
        let mut start = lines.next().unwrap().split(' ');
        let request = Request {
            seal_seq: seq,
            method: start.next().unwrap().to_string(),
            target: start.next().unwrap().to_string(),
            headers: lines
                .map(|l| {
                    let (n, v) = l.split_once(':').unwrap();
                    (n.trim().to_string(), v.trim().to_string())
                })
                .collect(),
            body: body.to_string(),
        };
        let cseq = request.header("CSeq").unwrap().to_string();
        let (status, extra, payload) = respond(&host, &request);
        host.requests.lock().unwrap().push(request);

        let mut reply = format!("RTSP/1.0 {status}\r\nCSeq: {cseq}\r\n");
        for (n, v) in extra {
            reply.push_str(&format!("{n}: {v}\r\n"));
        }
        reply.push_str("\r\n");
        reply.push_str(&payload);
        host_seq += 1;
        let mut data = reply.into_bytes();
        let tag =
            aes().encrypt_in_place_detached(Nonce::from_slice(&iv(host_seq, b'H', b'R')), &[], &mut data).unwrap();
        let mut frame = (0x8000_0000u32 | data.len() as u32).to_be_bytes().to_vec();
        frame.extend_from_slice(&host_seq.to_be_bytes());
        frame.extend_from_slice(&tag);
        frame.extend_from_slice(&data);
        stream.write_all(&frame).unwrap();
        // Sunshine closes the connection after each reply.
    }
}

fn respond(host: &MockHost, r: &Request) -> (&'static str, Vec<(&'static str, String)>, String) {
    let ok = "200 OK";
    match (r.method.as_str(), r.target.as_str()) {
        ("OPTIONS", _) => (ok, vec![], String::new()),
        ("DESCRIBE", _) => (ok, vec![], host.describe.clone()),
        ("SETUP", t) if t.starts_with("streamid=audio") => (
            ok,
            vec![
                ("Session", "DEADBEEFCAFE;timeout = 90".into()),
                ("Transport", format!("server_port={AUDIO_PORT}")),
                ("X-SS-Ping-Payload", AUDIO_PING.into()),
            ],
            String::new(),
        ),
        ("SETUP", t) if t.starts_with("streamid=video") => (
            ok,
            vec![
                ("Session", "DEADBEEFCAFE;timeout = 90".into()),
                ("Transport", format!("server_port={VIDEO_PORT}")),
                ("X-SS-Ping-Payload", VIDEO_PING.into()),
            ],
            String::new(),
        ),
        ("SETUP", t) if t.starts_with("streamid=control") => (
            ok,
            vec![
                ("Session", "DEADBEEFCAFE;timeout = 90".into()),
                ("Transport", format!("server_port={}", host.control_port)),
                ("X-SS-Connect-Data", CONNECT_DATA.to_string()),
            ],
            String::new(),
        ),
        ("ANNOUNCE", _) => {
            let mut args = HashMap::new();
            for line in r.body.split('\n') {
                let line = line.trim_end_matches(['\r', ' ']);
                if let Some(attr) = line.strip_prefix("a=") {
                    let (name, value) = attr.split_once(':').unwrap();
                    args.insert(name.to_string(), value.trim_end().to_string());
                }
            }
            let complete = REQUIRED.iter().all(|k| args.contains_key(*k));
            *host.announce.lock().unwrap() = Some(args);
            if complete { (ok, vec![], String::new()) } else { ("400 BAD REQUEST", vec![], String::new()) }
        }
        ("PLAY", _) => (ok, vec![], String::new()),
        _ => ("404 NOT FOUND", vec![], String::new()),
    }
}

/// What the mock control server saw.
#[derive(Debug, Default)]
struct ControlLog {
    connect_data: Option<u32>,
    /// (channel, type, payload, client sequence number) in arrival order.
    messages: Vec<(u8, u16, Vec<u8>, u32)>,
    disconnected: bool,
}

/// Open a Client control message by hand (section 6.2).
fn open_client(data: &[u8]) -> (u16, Vec<u8>, u32) {
    assert_eq!(u16::from_le_bytes([data[0], data[1]]), 0x0001, "control message must be in the encrypted envelope");
    let length = u16::from_le_bytes([data[2], data[3]]) as usize;
    assert_eq!(length, data.len() - 4);
    let seq = u32::from_le_bytes(data[4..8].try_into().unwrap());
    let mut inner = data[24..].to_vec();
    aes()
        .decrypt_in_place_detached(
            Nonce::from_slice(&iv(seq, b'C', b'C')),
            &[],
            &mut inner,
            Tag::from_slice(&data[8..24]),
        )
        .expect("control message must decrypt with the Client IV");
    let msg_type = u16::from_le_bytes([inner[0], inner[1]]);
    let len = u16::from_le_bytes([inner[2], inner[3]]) as usize;
    assert_eq!(len, inner.len() - 4);
    (msg_type, inner[4..].to_vec(), seq)
}

fn seal_host(seq: u32, msg_type: u16, payload: &[u8]) -> Vec<u8> {
    let mut inner = msg_type.to_le_bytes().to_vec();
    inner.extend_from_slice(&(payload.len() as u16).to_le_bytes());
    inner.extend_from_slice(payload);
    let tag = aes().encrypt_in_place_detached(Nonce::from_slice(&iv(seq, b'H', b'C')), &[], &mut inner).unwrap();
    let mut out = 0x0001u16.to_le_bytes().to_vec();
    out.extend_from_slice(&((20 + inner.len()) as u16).to_le_bytes());
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&tag);
    out.extend_from_slice(&inner);
    out
}

/// The Host's control server: accept the peer, record messages, and once START A, START B, two pings and an
/// IDR request are in, end the Stream with the graceful termination code.
fn serve_control(socket: UdpSocket, stop: Arc<AtomicBool>) -> ControlLog {
    let settings = HostSettings { peer_limit: 4, channel_limit: 0x30, ..Default::default() };
    let mut host = Host::new(socket, settings).unwrap();
    let mut log = ControlLog::default();
    let mut terminated = false;
    let deadline = Instant::now() + Duration::from_secs(20);
    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        match host.service().unwrap() {
            Some(Event::Connect { data, .. }) => log.connect_data = Some(data),
            Some(Event::Receive { peer, channel_id, packet }) => {
                let (t, p, seq) = open_client(packet.data());
                log.messages.push((channel_id, t, p, seq));
                let pings = log.messages.iter().filter(|m| m.1 == 0x0200).count();
                let idr = log.messages.iter().any(|m| m.1 == 0x0302);
                if !terminated && pings >= 2 && idr {
                    terminated = true;
                    let msg = seal_host(0, 0x0109, &0x8003_0023u32.to_be_bytes());
                    peer.send(0, &Packet::reliable(msg)).unwrap();
                }
            }
            Some(Event::Disconnect { .. }) => {
                log.disconnected = true;
                break;
            }
            None => thread::sleep(Duration::from_millis(1)),
        }
    }
    log
}

const DESCRIBE: &str = "v=0\r\no=SunshineServer 0 0 IN IPv4 127.0.0.1\r\ns=SunshineSession\r\n\
    a=x-ss-general.featureFlags:1\r\na=x-ss-general.encryptionSupported:7\r\n\
    a=x-ss-general.encryptionRequested:0\r\na=x-nv-video[0].refPicInvalidation:1\r\n\
    a=fmtp:96 sprop-parameter-sets=AAAAAU\r\na=rtpmap:98 AV1/90000\r\n\
    a=fmtp:97 surround-params=21101\r\nt=0 0\r\nm=video 47998 RTP/AVP 96\r\n";

fn start_rtsp(describe: &str, control_port: u16) -> (u16, Arc<MockHost>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let host = Arc::new(MockHost {
        describe: describe.into(),
        control_port,
        requests: Mutex::new(vec![]),
        announce: Mutex::new(None),
    });
    let h = host.clone();
    thread::spawn(move || serve_rtsp(listener, h));
    (port, host)
}

fn portrait_444_hevc() -> StreamConfig {
    let mut config = StreamConfig::new(1080, 1920, 60, 20_000, VideoCodec::Hevc);
    config.yuv444 = true;
    config
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn portrait_444_hevc_stream_setup_and_control() {
    let control_socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let control_port = control_socket.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let control_stop = stop.clone();
    let control = thread::spawn(move || serve_control(control_socket, control_stop));
    let (rtsp_port, mock) = start_rtsp(DESCRIBE, control_port);

    let localhost = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let key = AesKey::from_bytes(KEY);
    let url = format!("rtspenc://192.168.1.20:{rtsp_port}");
    let setup = setup_stream(localhost, &url, &key, &portrait_444_hevc()).await.expect("handshake");

    // What the handshake learned.
    assert_eq!(setup.session_id, "DEADBEEFCAFE");
    assert_eq!((setup.audio_port, setup.video_port, setup.control_port), (AUDIO_PORT, VIDEO_PORT, control_port));
    assert_eq!(setup.audio_ping_payload.as_ref().map(|p| &p[..]), Some(AUDIO_PING.as_bytes()));
    assert_eq!(setup.video_ping_payload.as_ref().map(|p| &p[..]), Some(VIDEO_PING.as_bytes()));
    assert_eq!(setup.control_connect_data, Some(CONNECT_DATA));
    assert_eq!(setup.encryption, EncryptionFlags(7));
    assert_eq!(setup.packet_size, 1392 - 32);
    assert!(setup.host.pen_touch() && setup.host.hevc);

    // The requests, in order, each sealed with the next Client sequence number.
    let requests = mock.requests.lock().unwrap().clone();
    let seen: Vec<(&str, &str)> = requests.iter().map(|r| (r.method.as_str(), r.target.as_str())).collect();
    assert_eq!(
        seen,
        [
            ("OPTIONS", url.as_str()),
            ("DESCRIBE", url.as_str()),
            ("SETUP", "streamid=audio/0/0"),
            ("SETUP", "streamid=video/0/0"),
            ("SETUP", "streamid=control/13/0"),
            ("ANNOUNCE", "streamid=control/13/0"),
            ("PLAY", "/"),
        ]
    );
    for (i, r) in requests.iter().enumerate() {
        assert_eq!(r.seal_seq, i as u32 + 1);
        assert_eq!(r.header("CSeq"), Some((i + 1).to_string().as_str()));
        assert_eq!(r.header("X-GS-ClientVersion"), Some("14"));
        assert_eq!(r.header("Host"), Some("127.0.0.1"));
        if i >= 3 {
            assert_eq!(r.header("Session"), Some("DEADBEEFCAFE"), "{} carries the Session", r.method);
        }
    }
    assert_eq!(requests[2].header("Transport"), Some("unicast;X-GS-ClientPort=50000-50001"));
    let announce = &requests[5];
    assert_eq!(announce.header("Content-type"), Some("application/sdp"));
    assert_eq!(announce.header("Content-length"), Some(announce.body.len().to_string().as_str()));
    assert!(announce.body.starts_with("v=0\r\no=android 0 14 IN IPv4 127.0.0.1\r\ns=NVIDIA Streaming Client\r\n"));
    assert!(announce.body.ends_with(&format!("t=0 0\r\nm=video {VIDEO_PORT}  \r\n")));

    // The SDP the Host reads: a 1080x1920 portrait, 4:4:4 HEVC request.
    let args = mock.announce.lock().unwrap().clone().expect("ANNOUNCE was read");
    let want = [
        ("x-nv-video[0].clientViewportWd", "1080"),
        ("x-nv-video[0].clientViewportHt", "1920"),
        ("x-nv-video[0].maxFPS", "60"),
        ("x-nv-video[0].clientRefreshRateX100", "6000"),
        ("x-ss-video[0].chromaSamplingType", "1"),
        ("x-nv-vqos[0].bitStreamFormat", "1"),
        ("x-nv-clientSupportHevc", "1"),
        ("x-nv-video[0].dynamicRangeMode", "0"),
        ("x-nv-video[0].encoderCscMode", "3"),
        ("x-nv-video[0].packetSize", "1360"),
        ("x-nv-vqos[0].bw.maximumBitrateKbps", "16000"),
        ("x-ml-video.configuredBitrateKbps", "20000"),
        ("x-ss-general.encryptionEnabled", "7"),
        ("x-nv-general.featureFlags", "167"),
        ("x-nv-general.useReliableUdp", "13"),
        ("x-ml-general.featureFlags", "3"),
        ("x-nv-vqos[0].fec.minRequiredFecPackets", "2"),
        ("x-nv-video[0].videoEncoderSlicesPerFrame", "1"),
        ("x-nv-audio.surround.numChannels", "2"),
        ("x-nv-audio.surround.channelMask", "3"),
        ("x-nv-aqos.packetDuration", "5"),
    ];
    for (name, value) in want {
        assert_eq!(args.get(name).map(String::as_str), Some(value), "{name}");
    }

    // The control stream.
    let mut stream = ControlStream::connect(ControlConfig {
        addr: SocketAddr::new(localhost, setup.control_port),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    })
    .await
    .expect("control connect");
    stream.video_seen();
    tokio::time::sleep(Duration::from_millis(250)).await;
    stream.request_idr().unwrap();
    let event = tokio::time::timeout(Duration::from_secs(10), stream.next_event()).await.expect("termination in time");
    assert_eq!(event, Some(ControlEvent::Terminated(TerminationReason::Graceful)));
    assert!(stream.stats().round_trip_time < Duration::from_secs(1));
    stream.disconnect();

    let log = tokio::task::spawn_blocking(move || control.join().unwrap()).await.unwrap();
    stop.store(true, Ordering::Relaxed);
    assert_eq!(log.connect_data, Some(CONNECT_DATA));
    let (first, second) = (&log.messages[0], &log.messages[1]);
    assert_eq!((first.0, first.1, first.2.as_slice()), (0, 0x0305, &[0u8, 0][..]), "START A first");
    assert_eq!((second.0, second.1, second.2.as_slice()), (0, 0x0307, &[0u8][..]), "then START B");
    for (i, m) in log.messages.iter().enumerate() {
        assert_eq!(m.3, i as u32, "Client sequence numbers count up from 0");
    }
    let pings: Vec<_> = log.messages.iter().filter(|m| m.1 == 0x0200).collect();
    assert!(pings.len() >= 2);
    assert!(pings.iter().all(|m| m.0 == 0 && m.2 == [4, 0, 0, 0, 0, 0, 0, 0]));
    let idr = log.messages.iter().find(|m| m.1 == 0x0302).unwrap();
    assert_eq!((idr.0, idr.2.as_slice()), (1, &[0u8, 0][..]), "IDR request on the urgent channel");
    assert!(log.disconnected, "the Client disconnects its ENet peer");
}

#[tokio::test]
async fn host_without_the_codec_or_control_encryption_is_refused() {
    let key = AesKey::from_bytes(KEY);
    let localhost = IpAddr::V4(Ipv4Addr::LOCALHOST);

    let no_hevc = DESCRIBE.replace("a=fmtp:96 sprop-parameter-sets=AAAAAU\r\n", "");
    let (port, mock) = start_rtsp(&no_hevc, 1);
    let err = setup_stream(localhost, &format!("rtspenc://127.0.0.1:{port}"), &key, &portrait_444_hevc()).await;
    assert!(matches!(err, Err(RtspError::CodecUnsupported(VideoCodec::Hevc))), "{err:?}");
    assert_eq!(mock.requests.lock().unwrap().len(), 2, "stops after DESCRIBE");

    let no_control = DESCRIBE.replace("encryptionSupported:7", "encryptionSupported:6");
    let (port, _) = start_rtsp(&no_control, 1);
    let err = setup_stream(localhost, &format!("rtspenc://127.0.0.1:{port}"), &key, &portrait_444_hevc()).await;
    assert!(matches!(err, Err(RtspError::NoControlEncryption)), "{err:?}");
}

#[tokio::test]
async fn control_connect_times_out_cleanly_when_nobody_answers() {
    // A bound socket nobody serves: the connect must not report success. The full 10 s connect timeout is
    // not waited for; the ENet thread ends by itself when it runs out.
    let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
    let addr = silent.local_addr().unwrap();
    let connect = ControlStream::connect(ControlConfig { addr, connect_data: 0, key: AesKey::from_bytes(KEY) });
    // Within a second the connect is still pending (no false success).
    assert!(tokio::time::timeout(Duration::from_secs(1), connect).await.is_err());
}
