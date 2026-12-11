//! The live check: connect to one Host, stream its Desktop for a few seconds without a window, and print the
//! frame rate and latency each second. `scripts/live-check.sh` runs it; a person runs that against their own
//! Host (never the test gate).
//!
//! It uses the app's own config dir (or `--config DIR`), so a Host paired in the app needs no pairing here. An
//! unpaired Host is paired first: the PIN is shown for the person to type on the Host.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_decode::CpuFrame;

use crate::config::{ConfigStore, SavedHost};
use crate::hosts;
use crate::portrait::{self, Orientation, Strategy};
use crate::resolution::auto_bitrate_kbps;
use crate::session::{Session, SessionEvent, SessionSink, StreamRequest};
use crate::stats::StreamStats;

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
}

pub const USAGE: &str = "usage: lumen live-check <host[:port]> [--seconds N] [--size WIDTHxHEIGHT] [--fps N] [--config DIR] [--portrait]";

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
    frames: u64,
    seconds: Vec<StreamStats>,
    ended: Option<Result<(), String>>,
}

struct Sink {
    counts: Mutex<Counts>,
    notify: tokio::sync::Notify,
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
            } => {
                let line = format!("streaming {width}x{height} {codec}, decoder {decoder}");
                println!("{line}");
                c.started = Some(line);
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
            SessionEvent::Ended(r) => {
                c.ended = Some(r);
                self.notify.notify_one();
            }
        }
    }

    fn frame(&self, _frame: CpuFrame) {
        self.counts.lock().unwrap().frames += 1;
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
            let pin = hosts::generate_pin();
            println!(
                "Not paired yet. On the Host, enter this PIN for \"{}\": {pin}",
                hosts::DEVICE_NAME
            );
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
        virtual_display: config.settings.virtual_display,
        audio: config.settings.audio,
    };

    let sink = Arc::new(Sink {
        counts: Mutex::new(Counts::default()),
        notify: tokio::sync::Notify::new(),
    });
    let session = Session::start(&tokio::runtime::Handle::current(), request, sink.clone());
    let started = Instant::now();
    let deadline = tokio::time::sleep(Duration::from_secs(args.seconds) + Duration::from_secs(15));
    tokio::pin!(deadline);
    let mut streaming_since = None;
    loop {
        tokio::select! {
            _ = sink.notify.notified() => break,
            _ = &mut deadline => break,
            _ = tokio::time::sleep(Duration::from_millis(100)) => {
                let c = sink.counts.lock().unwrap();
                if streaming_since.is_none() && c.started.is_some() {
                    streaming_since = Some(Instant::now());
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
    session.stop(true);
    // Give the session its teardown (control disconnect and `/cancel`).
    let ended = sink.counts.lock().unwrap().ended.is_some();
    if !ended {
        let _ = tokio::time::timeout(Duration::from_secs(20), sink.notify.notified()).await;
    }

    let c = sink.counts.lock().unwrap();
    if let Some(Err(e)) = &c.ended
        && streaming_since.is_none()
    {
        return Err(e.clone());
    }
    let Some(since) = streaming_since else {
        return Err("the Stream did not start within 15 s".into());
    };
    let streamed = since.elapsed().as_secs_f64().max(0.001);
    // Skip the first second (setup and the first IDR frame).
    let steady: Vec<&StreamStats> = c.seconds.iter().skip(1).collect();
    let n = steady.len().max(1) as u32;
    let fps = steady.iter().map(|s| s.decoded_fps()).sum::<f64>() / f64::from(n);
    let latency = steady.iter().map(|s| s.latency()).sum::<Duration>() / n;
    if c.frames == 0 {
        return Err(format!("no video frame decoded in {streamed:.1} s"));
    }
    Ok(format!(
        "{} frames decoded in {streamed:.1} s: {fps:.1} fps average, latency ~{} ms average",
        c.frames,
        latency.as_millis()
    ))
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
    }
}
