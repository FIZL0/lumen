//! A connect that fails after the Host started the app closes that app again (B123), and leaves alone one that ran
//! before it, or whose picture the person has seen.
#![cfg(not(any(target_os = "ios", target_os = "android")))]

// The parts of the mock for restarts and media ports are not used here.
#[allow(dead_code)]
mod mock_host;

use std::sync::Arc;
use std::time::Duration;

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::hosts::{self, Connected};
use lumen_app::lab::{Lab, LabStore, NewHost};
use lumen_app::session::{OpenDecoder, Session, SessionEvent, SessionSink, StreamRequest};
use lumen_decode::{
    ChromaFormat, ColorSpace, CpuFrame, CpuLayout, DecodeError, DecodedFrame, EncodedFrame,
    FrameFormat, VideoDecoder,
};
use lumen_proto::http::App;
use mock_host::{Info, MockHost};
use tokio::sync::mpsc;

/// A time no failing connect comes near.
const WAIT: Duration = Duration::from_secs(25);
/// The app that [`Info::Running`] says runs.
const RUNNING: u32 = 881448767;
/// The lab Host's Desktop.
const DESKTOP: u32 = 1;

struct Events(mpsc::UnboundedSender<SessionEvent>);

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        let _ = self.0.send(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {}
}

fn request(connected: Connected, app: u32, codec: CodecChoice) -> StreamRequest {
    StreamRequest {
        connected,
        app: App {
            id: app,
            title: "Desktop".into(),
            hdr_supported: false,
            uuid: None,
            idx: None,
        },
        width: 640,
        height: 480,
        fps: 30,
        bitrate_kbps: 5_000,
        codec,
        chroma: ChromaChoice::Yuv420,
        virtual_display: false,
        audio: false,
        display: None,
    }
}

/// Runs the Stream until it ends, and gives why it failed.
async fn failure(request: StreamRequest, open: OpenDecoder) -> String {
    let (tx, mut events) = mpsc::unbounded_channel();
    let runtime = tokio::runtime::Handle::current();
    let _session = Session::start_with_decoder(&runtime, request, Arc::new(Events(tx)), open);
    let end = async {
        loop {
            match events.recv().await.expect("the Stream's sink is alive") {
                SessionEvent::Started { .. } | SessionEvent::Stats(_) => {}
                end => return end,
            }
        }
    };
    match tokio::time::timeout(WAIT, end).await.expect("the Stream ends") {
        SessionEvent::Ended(Err(why)) => why,
        end => panic!("the connect fails, got {end:?}"),
    }
}

