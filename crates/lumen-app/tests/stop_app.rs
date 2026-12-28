//! `Session::stop_app`, against the UI lab's fake Apollo Host: a resize closes the app on the Host only when the
//! session knows that it is the one it was told to close (B110).
#![cfg(not(any(target_os = "ios", target_os = "android")))]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumen_app::config::{AppConfig, ChromaChoice, CodecChoice, ConfigStore};
use lumen_app::frame_times::FrameTimes;
use lumen_app::hosts;
use lumen_app::lab::{HostKind, Lab, LabStore, NewHost};
use lumen_app::launch_or_resume::HostApp;
use lumen_app::session::{Session, SessionEvent, SessionSink, StreamRequest};
use lumen_decode::CpuFrame;

/// The fake Host's apps.
const DESKTOP: u32 = 1;
const OTHER: u32 = 2;

#[derive(Default)]
struct Events(Mutex<Vec<SessionEvent>>);

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        self.0.lock().unwrap().push(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {}
}

impl Events {
    async fn wait_for(&self, what: &str, is: impl Fn(&SessionEvent) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.0.lock().unwrap().iter().any(&is) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

struct Bench {
    _dir: tempfile::TempDir,
    lab: Lab,
    store: ConfigStore,
    app: AppConfig,
    host: String,
}

impl Bench {
    fn new() -> Bench {
        assert!(lumen_app::install_tls_provider());
        let dir = tempfile::tempdir().unwrap();
        let lab_store = LabStore::at(dir.path().join("lab"));
        let store = lab_store.app_store();
        let mut app = store.load().unwrap();
        store.save(&app).unwrap();
        let mut lab = Lab::open(lab_store, Arc::new(|| {})).unwrap();
        let new = NewHost {
            name: "apollo-box".into(),
            kind: HostKind::Apollo,
            paired: true,
            ..NewHost::default()
        };
        let host = lab.add(&new, &store, &mut app).unwrap();
        Bench { _dir: dir, lab, store, app, host }
    }

    fn running(&self) -> Option<u32> {
        self.lab.fake(&self.host).unwrap().running_app()
    }

    /// Starts a Stream of the app with this id.
    async fn stream(&self, id: u32) -> (Session, Arc<Events>) {
        let saved = self.app.host(&self.host).unwrap().clone();
        let connected = hosts::connect(&self.store, &self.app, &saved).await.expect("connects");
        let apps = connected.client.app_list().await.expect("lists its apps");
        let request = StreamRequest {
            connected,
            app: apps.into_iter().find(|a| a.id == id).unwrap(),
            width: 640,
            height: 480,
            fps: 30,
            bitrate_kbps: 5_000,
            codec: CodecChoice::Auto,
            chroma: ChromaChoice::Auto,
            virtual_display: true,
            audio: false,
            display: None,
        };
        let events = Arc::new(Events::default());
        let session = Session::start(&tokio::runtime::Handle::current(), request, events.clone());
        (session, events)
    }
}

async fn started(events: &Events) {
    events.wait_for("the Stream to start", |e| matches!(e, SessionEvent::Started { .. })).await;
}

async fn ended(events: &Events) {
    events.wait_for("the Stream to end", |e| matches!(e, SessionEvent::Ended(_))).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_it_launched_is_closed() {
    let b = Bench::new();
    let (session, events) = b.stream(DESKTOP).await;
    started(&events).await;
    let desktop = HostApp { id: DESKTOP, uuid: Some("8E1C3E4A-1111-4222-8333-944455556666".into()) };
    assert_eq!(session.running_app(), Some(Some(desktop)));
    session.stop_app(DESKTOP);
    ended(&events).await;
    assert_eq!(b.running(), None);
}

/// Desktop is asked for, but another app ran already: the Stream resumed that one.
#[tokio::test(flavor = "multi_thread")]
async fn another_app_that_ran_already_stays_open() {
    let b = Bench::new();
    let (session, events) = b.stream(OTHER).await;
    started(&events).await;
    session.stop(false);
    ended(&events).await;

    let (session, events) = b.stream(DESKTOP).await;
    started(&events).await;
    // With the UUID of the one that runs, not of the one asked for (B115).
    let other = HostApp { id: OTHER, uuid: Some("0B9E0F5C-7777-4888-8999-AAAABBBBCCCC".into()) };
    assert_eq!(session.running_app(), Some(Some(other)));
    session.stop_app(DESKTOP);
    ended(&events).await;
    assert_eq!(b.running(), Some(OTHER));

    // Asked before the session knows what runs: nothing is closed either.
    let (session, events) = b.stream(DESKTOP).await;
    session.stop_app(DESKTOP);
    ended(&events).await;
    assert_eq!(b.running(), Some(OTHER));
}
