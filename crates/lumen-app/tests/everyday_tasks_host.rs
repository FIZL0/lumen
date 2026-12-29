//! The Fake Host for `scripts/everyday-tasks-check.sh`: lumen has never met it, and the script types PINs at it, turns
//! it off and on, and reads which keys and Stream sizes reached it. Beside it, an offline test of the key reading.
#![cfg(not(any(target_os = "ios", target_os = "android")))]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::hosts;
use lumen_app::lab::{HostKind, Lab, LabStore, NewHost};
use lumen_app::session::{Session, SessionEvent, SessionSink, StreamRequest};
use lumen_proto::input::{Key, Modifiers, key_packet};

/// Longer than the script takes, so a script that dies does not leave the Host running.
const LIMIT: Duration = Duration::from_secs(900);

/// Writes `text` to `path` in one step, so that the script never reads half of it.
fn put(path: &Path, text: &str) {
    let part = path.with_extension("part");
    std::fs::write(&part, text).unwrap();
    std::fs::rename(&part, path).unwrap();
}

/// What the script asks for in `do`, one line each: `pin 1234`, `one-time PASSPHRASE` (the PIN goes to `one-time`),
/// `off`, `on`, `stop`. What the Host sees goes to `state`, as `name=value` lines.
#[test]
#[ignore = "run by scripts/everyday-tasks-check.sh: it runs until told to stop"]
fn fake_host_for_the_everyday_tasks() {
    let dir = PathBuf::from(std::env::var("LUMEN_CHECK_DIR").expect("LUMEN_CHECK_DIR"));
    assert!(lumen_app::install_tls_provider());
    // The Host is not added to lumen's own config: the script does that in lumen's window.
    let store = LabStore::at(dir.join("lab"));
    let app_store = store.app_store();
    let mut app = app_store.load().unwrap();
    let mut lab = Lab::open(store, Arc::new(|| {})).unwrap();
    let host = NewHost {
        name: "studio-pc".into(),
        kind: HostKind::Apollo,
        ..NewHost::default()
    };
    let id = lab.add(&host, &app_store, &mut app).unwrap();
    put(&dir.join("ready"), &lab.fake(&id).expect("the Fake Host runs").address());

    let orders = dir.join("do");
    let started = Instant::now();
    let mut stop = false;
    while !stop && started.elapsed() < LIMIT {
        if let Ok(order) = std::fs::read_to_string(&orders) {
            match order.trim().split_once(' ').unwrap_or((order.trim(), "")) {
                ("pin", pin) => lab.fake(&id).expect("the Host is on").type_pin(pin),
                ("one-time", passphrase) => {
                    let pin = lab.fake(&id).expect("the Host is on").one_time_pin(passphrase).unwrap();
                    put(&dir.join("one-time"), &pin);
                }
                ("off", _) => lab.set_online(&id, false).unwrap(),
                ("on", _) => {
                    lab.set_online(&id, true).unwrap();
                    assert!(lab.fake(&id).is_some(), "the Host starts again: {:?}", lab.errors);
                }
                ("stop", _) => stop = true,
                other => panic!("no such order: {other:?}"),
            }
            // Gone once done: the script waits for that.
            std::fs::remove_file(&orders).unwrap();
        }
        let state = match lab.fake(&id) {
            None => "on=0\n".to_string(),
            Some(fake) => {
                let (width, height) = fake.size_asked();
                // Letters and digits are their own virtual keys; every other key is a dot.
                let keys: String = fake
                    .keys_pressed()
                    .iter()
                    .map(|k| if k.is_ascii_alphanumeric() { char::from(*k) } else { '.' })
                    .collect();
                format!(
                    "on=1\nwaiting={}\npaired={}\nrunning={}\nframes={}\nsize={width}x{height}\nkeys={keys}\n",
                    u8::from(fake.waiting_for_pin()),
                    fake.paired_clients().len(),
                    u8::from(fake.running_app().is_some()),
                    fake.frames_sent(),
                )
            }
        };
        put(&dir.join("state"), &state);
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(stop, "the script never said stop");
}

struct Quiet;

impl SessionSink for Quiet {
    fn event(&self, _event: SessionEvent) {}
    fn frame(&self, _frame: lumen_decode::CpuFrame, _times: FrameTimes) {}
}

/// Keys pressed in a Stream reach the Fake Host in order, and it knows the size asked for.
#[tokio::test(flavor = "multi_thread")]
async fn a_fake_host_notes_the_keys_pressed_in_its_stream() {
    assert!(lumen_app::install_tls_provider());
    let dir = tempfile::tempdir().unwrap();
    let store = LabStore::at(dir.path().join("lab"));
    let app_store = store.app_store();
    let mut app = app_store.load().unwrap();
    let mut lab = Lab::open(store, Arc::new(|| {})).unwrap();
    let host = NewHost {
        paired: true,
        ..NewHost::default()
    };
    let id = lab.add(&host, &app_store, &mut app).unwrap();
    let connected = hosts::connect(&app_store, &app, app.host(&id).unwrap()).await.expect("connects");
    let desktop = hosts::desktop_app(&connected.client).await.expect("lists its apps");
    let request = StreamRequest {
        connected,
        app: desktop,
        width: 640,
        height: 480,
        fps: 30,
        bitrate_kbps: 5_000,
        codec: CodecChoice::Auto,
        chroma: ChromaChoice::Auto,
        virtual_display: false,
        audio: false,
        display: None,
    };
    let session = Session::start(&tokio::runtime::Handle::current(), request, Arc::new(Quiet));
    let fake = lab.fake(&id).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    // Keys sent before the control stream is up are dropped, so wait for the picture first.
    while fake.frames_sent() == 0 {
        assert!(Instant::now() < deadline, "no Stream");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    for key in [Key::H, Key::I] {
        session.send_input(key_packet(key, true, Modifiers::NONE));
        session.send_input(key_packet(key, false, Modifiers::NONE));
    }
    while fake.keys_pressed().len() < 2 {
        assert!(Instant::now() < deadline, "got {:?}", fake.keys_pressed());
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(fake.keys_pressed(), b"HI");
    assert_eq!(fake.size_asked(), (640, 480));
}
