//! The live check: connect to one Host, stream its Desktop for a few seconds without a window, and print the
//! frame rate and latency each second. `scripts/live-check.sh` runs it; a person runs that against their own
//! Host (never the test gate).
//!
//! It uses the app's own config dir (or `--config DIR`), so a Host paired in the app needs no pairing here. An
//! unpaired Host is paired first: the PIN is shown for the person to type on the Host, unless the environment
//! variable [`PIN_ENV`] holds one (then a script enters it on the Host, as `scripts/live-check.sh --test-host`
//! does, and it is never printed).
//!
//! With `--send-input` it moves the Host's pointer back and forth every 100 ms and prints the input round trip:
//! how long the Host takes to acknowledge a packet on the control stream, the path every input packet takes.
//! With `--save-frame FILE` it saves the last decoded frame as a PNG picture and fails when the picture is one
//! flat colour. With `--min-fps N` it fails when fewer frames a second were decoded.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_decode::CpuFrame;

use crate::config::{ConfigStore, SavedHost};
use crate::frame_times::FrameTimes;
use crate::hosts;
use crate::portrait::{self, Orientation, Strategy};
use crate::resolution::auto_bitrate_kbps;
use crate::session::{
    AfterStream, Session, SessionEvent, SessionSink, StreamRequest, StreamRestarts,
};
use crate::snapshot;
use crate::stats::StreamStats;

/// The environment variable that gives the pairing PIN, for a script that enters it on the Host itself.
pub const PIN_ENV: &str = "LUMEN_PAIR_PIN";

/// What the live check was asked to do.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveCheckArgs {
    pub address: String,
    pub seconds: u64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub config_dir: Option<std::path::PathBuf>,
    /// Portrait mode: ask for the turned size (or, on a Host that cannot turn its display, say the picture
    /// would be turned here).
    pub portrait: bool,
    /// Send pointer moves during the Stream and report the input round trip.
    pub send_input: bool,
    /// Save the last decoded frame here as a PNG picture; a blank picture fails the check.
    pub save_frame: Option<PathBuf>,
    /// Fail when the average decoded frame rate is below this.
    pub min_fps: Option<f64>,
    /// Receive the Stream's audio but play none of it here, whatever the settings say.
    pub no_audio: bool,
}

pub const USAGE: &str = "usage: lumen live-check <host[:port]> [--seconds N] [--size WIDTHxHEIGHT] [--fps N] [--config DIR] [--portrait] [--send-input] [--save-frame FILE.png] [--min-fps N] [--no-audio]";

