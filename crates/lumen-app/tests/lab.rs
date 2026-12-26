//! The UI lab's fake Hosts (`lumen --lab`), offline: each is found as a real Host is, shows under Found nearby and
//! then My computers in the phone and the desktop layout, pairs (the PIN typed at the Host, or Apollo's one-time
//! PIN), connects, and Streams its test pattern through the real Stream code into decoded frames.
#![cfg(not(any(target_os = "ios", target_os = "android")))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use egui::epaint::MarginF32;
use lumen_app::config::{AppConfig, ChromaChoice, CodecChoice, ConfigStore};
use lumen_app::frame_times::FrameTimes;
use lumen_app::hosts::{self, HostRow};
use lumen_app::lab::{HostKind, Lab, LabStore, Layout, NewHost, pattern::Pattern};
use lumen_app::resolution::{self, ResolutionChoice};
use lumen_app::session::{Session, SessionEvent, SessionSink, StreamRequest};
use lumen_app::shell::lab_window::{DESKTOP_SIZE, Finger, PHONE_INSETS, PHONE_SIZE};
use lumen_app::shell::net_runtime::{NetRuntime, QUIT_LIMIT};
use lumen_app::shell::phone_shots::HostListRun;
use lumen_app::shell::touch::TouchTrackpad;
use lumen_decode::CpuFrame;
use lumen_input::{GestureMap, TrackpadConfig};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, TouchPhase, WindowEvent};

/// The app window's size in each layout, in points, and the safe areas the lab gives it: an iPhone 16 in portrait
/// with its status bar and home indicator, or a desktop window.
fn screen(layout: Layout) -> (egui::Vec2, MarginF32) {
    match layout {
        Layout::Phone => (egui::vec2(PHONE_SIZE.width as f32, PHONE_SIZE.height as f32), PHONE_INSETS),
        Layout::Desktop => (
            egui::vec2(DESKTOP_SIZE.width as f32, DESKTOP_SIZE.height as f32),
            MarginF32::ZERO,
        ),
    }
}

/// A lab in a temporary dir, with the app's config store inside it.
struct TestLab {
    _dir: tempfile::TempDir,
    lab: Lab,
    app_store: ConfigStore,
    app: AppConfig,
}

fn open_lab() -> TestLab {
    assert!(lumen_app::install_tls_provider());
    let dir = tempfile::tempdir().unwrap();
    let store = LabStore::at(dir.path().join("lab"));
    let app_store = store.app_store();
    let app = app_store.load().unwrap();
    app_store.save(&app).unwrap();
    let lab = Lab::open(store, Arc::new(|| {})).unwrap();
    TestLab {
        _dir: dir,
        lab,
        app_store,
        app,
    }
}

fn new_host(name: &str, kind: HostKind) -> NewHost {
    NewHost {
        name: name.into(),
        kind,
        ..NewHost::default()
    }
}

impl TestLab {
    async fn rows(&self) -> Vec<HostRow> {
        let found = lumen_proto::discover::discover(&self.lab.discover_config(&self.app)).await;
        hosts::merge_hosts(&self.app, &found)
    }

    fn address(&self, unique_id: &str) -> String {
        self.lab.fake(unique_id).unwrap().address()
    }
}

/// The texts the Host list paints for `rows` in `layout`, top to bottom.
fn painted(layout: Layout, rows: &[HostRow]) -> Vec<(String, egui::Rect)> {
    let (size, insets) = screen(layout);
    let mut run = HostListRun::new(size, insets);
    let mut frame = None;
    for i in 0..4 {
        frame = Some(run.frame(f64::from(i), false, rows, vec![]));
    }
    let mut texts = frame.unwrap().painted;
    texts.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    texts
}