/// Asks the mock Host, which has no HEVC, for `app` in HEVC: refused at RTSP, as in R69.
async fn refused_at_rtsp(host: &MockHost, app: u32) {
    let request = request(host.connected.clone(), app, CodecChoice::Hevc);
    let why = failure(request, Arc::new(lumen_decode::open)).await;
    assert!(why.starts_with("RTSP: "), "{why}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_a_failed_connect_started_is_closed() {
    let host = MockHost::start(&[Info::Free, Info::Running], false);
    refused_at_rtsp(&host, RUNNING).await;
    assert_eq!(host.paths(), ["/serverinfo", "/launch", "/serverinfo", "/cancel"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_ran_before_the_failed_connect_stays_open() {
    let host = MockHost::start(&[Info::Running], true);
    refused_at_rtsp(&host, RUNNING).await;
    assert_eq!(host.paths(), ["/serverinfo", "/resume"]);
}

/// Serverinfo said that no app runs, but the Host refused the `/launch` because one does.
#[tokio::test(flavor = "multi_thread")]
async fn an_app_found_running_at_the_launch_stays_open() {
    let host = MockHost::start(&[Info::Free, Info::Running], true);
    refused_at_rtsp(&host, RUNNING).await;
    assert_eq!(host.paths(), ["/serverinfo", "/launch", "/resume"]);
}

/// `/cancel` closes whatever runs, so it is not sent once another app took the place of the one started.
#[tokio::test(flavor = "multi_thread")]
async fn another_app_that_runs_by_the_time_of_the_failure_stays_open() {
    let host = MockHost::start(&[Info::Free, Info::Running], false);
    refused_at_rtsp(&host, RUNNING + 1).await;
    assert_eq!(host.paths(), ["/serverinfo", "/launch", "/serverinfo"]);
}

/// A Host still taking a Stream down can refuse the first `/cancel`.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_cancel_is_sent_again() {
    let host = MockHost::start(&[Info::Free, Info::Running], false);
    host.refuse_cancels(1);
    refused_at_rtsp(&host, RUNNING).await;
    let asked = ["/serverinfo", "/launch", "/serverinfo", "/cancel", "/serverinfo", "/cancel"];
    assert_eq!(host.paths(), asked);
}

/// As after a drop before the first picture: the Stream started again resumes the app the first one launched.
#[tokio::test(flavor = "multi_thread")]
async fn the_app_is_closed_when_the_stream_started_again_fails_too() {
    let host = MockHost::start(&[Info::Free, Info::Running], false);
    let (tx, mut events) = mpsc::unbounded_channel();
    let first = request(host.connected.clone(), RUNNING, CodecChoice::H264);
    let session = Session::start(&tokio::runtime::Handle::current(), first, Arc::new(Events(tx)));
    let started = tokio::time::timeout(WAIT, events.recv()).await.expect("the Stream says something");
    assert!(matches!(started, Some(SessionEvent::Started { .. })), "got {started:?}");
    session.stop(false);
    while !matches!(events.recv().await.expect("the Stream ends"), SessionEvent::Ended(Ok(()))) {}

    refused_at_rtsp(&host, RUNNING).await;
    let asked = ["/serverinfo", "/launch", "/serverinfo", "/resume", "/serverinfo", "/cancel"];
    assert_eq!(host.paths(), asked);
}

/// Gives `pictures` pictures, then takes the decode thread down, which ends the Stream with an error.
struct DyingDecoder {
    pictures: usize,
    output: Option<DecodedFrame>,
}

impl VideoDecoder for DyingDecoder {
    fn backend(&self) -> &'static str {
        "dying"
    }
    fn is_hardware(&self) -> bool {
        false
    }
    fn send(&mut self, frame: &EncodedFrame<'_>) -> Result<(), DecodeError> {
        assert!(self.pictures > 0, "this decoder dies on purpose");
        self.pictures -= 1;
        self.output = Some(DecodedFrame::Cpu(CpuFrame {
            format: FrameFormat {
                width: 0,
                height: 0,
                chroma: ChromaFormat::Yuv420,
                bit_depth: 8,
                color_space: ColorSpace::Bt709,
                full_range: false,
            },
            layout: CpuLayout::I420,
            planes: Vec::new(),
            pts: Some(frame.pts),
        }));
        Ok(())
    }
    fn receive(&mut self) -> Result<Option<DecodedFrame>, DecodeError> {
        Ok(self.output.take())
    }
    fn flush(&mut self) -> Result<(), DecodeError> {
        Ok(())
    }
    fn reset(&mut self) {
        self.output = None;
    }
}

/// The app that runs on the UI lab's fake Host after a Stream there failed `pictures` pictures in.
async fn left_running_after(pictures: usize) -> Option<u32> {
    assert!(lumen_app::install_tls_provider());
    let dir = tempfile::tempdir().unwrap();
    let lab_store = LabStore::at(dir.path().join("lab"));
    let store = lab_store.app_store();
    let mut app = store.load().unwrap();
    store.save(&app).unwrap();
    let mut lab = Lab::open(lab_store, Arc::new(|| {})).unwrap();
    let new = NewHost { name: "office".into(), paired: true, ..NewHost::default() };
    let host = lab.add(&new, &store, &mut app).unwrap();
    let saved = app.host(&host).unwrap().clone();
    let connected = hosts::connect(&store, &app, &saved).await.expect("connects");

    let open: OpenDecoder = Arc::new(move |_| Ok(Box::new(DyingDecoder { pictures, output: None })));
    failure(request(connected.clone(), DESKTOP, CodecChoice::H264), open.clone()).await;
    if pictures > 0 {
        // The Stream started again on the same connection fails before a picture of its own.
        failure(request(connected, DESKTOP, CodecChoice::Hevc), open).await;
    }
    lab.fake(&host).unwrap().running_app()
}

/// The window calls it a failed connect until the first picture, also once the Stream was set up.
#[tokio::test(flavor = "multi_thread")]
async fn the_app_is_closed_when_the_stream_fails_before_its_first_picture() {
    assert_eq!(left_running_after(0).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_stays_open_when_the_stream_fails_after_a_picture() {
    assert_eq!(left_running_after(1).await, Some(DESKTOP));
}