impl LiveCheckArgs {
    /// Parses the arguments after `live-check`.
    pub fn parse(args: &[String]) -> Result<LiveCheckArgs, String> {
        let mut out = LiveCheckArgs {
            address: String::new(),
            seconds: 10,
            width: 1280,
            height: 720,
            fps: 60,
            config_dir: None,
            portrait: false,
            send_input: false,
            save_frame: None,
            min_fps: None,
            no_audio: false,
        };
        let mut it = args.iter();
        while let Some(arg) = it.next() {
            let mut value = |name: &str| {
                it.next()
                    .cloned()
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match arg.as_str() {
                "--seconds" => {
                    out.seconds = value("--seconds")?.parse().map_err(|_| "bad --seconds")?
                }
                "--fps" => out.fps = value("--fps")?.parse().map_err(|_| "bad --fps")?,
                "--size" => {
                    let v = value("--size")?;
                    let (w, h) = v.split_once('x').ok_or("bad --size: use WIDTHxHEIGHT")?;
                    out.width = w.parse().map_err(|_| "bad --size width")?;
                    out.height = h.parse().map_err(|_| "bad --size height")?;
                }
                "--config" => out.config_dir = Some(value("--config")?.into()),
                "--portrait" => out.portrait = true,
                "--send-input" => out.send_input = true,
                "--save-frame" => out.save_frame = Some(value("--save-frame")?.into()),
                "--no-audio" => out.no_audio = true,
                "--min-fps" => {
                    out.min_fps = Some(value("--min-fps")?.parse().map_err(|_| "bad --min-fps")?)
                }
                a if a.starts_with("--") => return Err(format!("unknown option {a}\n{USAGE}")),
                a if out.address.is_empty() => out.address = a.to_string(),
                a => return Err(format!("unexpected argument {a}\n{USAGE}")),
            }
        }
        if out.address.is_empty() {
            return Err(USAGE.to_string());
        }
        Ok(out)
    }
}

#[derive(Default)]
struct Counts {
    started: Option<String>,
    /// The decoder the Stream opened, before any frame.
    opened: Option<String>,
    /// The decoder that decoded the frames (it can fall back to software after the first frame).
    decoded_by: Option<&'static str>,
    frames: u64,
    seconds: Vec<StreamStats>,
    ended: Option<Result<(), String>>,
    /// The Host dropped the Stream while this computer was too busy (for this long), not yet started again.
    dropped: Option<Duration>,
    /// The Streams started again after such a drop.
    restarts: u32,
    /// The newest decoded frame (kept only for `--save-frame`).
    last_frame: Option<CpuFrame>,
    /// How many one-second windows had passed when input started.
    input_from_second: Option<usize>,
}

struct Sink {
    counts: Mutex<Counts>,
    notify: tokio::sync::Notify,
    keep_frame: bool,
}

impl SessionSink for Sink {
    fn event(&self, event: SessionEvent) {
        let mut c = self.counts.lock().unwrap();
        match event {
            SessionEvent::Started {
                width,
                height,
                codec,
                decoder,
                ..
            } => {
                let line = format!("streaming {width}x{height} {codec}, decoder {decoder}");
                println!("{line}");
                c.started = Some(line);
                c.opened = Some(decoder);
            }
            SessionEvent::Stats(s) => {
                println!(
                    "{:5.1} fps received, {:5.1} fps decoded, latency ~{} ms (rtt {} ms, host {:.1} ms, decode {:.1} ms), {} dropped",
                    s.received_fps(),
                    s.decoded_fps(),
                    s.latency().as_millis(),
                    s.rtt.as_millis(),
                    s.host_latency.as_secs_f64() * 1000.0,
                    s.decode_time.as_secs_f64() * 1000.0,
                    s.frames_dropped,
                );
                c.seconds.push(s);
            }
            SessionEvent::HostStopped => println!("the Host stopped; waiting for it to come back"),
            SessionEvent::Ended(r) => {
                c.ended = Some(r);
                self.notify.notify_one();
            }
            SessionEvent::Dropped { stalled } => {
                c.dropped = Some(stalled);
                self.notify.notify_one();
            }
        }
    }

    fn decoded_by(&self, decoder: &'static str) {
        self.counts.lock().unwrap().decoded_by = Some(decoder);
    }

    fn frame(&self, frame: CpuFrame, _times: FrameTimes) {
        let mut c = self.counts.lock().unwrap();
        c.frames += 1;
        if self.keep_frame {
            c.last_frame = Some(frame);
        }
    }
}

/// Runs the live check; `Ok` holds the summary line.
pub async fn run(args: LiveCheckArgs) -> Result<String, String> {
    let store = match &args.config_dir {
        Some(dir) => ConfigStore::at(dir),
        None => ConfigStore::platform().map_err(|e| e.to_string())?,
    };
    let mut config = store.load().map_err(|e| e.to_string())?;
    let (name, port) =
        lumen_proto::discover::parse_address(&args.address).map_err(|e| e.to_string())?;
    let joined = hosts::join_address(&name, port);

    // The saved Host at this address, else the one with the same uniqueid, else pair now.
    let probe = lumen_proto::HostClient::new(&name, port, hosts::client_id(&config))
        .map_err(|e| e.to_string())?;
    let info = probe
        .server_info_http()
        .await
        .map_err(|e| format!("{joined}: {e}"))?;
    println!(
        "Host {} ({:?}, {:?})",
        info.hostname,
        info.kind(),
        info.app_version
    );
    let saved = config
        .host(&info.unique_id)
        .cloned()
        .filter(|h| h.paired && store.load_host_cert(&h.unique_id).is_ok());
    let mut host = match saved {
        Some(h) => h,
        None => {
            let given = std::env::var(PIN_ENV)
                .ok()
                .filter(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_digit()));
            let pin = match given {
                Some(pin) => {
                    println!(
                        "Not paired yet: pairing as \"{}\" with the PIN from {PIN_ENV}",
                        hosts::DEVICE_NAME
                    );
                    pin
                }
                None => {
                    let pin = hosts::generate_pin();
                    println!(
                        "Not paired yet. On the Host, enter this PIN for \"{}\": {pin}",
                        hosts::DEVICE_NAME
                    );
                    pin
                }
            };
            let h = hosts::pair_host(&store, &config, &joined, &pin).await?;
            println!("paired");
            h
        }
    };
    if !host.addresses.contains(&joined) {
        host.addresses.insert(0, joined.clone());
    }
    config.upsert_host(SavedHost {
        addresses: vec![joined],
        ..host.clone()
    });
    store.save(&config).map_err(|e| e.to_string())?;