/// The Host list in `layout` shows `name`, inside the safe area, and under `section` when the list names it.
fn assert_listed(layout: Layout, rows: &[HostRow], name: &str, section: &str) {
    let texts = painted(layout, rows);
    let (size, insets) = screen(layout);
    let at = texts
        .iter()
        .find(|(t, _)| t == name)
        .unwrap_or_else(|| panic!("{layout:?}: {name} is on the Host list: {texts:?}"))
        .1;
    assert!(
        at.top() >= insets.top && at.bottom() <= size.y - insets.bottom,
        "{layout:?}: {name} at {at:?} is inside the safe area"
    );
    if let Some((_, head)) = texts.iter().find(|(t, _)| t.eq_ignore_ascii_case(section)) {
        assert!(head.top() < at.top(), "{layout:?}: {name} is under {section}");
        let other = if section == "My computers" { "Found nearby" } else { "My computers" };
        if let Some((_, next)) = texts.iter().find(|(t, _)| t.eq_ignore_ascii_case(other))
            && next.top() > head.top()
        {
            assert!(at.top() < next.top(), "{layout:?}: {name} is under {section}, not {other}");
        }
    }
}

fn row<'a>(rows: &'a [HostRow], unique_id: &str) -> &'a HostRow {
    rows.iter()
        .find(|r| r.unique_id == unique_id)
        .unwrap_or_else(|| panic!("a row for {unique_id}: {rows:?}"))
}

/// Waits (at most 10 s) until `f` holds.
async fn wait_until(what: &str, f: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !f() {
        assert!(Instant::now() < deadline, "timed out waiting until {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

struct Frames {
    events: Mutex<Vec<SessionEvent>>,
    frames: Mutex<Vec<CpuFrame>>,
}

impl SessionSink for Frames {
    fn event(&self, event: SessionEvent) {
        self.events.lock().unwrap().push(event);
    }
    fn frame(&self, frame: CpuFrame, _times: FrameTimes) {
        self.frames.lock().unwrap().push(frame);
    }
}

/// Connects to the paired Host `unique_id` as Connect does, Streams it at the size lumen asks for in `layout`'s
/// window, and checks that the decoded test pattern has that size.
async fn connect_and_stream(t: &TestLab, unique_id: &str, layout: Layout) {
    let window = screen(layout).0;
    let (width, height) = resolution::stream_size(
        ResolutionChoice::FollowWindow,
        (window.x as u32, window.y as u32),
        resolution::Limits::DEFAULT,
    );
    let saved = t.app.host(unique_id).expect("the paired Host is saved").clone();
    let connected = hosts::connect(&t.app_store, &t.app, &saved).await.expect("connects");
    assert!(connected.info.paired);
    let app = hosts::desktop_app(&connected.client).await.expect("lists its apps");
    assert_eq!(app.title, "Desktop");
    let sink = Arc::new(Frames {
        events: Mutex::new(Vec::new()),
        frames: Mutex::new(Vec::new()),
    });
    let request = StreamRequest {
        connected,
        app,
        width,
        height,
        fps: 30,
        bitrate_kbps: 10_000,
        codec: CodecChoice::Auto,
        chroma: ChromaChoice::Auto,
        virtual_display: false,
        audio: false,
        display: None,
    };
    let session = Session::start(&tokio::runtime::Handle::current(), request, sink.clone());
    let frames = sink.clone();
    wait_until("a test-pattern frame is decoded", move || {
        !frames.frames.lock().unwrap().is_empty()
    })
    .await;
    let events = sink.events.lock().unwrap().clone();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, SessionEvent::Started { width: w, height: h, .. } if (*w, *h) == (width, height))),
        "the Stream started: {events:?}"
    );
    assert_eq!(t.lab.fake(unique_id).unwrap().running_app(), Some(1));
    let frame = sink.frames.lock().unwrap()[0].clone();
    let picture = lumen_app::snapshot::to_rgb(&frame);
    // The size asked for, in whole macroblocks.
    let size = (width.next_multiple_of(16), height.next_multiple_of(16));
    assert_eq!((picture.width, picture.height), size);
    if layout == Layout::Phone {
        assert_eq!(size, (400, 864), "portrait, as the 393x852-point phone window");
    }
    // The last colour bar, at the right, is blue from the top to the counter (the sweeping bar is still at the left
    // in the first frames), and the counter below it is grey down to the last row.
    let counter = Pattern::new(width, height, 30).counter_top();
    for y in [0, 40, counter / 2, counter - 1] {
        let [r, g, b] = picture.pixel(size.0 - 20, y);
        assert!(r < 30 && g < 30 && b > 160, "blue bar at {y}, got {:?}", [r, g, b]);
    }
    let block = picture.pixel(size.0 - 8, counter);
    assert!(block[0].abs_diff(block[2]) < 20, "the counter, got {block:?}");
    for y in [counter + 16, counter + 40, size.1 - 1] {
        assert_eq!(picture.pixel(size.0 - 8, y), block, "the counter at {y}");
    }
    drop(session);
}

