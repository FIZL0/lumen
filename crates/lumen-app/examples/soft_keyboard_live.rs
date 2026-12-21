//! Live check: type text through the phone Soft keyboard's path (`MobileKeys::commit_text`) into lumen's
//! virtual test host, so a person (or a screenshot of the Host's display) can see what the Host typed.
//!
//! Not a test: run it against lumen's virtual test host only (docs/test-host.md), never a person's own Host.
//!
//! ```text
//! TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh
//! cargo run -p lumen-app --example soft_keyboard_live -- 127.0.0.1 57989 <pairing-dir> "<text>" [<PIN>]
//! ```
//!
//! `<pairing-dir>` is the folder `input_live` and `stream_live` use (Client identity and `host-cert.der`). With
//! no saved Pairing, give a PIN and run `scripts/test-host/pin.sh <PIN> lumen-live-check` beside it. Each
//! packet goes out on its own, a little apart, as a phone sends them. No PIN, Stream key or certificate is
//! printed.
//!
//! With `LUMEN_LIVE_PASTE=1` the text goes through Paste as typing (`clipboard::paste_as_typing`) instead, all
//! packets at once, as the app sends them.

use std::net::IpAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use lumen_app::clipboard::{Clipboard, paste_as_typing};
use lumen_app::keymap::HostKeyboard;
use lumen_app::mobile_keys::MobileKeys;
use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream};
use lumen_proto::http::LaunchRequest;
use lumen_proto::rtsp::{StreamConfig, VideoCodec, setup_stream};
use lumen_proto::{HostClient, UniqueId, pair};
use rand_core::{OsRng, RngCore};

const DEVICE: &str = "lumen-live-check";
const HOST_CERT_FILE: &str = "host-cert.der";
const GAP: Duration = Duration::from_millis(30);
const SETTLE: Duration = Duration::from_millis(800);
/// How long a paste gets to reach the Host before the Stream ends.
const PASTE_SETTLE: Duration = Duration::from_secs(5);
const CANCEL_TRIES: u32 = 4;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FPS: u32 = 30;
const BITRATE_KBPS: u32 = 5_000;

/// A clipboard holding the text to paste.
struct TextToPaste(String);

impl Clipboard for TextToPaste {
    fn text(&mut self) -> Option<String> {
        Some(self.0.clone())
    }

    fn set_text(&mut self, _text: &str) {}
}

async fn resolve(host: &str, port: u16) -> Result<IpAddr, String> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse() {
        return Ok(ip);
    }
    let mut addrs = tokio::net::lookup_host((bare, port))
        .await
        .map_err(|e| format!("resolve {host}: {e}"))?;
    addrs
        .next()
        .map(|a| a.ip())
        .ok_or_else(|| format!("resolve {host}: no address"))
}

/// A Client pinned to the Host: from the saved Pairing in `dir`, or by pairing with `pin` and saving it.
async fn pinned_client(
    host: &str,
    port: u16,
    dir: &Path,
    pin: Option<&String>,
) -> Result<HostClient, String> {
    let cert_path = dir.join(HOST_CERT_FILE);
    let unpaired = HostClient::new(host, port, UniqueId::random()).map_err(|e| e.to_string())?;
    if cert_path.exists() {
        let identity = ClientIdentity::load(dir).map_err(|e| format!("load identity: {e}"))?;
        let host_cert =
            std::fs::read(&cert_path).map_err(|e| format!("read {HOST_CERT_FILE}: {e}"))?;
        let info = unpaired
            .server_info_http()
            .await
            .map_err(|e| e.to_string())?;
        return unpaired
            .pinned(&identity, &host_cert, info.https_port)
            .map_err(|e| e.to_string());
    }
    let Some(pin) = pin else {
        return Err(format!(
            "no saved Pairing in {}: give a PIN to pair first",
            dir.display()
        ));
    };
    let identity = ClientIdentity::load_or_generate(dir).map_err(|e| e.to_string())?;
    let paired = pair(&unpaired, &identity, pin, DEVICE)
        .await
        .map_err(|e| e.to_string())?;
    lumen_crypto::private_file::write_private(&cert_path, &paired.host_cert_der)
        .map_err(|e| format!("save {HOST_CERT_FILE}: {e}"))?;
    println!("paired; Host certificate saved");
    Ok(paired.client)
}

