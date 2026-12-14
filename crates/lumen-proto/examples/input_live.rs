//! Live check: send one of each input packet kind (crates/lumen-proto/src/input.rs) to a real Host over the
//! ENet control stream, so the Host's log shows whether it decrypted, validated and decoded each one.
//!
//! Not a test: run it against lumen's virtual test host only (docs/test-host.md), never a person's own Host.
//! `scripts/test-host/input-live.sh` runs it and reads the test host's log; see that script for the verdict.
//!
//! ```text
//! TEST_HOST_LOG_LEVEL=debug scripts/test-host/up.sh
//! cargo run -p lumen-proto --example input_live -- 127.0.0.1 57989 <pairing-dir> [<PIN>]
//! ```
//!
//! `<pairing-dir>` is the same folder `stream_live` uses (Client identity and `host-cert.der`). With no saved
//! Pairing, give a PIN and run `scripts/test-host/pin.sh <PIN> lumen-live-check` beside it.
//!
//! Each packet goes out on its own, 150 ms apart, so the Host does not batch two of a kind into one. For
//! each packet the example prints a `sent:` line with the values the Host should log for it. No PIN, Stream
//! key or certificate is printed.

use std::net::IpAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream};
use lumen_proto::http::LaunchRequest;
use lumen_proto::input::{
    InputPacket, Key, Modifiers, MouseButton, PenButtons, PenEncoder, PenEvent, PenTool, TILT_UNKNOWN, TouchEvent,
    TouchPhase, WHEEL_DELTA, horizontal_scroll_packet, key_packet, mouse_button_packet, mouse_motion_packets,
    mouse_position_packet, scroll_packet, text_packets, touch_packet,
};
use lumen_proto::rtsp::{StreamConfig, VideoCodec, setup_stream};
use lumen_proto::{HostClient, UniqueId, pair};
use rand_core::{OsRng, RngCore};

const DEVICE: &str = "lumen-live-check";
const HOST_CERT_FILE: &str = "host-cert.der";
/// Gap between packets, so the Host's input queue never holds two of a kind at once (it would batch them).
const GAP: Duration = Duration::from_millis(150);
/// Time for the last packets to be acknowledged and handled before disconnecting.
const SETTLE: Duration = Duration::from_millis(500);
const CANCEL_TRIES: u32 = 4;

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FPS: u32 = 30;
const BITRATE_KBPS: u32 = 5_000;

/// The text packet: ASCII, two-byte and three-byte UTF-8, under one 32-byte chunk.
const TEXT: &str = "lumen héllo ✓";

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

/// The packets to send, each with what the Host should log for it (Sunshine's `--begin ... packet--` names).
fn script() -> Vec<(InputPacket, String)> {
    let mut out = Vec::new();
    let mut add = |p: InputPacket, what: String| out.push((p, what));

    // Keyboard: a plain letter with Shift held, then an extended key (Right Ctrl) on its own.
    add(key_packet(Key::A, true, Modifiers::SHIFT), "keyboard down keyCode 0x8041 modifiers 0x01".into());
    add(key_packet(Key::A, false, Modifiers::SHIFT), "keyboard up keyCode 0x8041 modifiers 0x01".into());
    add(key_packet(Key::RightCtrl, true, Modifiers::CTRL), "keyboard down keyCode 0x80a3 modifiers 0x10".into());
    add(key_packet(Key::RightCtrl, false, Modifiers::NONE), "keyboard up keyCode 0x80a3 modifiers 0x10".into());

    for p in text_packets(TEXT) {
        add(p, format!("unicode text [{TEXT}]"));
    }

    add(
        mouse_position_packet(100, 200, WIDTH as i16, HEIGHT as i16),
        format!("absolute mouse move x 100 y 200 width {} height {}", WIDTH - 1, HEIGHT - 1),
    );
    for p in mouse_motion_packets(10, -5) {
        add(p, "relative mouse move deltaX 10 deltaY -5".into());
    }
    add(mouse_button_packet(MouseButton::Left, true), "mouse button down button 0x01".into());
    add(mouse_button_packet(MouseButton::Left, false), "mouse button up button 0x01".into());
    add(scroll_packet(WHEEL_DELTA), "mouse scroll scrollAmt1 120".into());
    add(scroll_packet(-30), "mouse scroll scrollAmt1 -30 (a quarter notch)".into());
    add(horizontal_scroll_packet(-WHEEL_DELTA), "mouse hscroll scrollAmount -120".into());

    let touch = |phase| TouchEvent {
        phase,
        pointer_id: 7,
        x: 0.25,
        y: 0.5,
        pressure_or_distance: 1.0,
        contact_area_major: 0.0,
        contact_area_minor: 0.0,
        rotation: lumen_proto::input::ROTATION_UNKNOWN,
    };
    add(touch_packet(&touch(TouchPhase::Down)), "touch eventType 0x01 pointerId 7 x 0.25 y 0.5".into());
    add(touch_packet(&touch(TouchPhase::Up)), "touch eventType 0x02 pointerId 7 x 0.25 y 0.5".into());

    let mut pen = PenEncoder::new();
    let pen_event = |phase, buttons| PenEvent {
        phase,
        tool: PenTool::Pen,
        buttons,
        x: 0.75,
        y: 0.25,
        pressure_or_distance: 0.5,
        contact_area_major: 0.0,
        contact_area_minor: 0.0,
        rotation: lumen_proto::input::ROTATION_UNKNOWN,
        tilt: TILT_UNKNOWN,
    };
    add(
        pen.packet(&pen_event(TouchPhase::Down, PenButtons::PRIMARY)),
        "pen eventType 0x01 toolType 0x01 penButtons 0x01 x 0.75 y 0.25 pressure 0.5".into(),
    );
    add(
        pen.packet(&pen_event(TouchPhase::Up, PenButtons::default())),
        "pen eventType 0x02 toolType 0x01 penButtons 0x00 x 0.75 y 0.25 pressure 0.5".into(),
    );
    out
}