/// Pairs with the fake Sunshine Host `unique_id` as Pair does: lumen shows its PIN, the person types it at the
/// Host. A pairing given up first (Cancel on lumen's sheet) stops the Host's wait for the PIN.
async fn pair_by_typing_the_pin(t: &mut TestLab, unique_id: &str) {
    let start = |t: &TestLab, pin: String| {
        let (store, app, address) = (t.app_store.clone(), t.app.clone(), t.address(unique_id));
        tokio::spawn(async move { hosts::pair_host(&store, &app, &address, &pin).await })
    };
    let fake = t.lab.fake(unique_id).unwrap();
    let given_up = start(t, hosts::generate_pin());
    wait_until("the Host waits for the PIN", || fake.waiting_for_pin()).await;
    given_up.abort();
    wait_until("the cancelled pairing stops waiting", || !fake.waiting_for_pin()).await;

    let pin = hosts::generate_pin();
    let pairing = start(t, pin.clone());
    wait_until("the Host waits for the PIN again", || fake.waiting_for_pin()).await;
    fake.type_pin(&pin);
    let saved = pairing.await.unwrap().expect("pairs");
    assert_eq!(saved.unique_id, unique_id);
    assert_eq!(fake.paired_clients().len(), 1);
    t.app.upsert_host(saved);
    t.app_store.save(&t.app).unwrap();
}

