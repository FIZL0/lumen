//! Live check: set up a Stream with a real Host through lumen-proto: `/launch`, the RTSP handshake and the
//! ENet control stream, up to the first ENet round trip, then `/cancel`.
//!
//! Not a test: run it against lumen's virtual test host only (docs/test-host.md), never a person's own Host.
//!
//! ```text
//! scripts/test-host/up.sh
//! # First run, no saved Pairing yet: pair, save the Host certificate, then stream.
//! cargo run -p lumen-proto --example stream_live -- 127.0.0.1 57989 <pairing-dir> <PIN> &
//! scripts/test-host/pin.sh <PIN> lumen-live-check
//! # Later runs use the saved Pairing.
//! cargo run -p lumen-proto --example stream_live -- 127.0.0.1 57989 <pairing-dir>
//! ```
//!
//! `<pairing-dir>` (outside the repo) holds the Client identity and `host-cert.der`, the Host certificate saved
//! at pairing. With both there, no PIN is needed. The example prints the agreed ports, encryption and the
//! control stream's round-trip time; no PIN, key or certificate is printed. It exits 0 once the control
//! stream has had an ENet round trip with the Host and `/cancel` has been sent.

use std::net::IpAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream};
use lumen_proto::http::LaunchRequest;
use lumen_proto::rtsp::{EncryptionFlags, StreamConfig, VideoCodec, setup_stream};
use lumen_proto::{HostClient, UniqueId, pair};
use rand_core::{OsRng, RngCore};

const DEVICE: &str = "lumen-live-check";
const HOST_CERT_FILE: &str = "host-cert.der";
/// ENet's starting round-trip estimate (ENET_PEER_DEFAULT_ROUND_TRIP_TIME): the first acknowledgement the
/// Host sends moves the estimate away from it.
const ENET_DEFAULT_RTT: Duration = Duration::from_millis(500);
/// Two ENet ping intervals (ENET_PEER_PING_INTERVAL is 500 ms).
const ENET_PINGS_SEEN: Duration = Duration::from_millis(1_000);
/// How long to keep the control stream up after the first round trip. A Host that never acknowledges
/// anything fails earlier: the ENet connect itself needs its acknowledgement.
const HOLD: Duration = Duration::from_secs(2);
/// `/cancel` tries; see `run`.
const CANCEL_TRIES: u32 = 4;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FPS: u32 = 30;
const BITRATE_KBPS: u32 = 5_000;

async fn resolve(host: &str, port: u16) -> Result<IpAddr, String> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse() {
        return Ok(ip);
    }
    let mut addrs = tokio::net::lookup_host((bare, port)).await.map_err(|e| format!("resolve {host}: {e}"))?;
    addrs.next().map(|a| a.ip()).ok_or_else(|| format!("resolve {host}: no address"))
}