/// RTSP, the control stream, then every packet of [`script`].
async fn stream(ip: IpAddr, session_url: &str, key: &AesKey) -> Result<(), String> {
    let config = StreamConfig::new(WIDTH, HEIGHT, FPS, BITRATE_KBPS, VideoCodec::H264);
    let setup = setup_stream(ip, session_url, key, &config).await.map_err(|e| format!("RTSP: {e}"))?;
    println!(
        "RTSP done: control={} encryption={:#x} Host feature_flags={:#x}",
        setup.control_port, setup.encryption.0, setup.host.feature_flags
    );
    let control = ControlConfig {
        addr: (ip, setup.control_port).into(),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    };
    let mut control = ControlStream::connect(control).await.map_err(|e| format!("control stream: {e}"))?;
    println!("control stream connected");

    let packets = script();
    let total = packets.len();
    for (n, (packet, what)) in packets.into_iter().enumerate() {
        let reliable = if packet.reliable { "reliable" } else { "unreliable" };
        println!("sent: {}/{total} ch{} {reliable} {} bytes: {what}", n + 1, packet.channel, packet.bytes.len());
        control.send_input(packet.channel, packet.bytes, packet.reliable).map_err(|e| format!("send: {e}"))?;
        wait_watching(&mut control, GAP).await?;
    }
    wait_watching(&mut control, SETTLE).await?;
    let stats = control.stats();
    println!("control stream still up after {total} packets: rtt={:?} loss={}/65536", stats.round_trip_time, stats.packet_loss);
    control.disconnect();
    Ok(())
}

/// Wait `time`, failing at once if the Host ends the Stream (Sunshine stops a session on a bad input tag).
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
                Some(ControlEvent::Lost { stalled }) => return Err(format!("the Host dropped the Stream after a {stalled:?} stall")),
                Some(ControlEvent::Disconnected) | None => return Err("the control stream disconnected".into()),
            },
        }
    }
}

async fn run(args: &[String]) -> Result<(), String> {
    let [host, port, dir, rest @ ..] = args else {
        return Err("usage: input_live <host> <http-port> <pairing-dir> [<PIN>]".into());
    };
    let port: u16 = port.parse().map_err(|_| "bad port")?;
    let ip = resolve(host, port).await?;
    let client = pinned_client(host, port, Path::new(dir), rest.first()).await?;
    let info = client.server_info().await.map_err(|e| e.to_string())?;
    if !info.paired {
        return Err("HTTPS serverinfo does not show PairStatus 1: pair again (delete host-cert.der)".into());
    }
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

    let result = stream(ip, &reply.session_url, &key).await;

    // As in stream_live: Sunshine answers /cancel once the session has ended, which with no video or audio
    // pings takes until its initial ping timeout, longer than one request's timeout.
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
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    #[allow(deprecated)] // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(()) => {
            println!("input_live: OK");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("input_live: {e}");
            ExitCode::FAILURE
        }
    }
}
