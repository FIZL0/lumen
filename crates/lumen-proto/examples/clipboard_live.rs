//! Live check: Apollo's clipboard (`HostClient::clipboard_text` and `set_clipboard_text`) against a real Apollo
//! Host, with and without a running Stream of this Client. During the Stream the check receives the video and
//! audio and decodes them (FFmpeg software H.264, Opus), so the clipboard is used beside a full Stream.
//!
//! Not a test: run it against a scratch Apollo Host (docs/test-host.md, "Apollo in the Windows VM"), never a
//! person's own Host.
//!
//! ```text
//! cargo run -p lumen-proto --example clipboard_live -- <host> <http-port> <pairing-dir> [<PIN>]
//! ```
//!
//! `<pairing-dir>` is the folder `stream_live` uses (Client identity and `host-cert.der`). With no saved
//! Pairing, give a PIN and enter it on the Host (Apollo's web UI or its `/api/pin`) while the example waits.
//! Apollo gives the first Client it pairs every permission, clipboard included; a later Client gets only
//! view and list, and this check then stops at "no clipboard permission".
//!
//! The steps, each printed with its result:
//! 1. clipboard get with no Stream: the Host must refuse it with 403 (no connected Stream).
//! 2. `/launch`, RTSP and the ENet control stream: a Stream of this Client.
//! 3. video and audio: receive and decode until [`MIN_PICTURES`] pictures (one an IDR frame) and
//!    [`MIN_AUDIO_PACKETS`] Opus packets have been decoded.
//! 4. clipboard set to a fresh text, then clipboard get: it must read back the same text.
//! 5. video and audio still decode afterwards: more pictures and audio packets within [`AFTER_WAIT`].
//! 6. `/cancel`, then clipboard get again: refused with 403 once more.
//!
//! No PIN, Stream key or certificate is printed.

use std::net::IpAddr;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use lumen_crypto::{AesKey, ClientIdentity};
use lumen_decode::{Acceleration, Codec, DecodeError, DecoderConfig, EncodedFrame, VideoDecoder};
use lumen_proto::audio::{AudioEvent, AudioKey, receive_audio};
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream};
use lumen_proto::http::{ClipboardRefusal, HostError, LaunchReply, LaunchRequest};
use lumen_proto::rtsp::{EncryptionFlags, StreamConfig, StreamSetup, VideoCodec, setup_stream};
use lumen_proto::video::{FrameKind, VideoConfig, VideoEvent, receive_video_with_key};
use lumen_proto::{HostClient, UniqueId, pair};
use rand_core::{OsRng, RngCore};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

const DEVICE: &str = "lumen-live-check";
const HOST_CERT_FILE: &str = "host-cert.der";
/// Time for the Host to register the Stream once the control stream is up.
const SETTLE: Duration = Duration::from_millis(500);
const CANCEL_TRIES: u32 = 4;
/// How long the first requests after a fresh Pairing wait for the permission grant, and how far apart they try.
const FRESH_GRANT_WAIT: Duration = Duration::from_secs(10);
const FRESH_GRANT_RETRY: Duration = Duration::from_secs(1);

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FPS: u32 = 30;
const BITRATE_KBPS: u32 = 5_000;
/// Samples per channel in one 5 ms Opus packet (`StreamConfig::new` asks for 5 ms packets).
const AUDIO_FRAME_SAMPLES: u32 = 240;

/// Pictures to decode, one of them from an IDR frame, before the clipboard is used.
const MIN_PICTURES: u64 = 10;
/// Opus packets to decode (half a second at 5 ms each) before the clipboard is used.
const MIN_AUDIO_PACKETS: u64 = 100;
/// How long to wait for the first pictures and audio.
const MEDIA_TIMEOUT: Duration = Duration::from_secs(30);
/// How long video and audio must keep decoding after the clipboard steps.
const AFTER_WAIT: Duration = Duration::from_secs(2);
/// Sends of one frame to a full video decoder before giving up.
const FULL_RETRIES: u32 = 16;