/// A Client pinned to the Host: from the saved Pairing in `dir`, or by pairing with `pin` and saving it.
async fn pinned_client(host: &str, port: u16, dir: &Path, pin: Option<&String>) -> Result<HostClient, String> {
    let cert_path = dir.join(HOST_CERT_FILE);
    let unpaired = HostClient::new(host, port, UniqueId::random()).map_err(|e| e.to_string())?;
    if cert_path.exists() {
        let identity = ClientIdentity::load(dir).map_err(|e| format!("load identity: {e}"))?;
        let host_cert = std::fs::read(&cert_path).map_err(|e| format!("read {HOST_CERT_FILE}: {e}"))?;
        let info = unpaired.server_info_http().await.map_err(|e| e.to_string())?;
        println!("serverinfo (HTTP): {} {:?} https_port={:?}", info.hostname, info.app_version, info.https_port);
        println!("using the saved Pairing");
        return unpaired.pinned(&identity, &host_cert, info.https_port).map_err(|e| e.to_string());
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
    Ok(paired.client)
}

fn encryption_names(flags: EncryptionFlags) -> String {
    let names: Vec<&str> = [
        (EncryptionFlags::CONTROL_V2, "control"),
        (EncryptionFlags::VIDEO, "video"),
        (EncryptionFlags::AUDIO, "audio"),
    ]
    .into_iter()
    .filter(|(f, _)| flags.contains(*f))
    .map(|(_, n)| n)
    .collect();
    if names.is_empty() { "none".into() } else { names.join("+") }
}

/// Everything after `/launch`: RTSP, then the control stream up to its first round trip.
async fn stream(ip: IpAddr, session_url: &str, key: &AesKey) -> Result<(), String> {
    let config = StreamConfig::new(WIDTH, HEIGHT, FPS, BITRATE_KBPS, VideoCodec::H264);
    let setup = setup_stream(ip, session_url, key, &config).await.map_err(|e| format!("RTSP: {e}"))?;
    println!(
        "RTSP done: session={} video={} audio={} control={} encryption={} ({:#x}) packet_size={} connect_data={}",
        setup.session_id,
        setup.video_port,
        setup.audio_port,
        setup.control_port,
        encryption_names(setup.encryption),
        setup.encryption.0,
        setup.packet_size,
        if setup.control_connect_data.is_some() { "given" } else { "none" },
    );
    println!(
        "Host: feature_flags={:#x} encryption supported={:#x} requested={:#x}",
        setup.host.feature_flags, setup.host.encryption_supported.0, setup.host.encryption_requested.0
    );

    let control = ControlConfig {
        addr: (ip, setup.control_port).into(),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    };
    let mut control = ControlStream::connect(control).await.map_err(|e| format!("control stream: {e}"))?;
    println!("control stream connected (ENet), START A and START B sent");

    let started = Instant::now();
    let mut round_trip_at = None;
    let mut ticker = tokio::time::interval(Duration::from_millis(50));
    loop {
        tokio::select! {
            event = control.next_event() => match event {
                Some(ControlEvent::Message { msg_type, payload }) => {
                    println!("control message {msg_type:#06x} ({} bytes)", payload.len());
                }
                Some(ControlEvent::Terminated(reason)) => return Err(format!("the Host ended the Stream: {reason:?}")),
                Some(ControlEvent::Lost { stalled }) => return Err(format!("the Host dropped the Stream after a {stalled:?} stall")),
                Some(ControlEvent::Disconnected) | None => return Err("the control stream disconnected".into()),
            },
            _ = ticker.tick() => {
                let stats = control.stats();
                match round_trip_at {
                    // The estimate leaves its starting value at the first acknowledgement from the Host (of
                    // the connect, START A/B or an ENet ping). Should a sample land on exactly 500 ms, a
                    // peer still connected after two ENet ping intervals has had its pings acknowledged.
                    None if stats.round_trip_time != ENET_DEFAULT_RTT || started.elapsed() >= ENET_PINGS_SEEN => {
                        println!(
                            "first ENet round trip (acknowledged by the Host) after {:?}: rtt={:?} variance={:?}",
                            started.elapsed(), stats.round_trip_time, stats.round_trip_time_variance
                        );
                        round_trip_at = Some(Instant::now());
                    }
                    Some(at) if at.elapsed() >= HOLD => {
                        println!(
                            "control stream still up: rtt={:?} loss={}/65536",
                            stats.round_trip_time, stats.packet_loss
                        );
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
    control.disconnect();
    println!("control stream disconnected");
    Ok(())
}

async fn run(args: &[String]) -> Result<(), String> {
    let [host, port, dir, rest @ ..] = args else {
        return Err("usage: stream_live <host> <http-port> <pairing-dir> [<PIN>]".into());
    };
    let port: u16 = port.parse().map_err(|_| "bad port")?;
    let ip = resolve(host, port).await?;
    let client = pinned_client(host, port, Path::new(dir), rest.first()).await?;

    let info = client.server_info().await.map_err(|e| e.to_string())?;
    if !info.paired {
        return Err("HTTPS serverinfo does not show PairStatus 1: pair again (delete host-cert.der)".into());
    }
    let apps = client.app_list().await.map_err(|e| e.to_string())?;
    let app = apps
        .iter()
        .find(|a| a.title == "Desktop")
        .or_else(|| apps.first())
        .ok_or("the Host lists no app")?;
    println!("launching {:?} (id {})", app.title, app.id);

    let mut key = [0u8; 16];
    OsRng.fill_bytes(&mut key);
    let key = AesKey::from_bytes(key);
    let key_id = OsRng.next_u32() as i32;
    let mut request = LaunchRequest::new(app.id, WIDTH, HEIGHT, FPS, key.clone(), key_id);
    request.app_uuid = app.uuid.clone();
    let reply = client.launch(&request).await.map_err(|e| format!("launch: {e}"))?;
    println!("launched: session URL scheme {}", reply.session_url.split("://").next().unwrap_or("?"));

    let result = stream(ip, &reply.session_url, &key).await;

    // Sunshine answers /cancel only once its sessions have ended. With no video or audio UDP pings sent (this
    // check sends none), the session ends at the Host's initial ping timeout, about 10 s after it started,
    // which is longer than the client's request timeout: ask again until the Host answers.
    let mut cancelled = false;
    for attempt in 1..=CANCEL_TRIES {
        match client.cancel().await {
            Ok(true) => {
                println!("cancel: the Host ended the session");
                cancelled = true;
                break;
            }
            Ok(false) => {
                println!("cancel: the Host says it did not end a session");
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
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    #[allow(deprecated)] // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(()) => {
            println!("stream_live: OK");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("stream_live: {e}");
            ExitCode::FAILURE
        }
    }
}
