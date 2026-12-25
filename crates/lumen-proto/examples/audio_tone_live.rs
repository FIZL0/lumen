//! Live check: the Stream's decoded audio carries the real sound the Host plays, not just packets.
//!
//! The Host plays a steady sine tone (the script `scripts/test-host/audio-tone-live.sh` loads PulseAudio's
//! `module-sine` into the Test host once its Stream sink exists). This example pairs, launches the Desktop app,
//! receives the Stream's audio, decodes it with lumen-audio's Opus decoder, and looks at the decoded samples in
//! 100 ms windows: how loud each channel is, and how much of that loudness sits at the tone's frequency.
//!
//! Not a test: run it against the Test host (docs/test-host.md), never a person's own Host.
//!
//! ```text
//! cargo run -p lumen-proto --example audio_tone_live -- <host> <http-port> <pairing-dir> <tone-hz> [<PIN>]
//! ```
//!
//! It passes when [`TONE_WINDOWS`] windows in a row hold the tone on both channels: louder than
//! [`MIN_TONE_DBFS`], and at least [`MIN_TONE_SHARE`] of each window's energy at `<tone-hz>`. It fails when that
//! has not happened within [`TONE_TIMEOUT`] of the first audio packet. No PIN, Stream key or certificate is
//! printed.

use std::net::IpAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use lumen_crypto::{AesKey, ClientIdentity};
use lumen_proto::audio::{AudioEvent, AudioKey, receive_audio};
use lumen_proto::control::{ControlConfig, ControlEvent, ControlStream};
use lumen_proto::http::{HostError, LaunchReply, LaunchRequest};
use lumen_proto::rtsp::{EncryptionFlags, StreamConfig, VideoCodec, setup_stream};
use lumen_proto::video::{VideoConfig, receive_video_with_key};
use lumen_proto::{HostClient, UniqueId, pair};
use rand_core::{OsRng, RngCore};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

const DEVICE: &str = "lumen-live-check";
const HOST_CERT_FILE: &str = "host-cert.der";
const CANCEL_TRIES: u32 = 4;
/// How long a launch right after a fresh Pairing keeps trying again on 403, and how far apart.
const FRESH_LAUNCH_WAIT: Duration = Duration::from_secs(10);
const FRESH_LAUNCH_RETRY: Duration = Duration::from_secs(1);

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const FPS: u32 = 30;
const BITRATE_KBPS: u32 = 5_000;
/// Samples per channel in one 5 ms Opus packet (`StreamConfig::new` asks for 5 ms packets).
const AUDIO_FRAME_SAMPLES: u32 = 240;
/// The Stream's audio sample rate.
const SAMPLE_RATE: u32 = 48_000;
/// One analysis window: 100 ms per channel. A whole number of cycles for any tone in whole tens of Hz.
const WINDOW: usize = (SAMPLE_RATE / 10) as usize;

/// Windows in a row (1 s) that must hold the tone.
const TONE_WINDOWS: u32 = 10;
/// A window is loud when its RMS is above this, per channel.
const MIN_TONE_DBFS: f64 = -40.0;
/// Share of a window's energy that must sit at the tone's frequency (1.0 for a pure tone).
const MIN_TONE_SHARE: f64 = 0.9;
/// Below this a window counts as silence in the report.
const SILENT_DBFS: f64 = -60.0;
/// How long after the first audio packet the tone may take to show up.
const TONE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long to wait for the first audio packet.
const FIRST_AUDIO_TIMEOUT: Duration = Duration::from_secs(20);

/// What one channel of one window holds.
#[derive(Clone, Copy, Debug)]
struct ChannelLevel {
    /// RMS in dBFS (full scale = 1.0).
    dbfs: f64,
    /// Share of the energy at the tone's frequency, 0.0 to 1.0.
    tone_share: f64,
}