async fn resolve(host: &str, port: u16) -> Result<IpAddr, String> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse() {
        return Ok(ip);
    }
    let mut addrs = tokio::net::lookup_host((bare, port)).await.map_err(|e| format!("resolve {host}: {e}"))?;
    addrs.next().map(|a| a.ip()).ok_or_else(|| format!("resolve {host}: no address"))
}

/// A Client pinned to the Host: from the saved Pairing in `dir`, or by pairing with `pin` and saving it.
/// The flag is true when this call paired.
async fn pinned_client(host: &str, port: u16, dir: &Path, pin: Option<&String>) -> Result<(HostClient, bool), String> {
    let cert_path = dir.join(HOST_CERT_FILE);
    let unpaired = HostClient::new(host, port, UniqueId::random()).map_err(|e| e.to_string())?;
    if cert_path.exists() {
        let identity = ClientIdentity::load(dir).map_err(|e| format!("load identity: {e}"))?;
        let host_cert = std::fs::read(&cert_path).map_err(|e| format!("read {HOST_CERT_FILE}: {e}"))?;
        let info = unpaired.server_info_http().await.map_err(|e| e.to_string())?;
        println!("serverinfo (HTTP): {} {:?}", info.hostname, info.app_version);
        return unpaired.pinned(&identity, &host_cert, info.https_port).map(|c| (c, false)).map_err(|e| e.to_string());
    }
    let Some(pin) = pin else {
        return Err(format!("no saved Pairing in {}: give a PIN to pair first", dir.display()));
    };
    let identity = ClientIdentity::load_or_generate(dir).map_err(|e| e.to_string())?;
    println!("pairing ...");
    let paired = pair(&unpaired, &identity, pin, DEVICE).await.map_err(|e| e.to_string())?;
    lumen_crypto::private_file::write_private(&cert_path, &paired.host_cert_der)
        .map_err(|e| format!("save {HOST_CERT_FILE}: {e}"))?;
    println!("paired; Host certificate saved");
    Ok((paired.client, true))
}

/// Right after a fresh Pairing, wait until `grant_deadline` for `scripts/apollo-host/pin.sh` to grant the new
/// Client every permission: Apollo gives it only view and list, so until then a clipboard get answers 401
/// (no clipboard permission) instead of 403 (no Stream).
async fn wait_for_fresh_grant(client: &HostClient, grant_deadline: Instant) {
    loop {
        match client.clipboard_text().await {
            Err(HostError::ClipboardRefused(ClipboardRefusal::NoPermission)) => {
                if Instant::now() >= grant_deadline {
                    println!("clipboard get right after pairing: still no permission after {FRESH_GRANT_WAIT:?}");
                    return;
                }
                println!("clipboard get right after pairing: no permission yet, waiting for the grant");
                tokio::time::sleep(FRESH_GRANT_RETRY).await;
            }
            _ => return,
        }
    }
}

/// `/launch`; right after a fresh Pairing (`grant_deadline` is set), a 403 is tried again every
/// [`FRESH_GRANT_RETRY`] until that deadline, as the permission grant may not be in yet (see
/// [`wait_for_fresh_grant`]).
async fn launch(
    client: &HostClient,
    request: &LaunchRequest,
    grant_deadline: Option<Instant>,
) -> Result<LaunchReply, String> {
    loop {
        match client.launch(request).await {
            Err(HostError::Status { code: 403, .. } | HostError::Http(403))
                if grant_deadline.is_some_and(|d| Instant::now() < d) =>
            {
                println!("launch: 403 right after pairing, the permission grant may not be in yet; trying again");
                tokio::time::sleep(FRESH_GRANT_RETRY).await;
            }
            other => return other.map_err(|e| format!("launch: {e}")),
        }
    }
}

/// A clipboard get that the Host must refuse because this Client has no Stream.
async fn expect_no_stream(client: &HostClient, when: &str) -> Result<(), String> {
    match client.clipboard_text().await {
        Err(HostError::ClipboardRefused(ClipboardRefusal::NoStream)) => {
            println!("clipboard get {when}: refused, no connected Stream (as expected)");
            Ok(())
        }
        Err(e) => Err(format!("clipboard get {when}: expected the no-Stream refusal, got: {e}")),
        Ok(text) => Err(format!("clipboard get {when}: expected the no-Stream refusal, got {} bytes", text.len())),
    }
}