    let connected = hosts::connect(&store, &config, &host).await?;
    let app = hosts::desktop_app(&connected.client).await?;
    println!("launching {:?}", app.title);
    let strategy = Strategy::for_host(&connected.info, config.settings.virtual_display);
    let plan = portrait::plan(
        (args.width, args.height),
        Orientation::wanted(args.portrait, false, (args.width, args.height)),
        strategy,
    );
    let (width, height) = plan.size;
    if args.portrait {
        println!(
            "portrait: asking for {width}x{height} ({}), picture turned {:?}",
            match strategy {
                Strategy::HostDisplay => "the Host turns its display",
                Strategy::RotateLocally => "the Host cannot turn its display",
            },
            plan.rotation
        );
    }
    let request = StreamRequest {
        connected,
        app,
        width,
        height,
        fps: args.fps,
        bitrate_kbps: if config.settings.bitrate_kbps > 0 {
            config.settings.bitrate_kbps
        } else {
            auto_bitrate_kbps(width, height, args.fps)
        },
        codec: config.settings.codec,
        chroma: config.settings.chroma,
        virtual_display: config.settings.virtual_display,
        audio: config.settings.audio && !args.no_audio,
        display: None,
    };

    let sink = Arc::new(Sink {
        counts: Mutex::new(Counts::default()),
        notify: tokio::sync::Notify::new(),
        keep_frame: args.save_frame.is_some(),
    });
    let runtime = tokio::runtime::Handle::current();
    let mut session = Session::start(&runtime, request.clone(), sink.clone());
    let started = Instant::now();
    let deadline = tokio::time::sleep(Duration::from_secs(args.seconds) + Duration::from_secs(15));
    tokio::pin!(deadline);
    let mut streaming_since = None;
    let mut input_sent = 0u32;
    let mut restarts = StreamRestarts::new();
    loop {
        tokio::select! {
            _ = sink.notify.notified() => {
                // The Host dropped the Stream while this computer was too busy: start it again, as the app
                // window does, so the check shows whether the Stream comes back.
                let mut c = sink.counts.lock().unwrap();
                let Some(stalled) = c.dropped.take() else { break };
                let event = SessionEvent::Dropped { stalled };
                match restarts.after(&event, Instant::now()) {
                    Some(AfterStream::Restart) => {
                        c.restarts += 1;
                        println!(
                            "{}; starting it again",
                            crate::session::lost_stream_message(stalled)
                        );
                        drop(c);
                        session = Session::start(&runtime, request.clone(), sink.clone());
                    }
                    after => {
                        if let Some(AfterStream::End(Some(why))) = after {
                            c.ended = Some(Err(why));
                        }
                        break;
                    }
                }
            }
            _ = &mut deadline => break,
            _ = tokio::time::sleep(Duration::from_millis(100)) => {
                let mut c = sink.counts.lock().unwrap();
                if streaming_since.is_none() && c.started.is_some() {
                    streaming_since = Some(Instant::now());
                }
                // The pointer goes 8 px right, then back: it ends where it started.
                if args.send_input && streaming_since.is_some() {
                    if c.input_from_second.is_none() {
                        c.input_from_second = Some(c.seconds.len());
                    }
                    let dx = if input_sent.is_multiple_of(2) { 8 } else { -8 };
                    for packet in lumen_proto::input::mouse_motion_packets(dx, 0) {
                        session.send_input(packet);
                    }
                    input_sent += 1;
                }
                if streaming_since.is_some_and(|s| s.elapsed() >= Duration::from_secs(args.seconds)) {
                    break;
                }
                if streaming_since.is_none() && started.elapsed() > Duration::from_secs(15) {
                    break;
                }
            }
        }
    }
    let stream_end = Instant::now();
    // Windows that close after this belong to the teardown (the final partial second, often 0 fps): leave them
    // out of the averages.
    let windows_at_stop = sink.counts.lock().unwrap().seconds.len();
    session.stop(true);
    // Give the session its teardown (control disconnect and `/cancel`).
    let ended = sink.counts.lock().unwrap().ended.is_some();
    if !ended {
        let _ = tokio::time::timeout(Duration::from_secs(20), sink.notify.notified()).await;
    }