/// RTSP, the control stream, then `text` as the Soft keyboard commits it, followed by Enter.
async fn stream(ip: IpAddr, session_url: &str, key: &AesKey, text: &str) -> Result<(), String> {
    let config = StreamConfig::new(WIDTH, HEIGHT, FPS, BITRATE_KBPS, VideoCodec::H264);
    let setup = setup_stream(ip, session_url, key, &config)
        .await
        .map_err(|e| format!("RTSP: {e}"))?;
    let control = ControlConfig {
        addr: (ip, setup.control_port).into(),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    };
    let mut control = ControlStream::connect(control)
        .await
        .map_err(|e| format!("control stream: {e}"))?;
    println!("control stream connected");
    // Let the Host's input side settle before the first key.
    wait_watching(&mut control, SETTLE).await?;

    let mut keys = MobileKeys::new();
    let mut kb = HostKeyboard::default();
    keys.set_soft_keyboard(true);
    let paste = std::env::var_os("LUMEN_LIVE_PASTE").is_some();
    let mut packets = if paste {
        paste_as_typing(&mut TextToPaste(text.into()), &mut kb).map_err(|e| e.to_string())?
    } else {
        keys.commit_text(text, &mut kb)
    };
    packets.extend(keys.commit_text("\n", &mut kb));
    println!("sending {} packets for {text:?} and Enter", packets.len());
    for packet in packets {
        control
            .send_input(packet.channel, packet.bytes, packet.reliable)
            .map_err(|e| format!("send: {e}"))?;
        if !paste {
            wait_watching(&mut control, GAP).await?;
        }
    }
    wait_watching(&mut control, if paste { PASTE_SETTLE } else { SETTLE }).await?;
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
                Some(ControlEvent::Message { .. }) => {}
                Some(ControlEvent::Terminated(reason)) => return Err(format!("the Host ended the Stream: {reason:?}")),
                Some(ControlEvent::Lost { stalled }) => return Err(format!("the Host dropped the Stream after a {stalled:?} stall")),
                Some(ControlEvent::Disconnected) | None => return Err("the control stream disconnected".into()),
            },
        }
    }
}

async fn run(args: &[String]) -> Result<(), String> {
    let [host, port, dir, text, rest @ ..] = args else {
        return Err(
            "usage: soft_keyboard_live <host> <http-port> <pairing-dir> <text> [<PIN>]".into(),
        );
    };
    let port: u16 = port.parse().map_err(|_| "bad port")?;
    let ip = resolve(host, port).await?;
    let client = pinned_client(host, port, Path::new(dir), rest.first()).await?;
    let apps = client.app_list().await.map_err(|e| e.to_string())?;
    let app = apps
        .iter()
        .find(|a| a.title == "Desktop")
        .or_else(|| apps.first())
        .ok_or("the Host lists no app")?;

    let mut key = [0u8; 16];
    OsRng.fill_bytes(&mut key);
    let key = AesKey::from_bytes(key);
    let key_id = OsRng.next_u32() as i32;
    let mut request = LaunchRequest::new(app.id, WIDTH, HEIGHT, FPS, key.clone(), key_id);
    request.app_uuid = app.uuid.clone();
    let reply = client
        .launch(&request)
        .await
        .map_err(|e| format!("launch: {e}"))?;
    println!("launched {:?}", app.title);

    let result = stream(ip, &reply.session_url, &key, text).await;
    for attempt in 1..=CANCEL_TRIES {
        match client.cancel().await {
            Ok(_) => break,
            Err(e) => println!("cancel try {attempt} of {CANCEL_TRIES}: {e}"),
        }
    }
    result
}

#[tokio::main]
async fn main() -> ExitCode {
    #[cfg(not(target_os = "ios"))]
    #[allow(deprecated)]
    // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(()) => {
            println!("soft_keyboard_live: OK");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("soft_keyboard_live: {e}");
            ExitCode::FAILURE
        }
    }
}