/// What the video and audio decoders have done so far, shared with their threads and tasks.
#[derive(Default)]
struct MediaCounts {
    /// Pictures the video decoder put out.
    pictures: AtomicU64,
    /// Encoded frames that were IDR frames and decoded without error.
    idr_frames: AtomicU64,
    /// Frames the decoder refused, and frames the depacketizer could not rebuild.
    video_errors: AtomicU64,
    /// Opus packets decoded.
    audio_packets: AtomicU64,
    /// Audio packets lost for good (concealed).
    audio_lost: AtomicU64,
    /// Opus packets the decoder refused.
    audio_errors: AtomicU64,
    /// Decoded Opus packets with a sample above -60 dBFS: tells real sound from silence.
    audio_loud: AtomicU64,
    /// Width and height of the last picture, packed as `width << 32 | height`.
    picture_size: AtomicU64,
}

impl MediaCounts {
    fn line(&self) -> String {
        let size = self.picture_size.load(Ordering::Relaxed);
        format!(
            "video: {} pictures ({}x{}), {} IDR frames, {} errors; audio: {} Opus packets decoded ({} not silent), {} lost, {} errors",
            self.pictures.load(Ordering::Relaxed),
            size >> 32,
            size & 0xffff_ffff,
            self.idr_frames.load(Ordering::Relaxed),
            self.video_errors.load(Ordering::Relaxed),
            self.audio_packets.load(Ordering::Relaxed),
            self.audio_loud.load(Ordering::Relaxed),
            self.audio_lost.load(Ordering::Relaxed),
            self.audio_errors.load(Ordering::Relaxed),
        )
    }
}

/// The Stream's video and audio, received and decoded in the background.
struct Media {
    counts: Arc<MediaCounts>,
    /// The video decoder asks for an IDR frame here (sent on through the control stream).
    idr_requests: mpsc::UnboundedReceiver<()>,
    receivers: Vec<tokio::task::JoinHandle<std::io::Result<()>>>,
    audio_decode: tokio::task::JoinHandle<()>,
    video_decode: std::thread::JoinHandle<()>,
    video_seen: bool,
}

async fn connected_udp(ip: IpAddr, port: u16) -> Result<UdpSocket, String> {
    let bind = if ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let socket = UdpSocket::bind(bind).await.map_err(|e| format!("bind UDP: {e}"))?;
    socket.connect((ip, port)).await.map_err(|e| format!("connect UDP to port {port}: {e}"))?;
    Ok(socket)
}