    let mut c = sink.counts.lock().unwrap();
    if let Some(Err(e)) = &c.ended
        && streaming_since.is_none()
    {
        return Err(e.clone());
    }
    let Some(since) = streaming_since else {
        return Err("the Stream did not start within 15 s".into());
    };
    // Up to the stop, not the teardown after it (Sunshine answers `/cancel` slowly).
    let streamed = stream_end.duration_since(since).as_secs_f64().max(0.001);
    if c.frames == 0 {
        return Err(format!("no video frame decoded in {streamed:.1} s"));
    }
    let summary = Summary::of(
        streamed_windows(&c.seconds, windows_at_stop),
        c.input_from_second,
    );
    println!(
        "decode time {:.1} ms average, latency ~{} ms average",
        summary.decode_time.as_secs_f64() * 1000.0,
        summary.latency.as_millis()
    );
    if let Some(rtt) = summary.input_round_trip {
        println!(
            "input round trip {:.1} ms average ({input_sent} pointer moves sent; the time for the Host to \
             acknowledge a packet on the control stream)",
            rtt.as_secs_f64() * 1000.0
        );
    }
    if let Some(path) = &args.save_frame {
        let frame = c.last_frame.take().ok_or("no decoded frame to save")?;
        let picture = snapshot::to_rgb(&frame);
        snapshot::write_png(&picture, path)?;
        let spread = snapshot::luma_spread(&picture);
        println!(
            "frame saved to {} ({}x{}, brightness spread {spread:.1})",
            path.display(),
            picture.width,
            picture.height
        );
        if snapshot::is_blank(&picture) {
            return Err(format!(
                "the saved frame is blank: one flat colour (brightness spread {spread:.1}, at least {} needed)",
                snapshot::BLANK_SPREAD
            ));
        }
    }
    // A Stream that ended with an error once it was up (the Host dropped it, the decoder stopped) is lost.
    if let Some(Err(e)) = &c.ended {
        return Err(format!("the Stream was lost after {streamed:.1} s: {e}"));
    }
    if let Some(min) = args.min_fps
        && summary.fps < min
    {
        return Err(format!(
            "{:.1} fps average, below the {min} fps asked for",
            summary.fps
        ));
    }
    let restarted = match c.restarts {
        0 => String::new(),
        n => format!(", started again {n} time(s) after the Host dropped it"),
    };
    Ok(format!(
        "{} frames decoded{} in {streamed:.1} s: {:.1} fps average, latency ~{} ms average{restarted}",
        c.frames,
        decoded_by(c.decoded_by, c.opened.as_deref()),
        summary.fps,
        summary.latency.as_millis()
    ))
}

/// The summary's " by DECODER": the decoder that decoded the frames, else (no frame reported it) the one opened.
fn decoded_by(decoded_by: Option<&str>, opened: Option<&str>) -> String {
    decoded_by
        .or(opened)
        .map(|d| format!(" by {d}"))
        .unwrap_or_default()
}

/// The one-second windows that closed while the Stream was up: those after the stop (`at_stop` had closed by
/// then) cover the teardown, not the Stream. All of them when none had closed by the stop.
pub fn streamed_windows(seconds: &[StreamStats], at_stop: usize) -> &[StreamStats] {
    if at_stop == 0 {
        seconds
    } else {
        &seconds[..at_stop.min(seconds.len())]
    }
}

/// The averages of a live check's one-second windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// Decoded frames a second.
    pub fps: f64,
    pub decode_time: Duration,
    pub latency: Duration,
    /// The control stream's round trip while input was sent; `None` when no input was sent.
    pub input_round_trip: Option<Duration>,
}