/// Loudness and tone share of one channel of `samples` (one channel, `WINDOW` long).
fn channel_level(samples: &[f32], tone_hz: f64) -> ChannelLevel {
    let n = samples.len() as f64;
    let energy: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    let rms = (energy / n).sqrt();
    let dbfs = if rms > 0.0 {
        20.0 * rms.log10()
    } else {
        f64::NEG_INFINITY
    };
    // Goertzel at the tone's frequency. For a sine of amplitude A on a whole number of cycles, |X|^2 = (A n / 2)^2
    // and the energy is A^2 n / 2, so |X|^2 / (energy n / 2) is 1.0 for a pure tone and near 0 for anything else.
    let w = 2.0 * std::f64::consts::PI * tone_hz / f64::from(SAMPLE_RATE);
    let coeff = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &x in samples {
        let s0 = f64::from(x) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    let tone_share = if energy > 0.0 {
        (power / (energy * n / 2.0)).min(1.0)
    } else {
        0.0
    };
    ChannelLevel { dbfs, tone_share }
}

/// Splits interleaved stereo into left and right, then measures each.
fn window_levels(interleaved: &[f32], tone_hz: f64) -> [ChannelLevel; 2] {
    let left: Vec<f32> = interleaved.iter().step_by(2).copied().collect();
    let right: Vec<f32> = interleaved.iter().skip(1).step_by(2).copied().collect();
    [
        channel_level(&left, tone_hz),
        channel_level(&right, tone_hz),
    ]
}

fn holds_tone(levels: &[ChannelLevel; 2]) -> bool {
    levels
        .iter()
        .all(|l| l.dbfs > MIN_TONE_DBFS && l.tone_share >= MIN_TONE_SHARE)
}

/// What the windows so far showed.
#[derive(Default)]
struct ToneReport {
    windows: u32,
    silent: u32,
    /// Loud windows without the tone (other sound, or the tone too distorted).
    loud_other: u32,
    tone: u32,
    /// Tone windows in a row, now.
    run: u32,
    /// The tone run's first window, kept to print.
    first_tone: Option<[ChannelLevel; 2]>,
    /// The quietest tone share and level seen in the passing run.
    weakest: Option<[ChannelLevel; 2]>,
}

impl ToneReport {
    fn add(&mut self, levels: [ChannelLevel; 2]) {
        self.windows += 1;
        if holds_tone(&levels) {
            self.tone += 1;
            self.run += 1;
            if self.run == 1 {
                self.first_tone = Some(levels);
                self.weakest = Some(levels);
            } else if let Some(weakest) = &mut self.weakest {
                for (w, l) in weakest.iter_mut().zip(levels) {
                    w.dbfs = w.dbfs.min(l.dbfs);
                    w.tone_share = w.tone_share.min(l.tone_share);
                }
            }
        } else {
            self.run = 0;
            if levels.iter().all(|l| l.dbfs < SILENT_DBFS) {
                self.silent += 1;
            } else {
                self.loud_other += 1;
            }
        }
    }

    fn passed(&self) -> bool {
        self.run >= TONE_WINDOWS
    }

    fn line(&self) -> String {
        format!(
            "{} windows of 100 ms: {} silent, {} with the tone, {} with other sound",
            self.windows, self.silent, self.tone, self.loud_other
        )
    }
}

fn describe(levels: &[ChannelLevel; 2]) -> String {
    format!(
        "left {:.1} dBFS, {:.3} at the tone; right {:.1} dBFS, {:.3} at the tone",
        levels[0].dbfs, levels[0].tone_share, levels[1].dbfs, levels[1].tone_share
    )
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
/// The flag is true when this call paired.
async fn pinned_client(
    host: &str,
    port: u16,
    dir: &Path,
    pin: Option<&String>,
) -> Result<(HostClient, bool), String> {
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
        println!(
            "serverinfo (HTTP): {} {:?}",
            info.hostname, info.app_version
        );
        return unpaired
            .pinned(&identity, &host_cert, info.https_port)
            .map(|c| (c, false))
            .map_err(|e| e.to_string());
    }
    let Some(pin) = pin else {
        return Err(format!(
            "no saved Pairing in {}: give a PIN to pair first",
            dir.display()
        ));
    };
    let identity = ClientIdentity::load_or_generate(dir).map_err(|e| e.to_string())?;
    println!("pairing ...");
    let paired = pair(&unpaired, &identity, pin, DEVICE)
        .await
        .map_err(|e| e.to_string())?;
    lumen_crypto::private_file::write_private(&cert_path, &paired.host_cert_der)
        .map_err(|e| format!("save {HOST_CERT_FILE}: {e}"))?;
    println!("paired; Host certificate saved");
    Ok((paired.client, true))
}

/// `/launch`; right after a fresh Pairing, a 403 is tried again every [`FRESH_LAUNCH_RETRY`] up to
/// [`FRESH_LAUNCH_WAIT`]. Apollo gives a newly paired Client only view and list, and the launch can come before
/// `scripts/apollo-host/pin.sh` has granted it every permission.
async fn launch(
    client: &HostClient,
    request: &LaunchRequest,
    fresh_pairing: bool,
) -> Result<LaunchReply, String> {
    let deadline = Instant::now() + FRESH_LAUNCH_WAIT;
    loop {
        match client.launch(request).await {
            Err(e) if fresh_pairing && is_forbidden(&e) && Instant::now() < deadline => {
                println!(
                    "launch: 403 right after pairing, the permission grant may not be in yet; trying again"
                );
                tokio::time::sleep(FRESH_LAUNCH_RETRY).await;
            }
            other => return other.map_err(|e| format!("launch: {e}")),
        }
    }
}

fn is_forbidden(e: &HostError) -> bool {
    matches!(
        e,
        HostError::Status { code: 403, .. } | HostError::Http(403)
    )
}

async fn connected_udp(ip: IpAddr, port: u16) -> Result<UdpSocket, String> {
    let bind = if ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let socket = UdpSocket::bind(bind)
        .await
        .map_err(|e| format!("bind UDP: {e}"))?;
    socket
        .connect((ip, port))
        .await
        .map_err(|e| format!("connect UDP to port {port}: {e}"))?;
    Ok(socket)
}

/// RTSP, the control stream and video (received, not decoded: the Host expects a Client that takes it), then the
/// audio, decoded and measured until the tone holds or time runs out.
async fn stream_and_listen(
    ip: IpAddr,
    session_url: &str,
    key: &AesKey,
    key_id: i32,
    tone_hz: f64,
) -> Result<(), String> {
    let config = StreamConfig::new(WIDTH, HEIGHT, FPS, BITRATE_KBPS, VideoCodec::H264);
    let setup = setup_stream(ip, session_url, key, &config)
        .await
        .map_err(|e| format!("RTSP: {e}"))?;
    println!(
        "RTSP done: video={} audio={} control={} encryption={:#x}",
        setup.video_port, setup.audio_port, setup.control_port, setup.encryption.0
    );
    let control = ControlConfig {
        addr: (ip, setup.control_port).into(),
        connect_data: setup.control_connect_data.unwrap_or(0),
        key: key.clone(),
    };
    let mut control = ControlStream::connect(control)
        .await
        .map_err(|e| format!("control stream: {e}"))?;
    println!("control stream connected");

    let result = listen(&mut control, ip, &setup, key, key_id, tone_hz).await;
    control.disconnect();
    result
}

async fn listen(
    control: &mut ControlStream,
    ip: IpAddr,
    setup: &lumen_proto::rtsp::StreamSetup,
    key: &AesKey,
    key_id: i32,
    tone_hz: f64,
) -> Result<(), String> {
    let mut opus = lumen_audio::OpusDecoder::new(
        lumen_audio::OpusConfig::stereo(AUDIO_FRAME_SAMPLES)
            .map_err(|e| format!("Opus config: {e}"))?,
    )
    .map_err(|e| format!("open the Opus decoder: {e}"))?;
    let video_socket = connected_udp(ip, setup.video_port).await?;
    let audio_socket = connected_udp(ip, setup.audio_port).await?;
    let (video_tx, mut video_rx) = mpsc::channel(256);
    let (audio_tx, mut audio_rx) = mpsc::channel(1024);
    let audio_key = setup
        .encryption
        .contains(EncryptionFlags::AUDIO)
        .then(|| AudioKey {
            key: key.clone(),
            key_id,
        });
    let receivers = [
        tokio::spawn(receive_video_with_key(
            video_socket,
            VideoConfig {
                packet_size: setup.packet_size as usize,
            },
            setup
                .encryption
                .contains(EncryptionFlags::VIDEO)
                .then(|| key.clone()),
            setup.video_ping_payload,
            video_tx,
        )),
        tokio::spawn(receive_audio(
            audio_socket,
            audio_key,
            setup.audio_ping_payload,
            audio_tx,
        )),
    ];

    let mut report = ToneReport::default();
    let mut pending: Vec<f32> = Vec::with_capacity(WINDOW * 4);
    let (mut packets, mut lost, mut errors, mut video_events) = (0u64, 0u64, 0u64, 0u64);
    let started = Instant::now();
    let mut first_audio: Option<Instant> = None;
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let result = loop {
        tokio::select! {
            Some(_) = video_rx.recv() => video_events += 1,
            event = audio_rx.recv() => {
                let Some(event) = event else { break Err("the audio receiver ended".into()) };
                let samples = match event {
                    AudioEvent::Frame(frame) => match opus.decode(&frame.data) {
                        Ok(s) => { packets += 1; s }
                        Err(e) => { errors += 1; eprintln!("audio packet {}: {e}", frame.sequence); continue }
                    },
                    AudioEvent::Lost { .. } => {
                        lost += 1;
                        match opus.conceal() { Ok(s) => s, Err(_) => continue }
                    }
                };
                if first_audio.is_none() && packets > 0 {
                    first_audio = Some(Instant::now());
                    println!("first audio packet after {:?}", started.elapsed());
                }
                pending.extend_from_slice(samples);
                while pending.len() >= WINDOW * 2 {
                    let levels = window_levels(&pending[..WINDOW * 2], tone_hz);
                    pending.drain(..WINDOW * 2);
                    let was_run = report.run;
                    report.add(levels);
                    if report.run == 1 && was_run == 0 {
                        println!("tone heard: {}", describe(&levels));
                    }
                    if report.passed() {
                        break;
                    }
                }
                if report.passed() {
                    break Ok(());
                }
            }
            _ = tick.tick() => {
                if let Some(t) = first_audio {
                    if t.elapsed() > TONE_TIMEOUT {
                        break Err(format!("no {TONE_WINDOWS} windows in a row held the {tone_hz} Hz tone within {TONE_TIMEOUT:?}"));
                    }
                } else if started.elapsed() > FIRST_AUDIO_TIMEOUT {
                    break Err(format!("no audio packet within {FIRST_AUDIO_TIMEOUT:?}"));
                }
            }
            event = control.next_event() => match event {
                Some(ControlEvent::Message { .. }) => {}
                Some(ControlEvent::Terminated(reason)) => break Err(format!("the Host ended the Stream: {reason:?}")),
                Some(ControlEvent::Lost { stalled }) => break Err(format!("the Host dropped the Stream after a {stalled:?} stall")),
                Some(ControlEvent::Disconnected) | None => break Err("the control stream disconnected".into()),
            },
        }
    };
    for r in &receivers {
        r.abort();
    }
    println!(
        "audio: {packets} Opus packets decoded, {lost} lost, {errors} errors; video: {video_events} events received"
    );
    println!("{}", report.line());
    if let Some(weakest) = report.weakest.as_ref().filter(|_| report.passed()) {
        println!("weakest window in the passing run: {}", describe(weakest));
    }
    if result.is_ok() && errors > 0 {
        return Err(format!("{errors} Opus packets failed to decode"));
    }
    result
}

async fn run(args: &[String]) -> Result<(), String> {
    let [host, port, dir, tone, rest @ ..] = args else {
        return Err(
            "usage: audio_tone_live <host> <http-port> <pairing-dir> <tone-hz> [<PIN>]".into(),
        );
    };
    let port: u16 = port.parse().map_err(|_| "bad port")?;
    let tone_hz: f64 = tone.parse().map_err(|_| "bad tone frequency")?;
    if !(20.0..=20_000.0).contains(&tone_hz) || tone_hz % 10.0 != 0.0 {
        return Err("the tone must be whole tens of Hz between 20 and 20000".into());
    }
    let ip = resolve(host, port).await?;
    let (client, fresh_pairing) = pinned_client(host, port, Path::new(dir), rest.first()).await?;
    let info = client.server_info().await.map_err(|e| e.to_string())?;
    if !info.paired {
        return Err(
            "HTTPS serverinfo does not show PairStatus 1: pair again (delete host-cert.der)".into(),
        );
    }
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
    let reply = launch(&client, &request, fresh_pairing).await?;
    println!(
        "launched {:?}; listening for a {tone_hz} Hz tone",
        app.title
    );

    let result = stream_and_listen(ip, &reply.session_url, &key, key_id, tone_hz).await;

    // As in stream_live: the Host may answer /cancel only once the session has ended.
    for attempt in 1..=CANCEL_TRIES {
        match client.cancel().await {
            Ok(_) => {
                println!("cancel: answered");
                break;
            }
            Err(e) => println!("cancel try {attempt} of {CANCEL_TRIES}: {e}"),
        }
    }
    result
}

#[tokio::main]
async fn main() -> ExitCode {
    #[allow(deprecated)]
    // ring lacks post-quantum key exchange; the pinned Host TLS does not need it
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args).await {
        Ok(()) => {
            println!("audio_tone_live: OK");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("audio_tone_live: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo_sine(hz: f64, amplitude: f32) -> Vec<f32> {
        (0..WINDOW)
            .flat_map(|i| {
                let s = amplitude
                    * (2.0 * std::f64::consts::PI * hz * i as f64 / f64::from(SAMPLE_RATE)).sin()
                        as f32;
                [s, s]
            })
            .collect()
    }

    #[test]
    fn a_pure_tone_is_heard() {
        let levels = window_levels(&stereo_sine(1000.0, 0.05), 1000.0);
        assert!(holds_tone(&levels), "{levels:?}");
        assert!((levels[0].dbfs - 20.0 * (0.05f64 / 2f64.sqrt()).log10()).abs() < 0.1);
        assert!(levels[0].tone_share > 0.99);
    }

    #[test]
    fn another_tone_or_silence_is_not() {
        assert!(!holds_tone(&window_levels(
            &stereo_sine(1300.0, 0.05),
            1000.0
        )));
        assert!(!holds_tone(&window_levels(
            &stereo_sine(1000.0, 0.001),
            1000.0
        )));
        let silence = vec![0.0f32; WINDOW * 2];
        let levels = window_levels(&silence, 1000.0);
        assert!(!holds_tone(&levels));
        assert!(levels[0].dbfs < SILENT_DBFS);
    }

    #[test]
    fn noise_is_not_a_tone() {
        // A cheap deterministic noise: an LCG.
        let mut x = 12345u32;
        let noise: Vec<f32> = (0..WINDOW * 2)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            })
            .collect();
        let levels = window_levels(&noise, 1000.0);
        assert!(levels[0].dbfs > MIN_TONE_DBFS);
        assert!(levels[0].tone_share < 0.05, "{levels:?}");
    }

    #[test]
    fn one_channel_silent_fails() {
        let mut one_sided = stereo_sine(1000.0, 0.05);
        for s in one_sided.iter_mut().skip(1).step_by(2) {
            *s = 0.0;
        }
        assert!(!holds_tone(&window_levels(&one_sided, 1000.0)));
    }

    #[test]
    fn the_report_needs_a_run() {
        let tone = window_levels(&stereo_sine(1000.0, 0.05), 1000.0);
        let silence = window_levels(&vec![0.0; WINDOW * 2], 1000.0);
        let mut r = ToneReport::default();
        for _ in 0..TONE_WINDOWS - 1 {
            r.add(tone);
        }
        r.add(silence);
        assert!(!r.passed());
        for _ in 0..TONE_WINDOWS {
            r.add(tone);
        }
        assert!(r.passed());
        assert_eq!(
            (r.windows, r.silent, r.tone),
            (2 * TONE_WINDOWS, 1, 2 * TONE_WINDOWS - 1)
        );
    }
}