impl Media {
    async fn start(ip: IpAddr, setup: &StreamSetup, key: &AesKey, key_id: i32) -> Result<Media, String> {
        let counts = Arc::new(MediaCounts::default());
        let mut decoder = lumen_decode::open(DecoderConfig { codec: Codec::H264, acceleration: Acceleration::Software })
            .map_err(|e| format!("open the video decoder: {e}"))?;
        println!("video decoder: {}", decoder.backend());
        let mut opus = lumen_audio::OpusDecoder::new(
            lumen_audio::OpusConfig::stereo(AUDIO_FRAME_SAMPLES).map_err(|e| format!("Opus config: {e}"))?,
        )
        .map_err(|e| format!("open the Opus decoder: {e}"))?;

        let video_socket = connected_udp(ip, setup.video_port).await?;
        let audio_socket = connected_udp(ip, setup.audio_port).await?;
        let (video_tx, mut video_rx) = mpsc::channel(256);
        let (audio_tx, mut audio_rx) = mpsc::channel(1024);
        let (idr_tx, idr_requests) = mpsc::unbounded_channel();
        let video_config = VideoConfig { packet_size: setup.packet_size as usize };
        let audio_key = setup.encryption.contains(EncryptionFlags::AUDIO).then(|| AudioKey { key: key.clone(), key_id });
        let receivers = vec![
            tokio::spawn(receive_video_with_key(
                video_socket,
                video_config,
                setup.encryption.contains(EncryptionFlags::VIDEO).then(|| key.clone()),
                setup.video_ping_payload,
                video_tx,
            )),
            tokio::spawn(receive_audio(audio_socket, audio_key, setup.audio_ping_payload, audio_tx)),
        ];

        let video_counts = counts.clone();
        let video_decode = std::thread::Builder::new()
            .name("video-decode".into())
            .spawn(move || {
                // After a loss, frames are dropped until the next IDR frame.
                let mut need_idr = true;
                while let Some(event) = video_rx.blocking_recv() {
                    match event {
                        VideoEvent::Frame(frame) => {
                            if need_idr && frame.kind != FrameKind::Idr {
                                continue;
                            }
                            match decode(&mut *decoder, &frame.data, frame.index as i64, &video_counts) {
                                Ok(()) => {
                                    if frame.kind == FrameKind::Idr {
                                        need_idr = false;
                                        video_counts.idr_frames.fetch_add(1, Ordering::Relaxed);
                                    }
                                }
                                Err(e) => {
                                    eprintln!("video frame {}: {e}", frame.index);
                                    video_counts.video_errors.fetch_add(1, Ordering::Relaxed);
                                    decoder.reset();
                                    need_idr = true;
                                    let _ = idr_tx.send(());
                                }
                            }
                        }
                        VideoEvent::RequestIdr { lost_frame } => {
                            eprintln!("video frame {lost_frame} lost: asking for an IDR frame");
                            video_counts.video_errors.fetch_add(1, Ordering::Relaxed);
                            decoder.reset();
                            need_idr = true;
                            let _ = idr_tx.send(());
                        }
                    }
                }
            })
            .map_err(|e| format!("start the video decoder thread: {e}"))?;

        let audio_counts = counts.clone();
        let audio_decode = tokio::spawn(async move {
            // -60 dBFS.
            const LOUD: f32 = 0.001;
            while let Some(event) = audio_rx.recv().await {
                match event {
                    AudioEvent::Frame(frame) => match opus.decode(&frame.data) {
                        Ok(samples) => {
                            audio_counts.audio_packets.fetch_add(1, Ordering::Relaxed);
                            if samples.iter().any(|s| s.abs() > LOUD) {
                                audio_counts.audio_loud.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(e) => {
                            eprintln!("audio packet {}: {e}", frame.sequence);
                            audio_counts.audio_errors.fetch_add(1, Ordering::Relaxed);
                        }
                    },
                    AudioEvent::Lost { .. } => {
                        audio_counts.audio_lost.fetch_add(1, Ordering::Relaxed);
                        let _ = opus.conceal();
                    }
                }
            }
        });

        Ok(Media { counts, idr_requests, receivers, audio_decode, video_decode, video_seen: false })
    }

    /// Stop receiving, then wait for both decoders to end.
    async fn stop(self) {
        for receiver in &self.receivers {
            receiver.abort();
        }
        for receiver in self.receivers {
            if let Ok(Err(e)) = receiver.await {
                eprintln!("media receiver ended with: {e}");
            }
        }
        let _ = self.audio_decode.await;
        let _ = tokio::task::spawn_blocking(move || self.video_decode.join()).await;
    }
}

/// Decode one access unit and count the pictures that come out.
fn decode(decoder: &mut dyn VideoDecoder, data: &[u8], pts: i64, counts: &MediaCounts) -> Result<(), DecodeError> {
    let frame = EncodedFrame { data, pts };
    // Full means: take the decoded pictures, then send again. A decoder that stays full without giving any is
    // stuck; fail rather than spin.
    for _ in 0..FULL_RETRIES {
        match decoder.send(&frame) {
            Ok(()) => return receive_all(decoder, counts),
            Err(DecodeError::Full) => receive_all(decoder, counts)?,
            Err(e) => return Err(e),
        }
    }
    Err(DecodeError::Backend(format!("still full after {FULL_RETRIES} tries")))
}

fn receive_all(decoder: &mut dyn VideoDecoder, counts: &MediaCounts) -> Result<(), DecodeError> {
    while let Some(picture) = decoder.receive()? {
        let format = picture.format();
        counts.picture_size.store(u64::from(format.width) << 32 | u64::from(format.height), Ordering::Relaxed);
        counts.pictures.fetch_add(1, Ordering::Relaxed);
    }
    Ok(())
}

/// RTSP, the control stream, video and audio decoding, then clipboard set and get while all of it runs.
async fn stream_and_clipboard(
    client: &HostClient,
    ip: IpAddr,
    session_url: &str,
    key: &AesKey,
    key_id: i32,
) -> Result<(), String> {
    let config = StreamConfig::new(WIDTH, HEIGHT, FPS, BITRATE_KBPS, VideoCodec::H264);
    let setup = setup_stream(ip, session_url, key, &config).await.map_err(|e| format!("RTSP: {e}"))?;
    println!(
        "RTSP done: video={} audio={} control={} encryption={:#x} packet size={}",
        setup.video_port, setup.audio_port, setup.control_port, setup.encryption.0, setup.packet_size
    );
    let control = ControlConfig {
        addr: (ip, setup.control_port).into(),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    };
    let mut control = ControlStream::connect(control).await.map_err(|e| format!("control stream: {e}"))?;
    println!("control stream connected");
    let mut media = match Media::start(ip, &setup, key, key_id).await {
        Ok(media) => media,
        Err(e) => {
            control.disconnect();
            return Err(e);
        }
    };
    let result = clipboard_beside_media(client, &mut control, &mut media).await;
    println!("{}", media.counts.line());
    media.stop().await;
    let stats = control.stats();
    println!("control stream rtt={:?}", stats.round_trip_time);
    control.disconnect();
    result
}

async fn clipboard_beside_media(
    client: &HostClient,
    control: &mut ControlStream,
    media: &mut Media,
) -> Result<(), String> {
    let started = Instant::now();
    loop {
        wait_watching(control, media, SETTLE).await?;
        let c = &media.counts;
        let pictures = c.pictures.load(Ordering::Relaxed);
        let idr = c.idr_frames.load(Ordering::Relaxed);
        let audio = c.audio_packets.load(Ordering::Relaxed);
        if pictures >= MIN_PICTURES && idr >= 1 && audio >= MIN_AUDIO_PACKETS {
            println!("decoding before the clipboard steps, after {:?}: {}", started.elapsed(), c.line());
            break;
        }
        if started.elapsed() > MEDIA_TIMEOUT {
            return Err(format!("video and audio did not decode within {MEDIA_TIMEOUT:?}: {}", c.line()));
        }
    }

    // ASCII, two- and three-byte UTF-8, a newline, and a per-run nonce so a stale clipboard cannot pass.
    let text = format!("lumen clipboard héllo ✓\nrun {:08x}", OsRng.next_u32());
    client.set_clipboard_text(&text).await.map_err(|e| format!("clipboard set during the Stream: {e}"))?;
    println!("clipboard set during the Stream: accepted ({} bytes): {text:?}", text.len());
    wait_watching(control, media, SETTLE).await?;
    let back = client.clipboard_text().await.map_err(|e| format!("clipboard get during the Stream: {e}"))?;
    // Windows may hand text back with CRLF line ends.
    let normalised = back.replace("\r\n", "\n");
    if normalised != text {
        return Err(format!("clipboard get during the Stream: read back {back:?}, set {text:?}"));
    }
    println!("clipboard get during the Stream: same text read back ({} bytes)", back.len());
    if back != normalised {
        println!("note: the Host returned CRLF line ends");
    }

    let c = &media.counts;
    let (pictures, audio) = (c.pictures.load(Ordering::Relaxed), c.audio_packets.load(Ordering::Relaxed));
    wait_watching(control, media, AFTER_WAIT).await?;
    let c = &media.counts;
    let (more_pictures, more_audio) =
        (c.pictures.load(Ordering::Relaxed) - pictures, c.audio_packets.load(Ordering::Relaxed) - audio);
    println!("decoding after the clipboard steps, in {AFTER_WAIT:?}: {more_pictures} more pictures, {more_audio} more Opus packets");
    if more_pictures == 0 || more_audio == 0 {
        return Err("video or audio stopped decoding after the clipboard steps".into());
    }
    Ok(())
}

/// Wait `time`, failing at once if the Host ends the Stream. Passes the video decoder's IDR requests on.
async fn wait_watching(control: &mut ControlStream, media: &mut Media, time: Duration) -> Result<(), String> {
    let deadline = tokio::time::sleep(time);
    tokio::pin!(deadline);
    loop {
        if !media.video_seen && media.counts.pictures.load(Ordering::Relaxed) > 0 {
            media.video_seen = true;
            control.video_seen();
        }
        tokio::select! {
            _ = &mut deadline => return Ok(()),
            Some(()) = media.idr_requests.recv() => {
                control.request_idr().map_err(|e| format!("request an IDR frame: {e}"))?;
            }
            event = control.next_event() => match event {
                Some(ControlEvent::Message { msg_type, payload }) => {
                    println!("control message {msg_type:#06x} ({} bytes)", payload.len());
                }
                Some(ControlEvent::Terminated(reason)) => return Err(format!("the Host ended the Stream: {reason:?}")),
                Some(ControlEvent::Lost { stalled }) => return Err(format!("the Host dropped the Stream after a {stalled:?} stall")),
                Some(ControlEvent::Disconnected) | None => return Err("the control stream disconnected".into()),
            },
        }
    }
}

async fn run(args: &[String]) -> Result<(), String> {
    let [host, port, dir, rest @ ..] = args else {
        return Err("usage: clipboard_live <host> <http-port> <pairing-dir> [<PIN>]".into());
    };
    let port: u16 = port.parse().map_err(|_| "bad port")?;
    let ip = resolve(host, port).await?;
    let (client, fresh_pairing) = pinned_client(host, port, Path::new(dir), rest.first()).await?;
    let info = client.server_info().await.map_err(|e| e.to_string())?;
    if !info.paired {
        return Err("HTTPS serverinfo does not show PairStatus 1: pair again (delete host-cert.der)".into());
    }

    // One budget for both waits on the permission grant after a fresh Pairing.
    let grant_deadline = fresh_pairing.then(|| Instant::now() + FRESH_GRANT_WAIT);
    if let Some(deadline) = grant_deadline {
        wait_for_fresh_grant(&client, deadline).await;
    }
    expect_no_stream(&client, "before the Stream").await?;

    let apps = client.app_list().await.map_err(|e| e.to_string())?;
    let app = apps.iter().find(|a| a.title == "Desktop").or_else(|| apps.first()).ok_or("the Host lists no app")?;
    let mut key = [0u8; 16];
    OsRng.fill_bytes(&mut key);
    let key = AesKey::from_bytes(key);
    let key_id = OsRng.next_u32() as i32;
    let mut request = LaunchRequest::new(app.id, WIDTH, HEIGHT, FPS, key.clone(), key_id);
    request.app_uuid = app.uuid.clone();
    let reply = launch(&client, &request, grant_deadline).await?;
    println!("launched {:?}", app.title);

    let result = stream_and_clipboard(&client, ip, &reply.session_url, &key, key_id).await;

    // As in stream_live: the Host may answer /cancel only once the session has ended.
    let mut cancelled = false;
    for attempt in 1..=CANCEL_TRIES {
        match client.cancel().await {
            Ok(_) => {
                println!("cancel: answered");
                cancelled = true;
                break;
            }
            Err(e) => println!("cancel try {attempt} of {CANCEL_TRIES}: {e}"),
        }
    }
    result?;
    if !cancelled {
        return Err("the Host never answered /cancel".into());
    }
    expect_no_stream(&client, "after /cancel").await
}

#[tokio::main]
async fn main() -> ExitCode {
    #[allow(deprecated)] // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(()) => {
            println!("clipboard_live: OK");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("clipboard_live: {e}");
            ExitCode::FAILURE
        }
    }
}