impl Summary {
    /// Averages the windows between the first (setup and the first IDR frame) and the last (cut short by the
    /// stop, or a 0 fps tick when this computer was too busy to stop on time). `input_from` is the number of
    /// windows that had passed when input started.
    pub fn of(seconds: &[StreamStats], input_from: Option<usize>) -> Summary {
        let steady = match seconds.len() {
            0 | 1 => seconds,
            2 => &seconds[1..],
            n => &seconds[1..n - 1],
        };
        let n = steady.len().max(1) as u32;
        let input_round_trip = input_from.and_then(|from| {
            let with_input = &seconds[from.min(seconds.len())..];
            (!with_input.is_empty()).then(|| {
                with_input.iter().map(|s| s.rtt).sum::<Duration>() / with_input.len() as u32
            })
        });
        Summary {
            fps: steady.iter().map(|s| s.decoded_fps()).sum::<f64>() / f64::from(n),
            decode_time: steady.iter().map(|s| s.decode_time).sum::<Duration>() / n,
            latency: steady.iter().map(|s| s.latency()).sum::<Duration>() / n,
            input_round_trip,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_options() {
        let a = LiveCheckArgs::parse(&args(
            "10.0.0.2:47989 --seconds 5 --size 1920x1080 --fps 30",
        ))
        .unwrap();
        assert_eq!(
            (a.address.as_str(), a.seconds, a.width, a.height, a.fps),
            ("10.0.0.2:47989", 5, 1920, 1080, 30)
        );
        assert!(!a.portrait);
        assert!(
            LiveCheckArgs::parse(&args("h --portrait"))
                .unwrap()
                .portrait
        );
        assert!(LiveCheckArgs::parse(&args("--seconds 5")).is_err());
        assert!(LiveCheckArgs::parse(&args("h --bogus")).is_err());
        let a = LiveCheckArgs::parse(&args("h --send-input --save-frame out/f.png --min-fps 30"))
            .unwrap();
        assert!(a.send_input);
        assert_eq!(a.save_frame, Some(PathBuf::from("out/f.png")));
        assert_eq!(a.min_fps, Some(30.0));
        assert!(!a.no_audio);
        assert!(
            LiveCheckArgs::parse(&args("h --no-audio"))
                .unwrap()
                .no_audio
        );
        assert!(LiveCheckArgs::parse(&args("h --min-fps fast")).is_err());
    }

    fn second(frames: u32, decode_ms: u64, rtt_ms: u64) -> StreamStats {
        StreamStats {
            window: Duration::from_secs(1),
            frames_decoded: frames,
            decode_time: Duration::from_millis(decode_ms),
            rtt: Duration::from_millis(rtt_ms),
            ..StreamStats::default()
        }
    }

    #[test]
    fn names_the_decoder_that_decoded_not_the_one_opened() {
        let sink = Sink {
            counts: Mutex::new(Counts::default()),
            notify: tokio::sync::Notify::new(),
            keep_frame: false,
        };
        // VA-API opens, then falls back to software on the first (4:4:4) frame.
        sink.event(SessionEvent::Started {
            width: 1280,
            height: 720,
            codec: lumen_proto::rtsp::VideoCodec::H264,
            decoder: "ffmpeg-vaapi".into(),
            pen_touch: false,
        });
        sink.decoded_by("ffmpeg-software");
        let c = sink.counts.lock().unwrap();
        assert_eq!(
            decoded_by(c.decoded_by, c.opened.as_deref()),
            " by ffmpeg-software"
        );
        // No frame reported its decoder: the one opened.
        assert_eq!(decoded_by(None, Some("ffmpeg-vaapi")), " by ffmpeg-vaapi");
    }

    #[test]
    fn summary_skips_the_first_and_last_second() {
        let seconds = [
            second(10, 9, 1),
            second(60, 2, 4),
            second(58, 4, 2),
            second(0, 0, 3),
        ];
        let s = Summary::of(&seconds, None);
        assert_eq!(s.fps, 59.0);
        assert_eq!(s.decode_time, Duration::from_millis(3));
        // Two windows: only the first is left out.
        assert_eq!(Summary::of(&seconds[..2], None).fps, 60.0);
        assert_eq!(s.input_round_trip, None);
        // Input started after the first window.
        let s = Summary::of(&seconds, Some(1));
        assert_eq!(s.input_round_trip, Some(Duration::from_millis(3)));
        // Input started after the last window: nothing to average.
        assert_eq!(Summary::of(&seconds, Some(9)).input_round_trip, None);
        assert_eq!(Summary::of(&[], None).fps, 0.0);
    }

    #[test]
    fn summary_leaves_out_the_windows_after_the_stop() {
        // R26: a starved first second, steady 60 fps, a 0 fps tick before the late stop: 54.1 fps before.
        let mut seconds = vec![second(46, 13, 1)];
        seconds.extend((0..9).map(|_| second(60, 1, 1)));
        seconds.push(second(0, 0, 1));
        assert_eq!(Summary::of(&seconds, None).fps, 60.0);
        // Two more 0 fps ticks during the teardown, after the stop.
        seconds.push(second(0, 0, 1));
        seconds.push(second(0, 0, 1));
        let streamed = streamed_windows(&seconds, 11);
        assert_eq!(streamed.len(), 11);
        assert_eq!(Summary::of(streamed, None).fps, 60.0);
        // Nothing closed by the stop: keep them all rather than average nothing.
        assert_eq!(streamed_windows(&seconds, 0).len(), 13);
        assert_eq!(streamed_windows(&seconds, 99).len(), 13);
    }
}
