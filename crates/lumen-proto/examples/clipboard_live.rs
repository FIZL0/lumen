//! Live check: Apollo's clipboard (`HostClient::clipboard_text` and `set_clipboard_text`) against a real Apollo
//! Host, with and without a running Stream of this Client.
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
//! 3. clipboard set to a fresh text, then clipboard get: it must read back the same text.
//! 4. `/cancel`, then clipboard get again: refused with 403 once more.
//!
//! No PIN, Stream key or certificate is printed.

use std::net::IpAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream};
use lumen_proto::http::{ClipboardRefusal, HostError, LaunchRequest};
use lumen_proto::rtsp::{StreamConfig, VideoCodec, setup_stream};
use lumen_proto::{HostClient, UniqueId, pair};
use rand_core::{OsRng, RngCore};

const DEVICE: &str = "lumen-live-check";
const HOST_CERT_FILE: &str = "host-cert.der";
/// Time for the Host to register the Stream once the control stream is up.
const SETTLE: Duration = Duration::from_millis(500);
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
        println!("serverinfo (HTTP): {} {:?}", info.hostname, info.app_version);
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

/// RTSP, the control stream, then clipboard set and get while the Stream runs.
async fn stream_and_clipboard(client: &HostClient, ip: IpAddr, session_url: &str, key: &AesKey) -> Result<(), String> {
    let config = StreamConfig::new(WIDTH, HEIGHT, FPS, BITRATE_KBPS, VideoCodec::H264);
    let setup = setup_stream(ip, session_url, key, &config).await.map_err(|e| format!("RTSP: {e}"))?;
    println!("RTSP done: control={} encryption={:#x}", setup.control_port, setup.encryption.0);
    let control = ControlConfig {
        addr: (ip, setup.control_port).into(),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    };
    let mut control = ControlStream::connect(control).await.map_err(|e| format!("control stream: {e}"))?;
    println!("control stream connected");
    wait_watching(&mut control, SETTLE).await?;

    // ASCII, two- and three-byte UTF-8, a newline, and a per-run nonce so a stale clipboard cannot pass.
    let text = format!("lumen clipboard héllo ✓\nrun {:08x}", OsRng.next_u32());
    client.set_clipboard_text(&text).await.map_err(|e| format!("clipboard set during the Stream: {e}"))?;
    println!("clipboard set during the Stream: accepted ({} bytes): {text:?}", text.len());
    wait_watching(&mut control, SETTLE).await?;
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
    let stats = control.stats();
    println!("control stream still up: rtt={:?}", stats.round_trip_time);
    control.disconnect();
    Ok(())
}

/// Wait `time`, failing at once if the Host ends the Stream.
async fn wait_watching(control: &mut ControlStream, time: Duration) -> Result<(), String> {
    let deadline = tokio::time::sleep(time);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => return Ok(()),
            event = control.next_event() => match event {
                Some(ControlEvent::Message { msg_type, payload }) => {
                    println!("control message {msg_type:#06x} ({} bytes)", payload.len());
                }
                Some(ControlEvent::Terminated(reason)) => return Err(format!("the Host ended the Stream: {reason:?}")),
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
    let client = pinned_client(host, port, Path::new(dir), rest.first()).await?;
    let info = client.server_info().await.map_err(|e| e.to_string())?;
    if !info.paired {
        return Err("HTTPS serverinfo does not show PairStatus 1: pair again (delete host-cert.der)".into());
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
    let reply = client.launch(&request).await.map_err(|e| format!("launch: {e}"))?;
    println!("launched {:?}", app.title);

    let result = stream_and_clipboard(&client, ip, &reply.session_url, &key).await;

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