async fn pair_connect_and_stream(layout: Layout) {
    let mut t = open_lab();
    let sunshine = t.lab.add(&new_host("studio-pc", HostKind::Sunshine), &t.app_store, &mut t.app).unwrap();
    let apollo = t.lab.add(&new_host("apollo-box", HostKind::Apollo), &t.app_store, &mut t.app).unwrap();
    let off = NewHost {
        online: false,
        paired: true,
        ..new_host("sleeping-pc", HostKind::Sunshine)
    };
    let off = t.lab.add(&off, &t.app_store, &mut t.app).unwrap();

    // Found as real Hosts: the two that are on under Found nearby, the paired one that is off under My computers.
    let rows = t.rows().await;
    for id in [&sunshine, &apollo] {
        let r = row(&rows, id);
        assert!(r.online && !r.saved && !r.paired, "{r:?}");
    }
    let r = row(&rows, &off);
    assert!(r.saved && r.paired && !r.online, "{r:?}");
    assert_listed(layout, &rows, "studio-pc", "Found nearby");
    assert_listed(layout, &rows, "apollo-box", "Found nearby");
    assert_listed(layout, &rows, "sleeping-pc", "My computers");

    // Sunshine: the PIN typed at the Host.
    pair_by_typing_the_pin(&mut t, &sunshine).await;
    // Apollo: its one-time PIN, with nobody at the Host.
    let fake = t.lab.fake(&apollo).unwrap();
    let otp = fake.one_time_pin("lab-pass").unwrap();
    let saved = hosts::pair_host_otp(&t.app_store, &t.app, &t.address(&apollo), &otp, "lab-pass")
        .await
        .expect("pairs with the one-time PIN");
    assert!(fake.one_time_pin("x").is_some(), "Apollo makes another one-time PIN on request");
    t.app.upsert_host(saved);
    t.app_store.save(&t.app).unwrap();

    let rows = t.rows().await;
    for id in [&sunshine, &apollo] {
        let r = row(&rows, id);
        assert!(r.online && r.saved && r.paired, "{r:?}");
    }
    assert_listed(layout, &rows, "studio-pc", "My computers");
    assert_listed(layout, &rows, "apollo-box", "My computers");

    connect_and_stream(&t, &sunshine, layout).await;
    connect_and_stream(&t, &apollo, layout).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn phone_layout_pairs_connects_and_streams_fake_hosts() {
    pair_connect_and_stream(Layout::Phone).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn desktop_layout_pairs_connects_and_streams_fake_hosts() {
    pair_connect_and_stream(Layout::Desktop).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_one_time_pin_fails_as_a_wrong_pin() {
    let mut t = open_lab();
    let apollo = t.lab.add(&new_host("apollo-box", HostKind::Apollo), &t.app_store, &mut t.app).unwrap();
    let otp = t.lab.fake(&apollo).unwrap().one_time_pin("lab-pass").unwrap();
    let e = hosts::pair_host_otp(&t.app_store, &t.app, &t.address(&apollo), &otp, "not-it")
        .await
        .unwrap_err();
    assert!(e.contains("did not match"), "{e}");
    assert!(t.lab.fake(&apollo).unwrap().paired_clients().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_added_paired_connects_straight_away_and_is_kept_in_the_labs_own_files() {
    let mut t = open_lab();
    let new = NewHost {
        paired: true,
        slow: true,
        ..new_host("slow-pc", HostKind::Sunshine)
    };
    let id = t.lab.add(&new, &t.app_store, &mut t.app).unwrap();
    let rows = t.rows().await;
    let r = row(&rows, &id);
    assert!(r.online && r.saved && r.paired, "{r:?}");
    connect_and_stream(&t, &id, Layout::Desktop).await;

    // lab.toml keeps the Host and its pairing; the app's own config is in the lab's dir.
    t.lab.save().unwrap();
    let root = t.lab.store().root().to_path_buf();
    let text = std::fs::read_to_string(root.join("lab.toml")).unwrap();
    assert!(text.contains("slow-pc") && text.contains("slow = true"), "{text}");
    assert!(t.app_store.config_path().starts_with(&root));

    // Off: it answers nothing, and stays under My computers, offline.
    t.lab.set_online(&id, false).unwrap();
    let rows = t.rows().await;
    assert!(!row(&rows, &id).online);
    // On again, at the same address, still paired.
    t.lab.set_online(&id, true).unwrap();
    let rows = t.rows().await;
    let r = row(&rows, &id);
    assert!(r.online && r.paired, "{r:?}");
    connect_and_stream(&t, &id, Layout::Desktop).await;

    // Removed: gone from the lab and from the app's saved Hosts.
    t.lab.remove(&id, &t.app_store, &mut t.app).unwrap();
    assert!(t.lab.hosts().is_empty());
    assert!(t.app.host(&id).is_none());
    assert!(t.app_store.load().unwrap().host(&id).is_none());
}

fn mouse_moved(x: f64, y: f64) -> WindowEvent {
    WindowEvent::CursorMoved {
        device_id: DeviceId::dummy(),
        position: PhysicalPosition::new(x, y),
    }
}

fn left_button(state: ElementState) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id: DeviceId::dummy(),
        state,
        button: MouseButton::Left,
    }
}

/// In the phone layout the mouse is one finger: a press, a drag and a release become a touch that starts, moves and
/// ends, a move with the button up is nothing (no pointer hovers on a phone), and that touch, dragged in from the left
/// edge, opens the Edge menu as a finger on a phone does.
#[test]
fn in_the_phone_layout_the_mouse_is_a_finger_that_opens_the_edge_menu() {
    let mut finger = Finger::default();
    let mut feed = |events: Vec<WindowEvent>| -> Vec<winit::event::Touch> {
        let mut touches = Vec::new();
        for event in events {
            for out in finger.event(event) {
                match out {
                    WindowEvent::Touch(t) => touches.push(t),
                    other => panic!("a mouse event came out as {other:?}"),
                }
            }
        }
        touches
    };
    let hover = feed(vec![
        mouse_moved(200.0, 400.0),
        WindowEvent::CursorEntered {
            device_id: DeviceId::dummy(),
        },
        mouse_moved(4.0, 400.0),
    ]);
    assert!(hover.is_empty(), "a mouse with no button down touched");
    let mut drag = vec![left_button(ElementState::Pressed)];
    drag.extend((10..=200).step_by(10).map(|x| mouse_moved(f64::from(x), 402.0)));
    drag.push(left_button(ElementState::Released));
    drag.push(mouse_moved(300.0, 300.0));
    let touches = feed(drag);

    let phases: Vec<TouchPhase> = touches.iter().map(|t| t.phase).collect();
    assert_eq!(phases.first(), Some(&TouchPhase::Started));
    assert_eq!(phases.last(), Some(&TouchPhase::Ended));
    assert_eq!(phases.len(), 22, "{phases:?}");
    assert!(touches.iter().all(|t| t.id == touches[0].id), "one finger only");
    assert_eq!(touches[0].location, PhysicalPosition::new(4.0, 400.0));

    let config = TrackpadConfig {
        sensitivity: 1.0,
        ..TrackpadConfig::default()
    };
    let mut pad = TouchTrackpad::with_config(config, GestureMap::default(), 1.0);
    let opened = touches
        .iter()
        .enumerate()
        .any(|(i, t)| pad.touch_at(t, i as u64 * 16).open_edge_menu);
    assert!(opened, "the drag in from the left edge did not open the Edge menu");

    // The mouse leaving the window with the button down lifts the finger, as a touch the system takes away.
    let mut finger = Finger::default();
    finger.event(mouse_moved(100.0, 100.0));
    finger.event(left_button(ElementState::Pressed));
    let out = finger.event(WindowEvent::CursorLeft {
        device_id: DeviceId::dummy(),
    });
    assert!(matches!(out.as_slice(), [WindowEvent::Touch(t)] if t.phase == TouchPhase::Cancelled));
    // Other events pass on unchanged.
    let out = finger.event(WindowEvent::Focused(true));
    assert!(matches!(out.as_slice(), [WindowEvent::Focused(true)]));
}

#[test]
fn the_test_pattern_survives_packetizing() {
    let frame = Pattern::new(1280, 800, 60).frame(7);
    let mut sequence = 0;
    let packets = lumen_app::lab::host::packetize(&frame, 1, &mut sequence, 1024);
    let mut depacketizer = lumen_proto::video::VideoDepacketizer::new(lumen_proto::video::VideoConfig {
        packet_size: 1024,
    });
    let mut out = Vec::new();
    for p in &packets {
        depacketizer.push(p, &mut out);
    }
    let frames: Vec<_> = out
        .into_iter()
        .filter_map(|e| match e {
            lumen_proto::video::VideoEvent::Frame(f) => Some(f),
            _ => None,
        })
        .collect();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].data, frame);
    assert_eq!(frames[0].kind, lumen_proto::video::FrameKind::Idr);
}

/// B89: under Wine a Stream's receive tasks spin and never yield once their Fake Host is turned off, and closing the
/// Lab window left lumen running. Quitting drops the shell's runtime, which must not wait for such a task.
#[test]
fn quit_returns_within_limit() {
    let runtime = NetRuntime::new().unwrap();
    let let_go = Arc::new(AtomicBool::new(false));
    let (running, runs) = mpsc::channel();
    let stop = let_go.clone();
    runtime.spawn(async move {
        running.send(()).unwrap();
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    runs.recv_timeout(Duration::from_secs(10)).expect("the task runs");

    let (quit, has_quit) = mpsc::channel();
    let quitting = std::thread::spawn(move || {
        drop(runtime);
        let _ = quit.send(());
    });
    // The margin is for a busy machine.
    let in_time = has_quit.recv_timeout(QUIT_LIMIT + Duration::from_secs(3));
    // Let the task end either way, so that a failure does not hang the test.
    let_go.store(true, Ordering::Relaxed);
    quitting.join().unwrap();
    assert!(in_time.is_ok(), "quitting still waits for a task that never yields");
}
