//! Trying again right after a connect that failed at RTSP (B124): the Host still holds the first try's session, with
//! its key, and ignores the new one until it lets go. The second try waits for that.
#![cfg(not(any(target_os = "ios", target_os = "android")))]

// The parts of the mock for restarts and media ports are not used here.
#[allow(dead_code)]
mod mock_host;

use std::sync::Arc;
use std::time::{Duration, Instant};

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::session::{Session, SessionEvent, SessionSink, StreamRequest};
use lumen_decode::CpuFrame;
use lumen_proto::http::App;
use mock_host::{Info, MockHost};
use tokio::sync::mpsc;

const WAIT: Duration = Duration::from_secs(25);
/// The app that [`Info::Running`] says runs.
const RUNNING: u32 = 881448767;

struct Events(mpsc::UnboundedSender<SessionEvent>);

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        let _ = self.0.send(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {}
}

/// Starts a Stream on the mock Host, which has no HEVC.
fn start(
    host: &MockHost,
    codec: CodecChoice,
    chroma: ChromaChoice,
) -> (Session, mpsc::UnboundedReceiver<SessionEvent>) {
    let request = StreamRequest {
        connected: host.connected.clone(),
        app: App {
            id: RUNNING,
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
        chroma,
        virtual_display: false,
        audio: false,
        display: None,
    };
    let (tx, events) = mpsc::unbounded_channel();
    let session = Session::start(&tokio::runtime::Handle::current(), request, Arc::new(Events(tx)));
    (session, events)
}

async fn next(events: &mut mpsc::UnboundedReceiver<SessionEvent>) -> SessionEvent {
    tokio::time::timeout(WAIT, events.recv())
        .await
        .expect("the Stream says something in time")
        .expect("the Stream's sink is alive")
}

/// A Host that keeps a session for `hold`, right after a connect to it failed at RTSP.
async fn host_after_a_failed_connect(hold: Duration) -> MockHost {
    let host = MockHost::start(&[Info::Free, Info::Running, Info::Free, Info::Running], false);
    host.hold_pending_session(hold);
    let (_session, mut events) = start(&host, CodecChoice::Hevc, ChromaChoice::Yuv420);
    match next(&mut events).await {
        SessionEvent::Ended(Err(why)) => assert!(why.contains("does not offer the HEVC"), "{why}"),
        event => panic!("the first try fails, got {event:?}"),
    }
    host
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_try_works_once_the_host_lets_go_of_the_first() {
    let host = host_after_a_failed_connect(Duration::from_secs(2)).await;
    let (_session, mut events) = start(&host, CodecChoice::H264, ChromaChoice::Yuv420);
    let event = next(&mut events).await;
    assert!(matches!(event, SessionEvent::Started { .. }), "got {event:?}");
    // The Host ignored the second `/launch`, so its key is given again with a `/resume`.
    let asked = host.paths();
    assert_eq!(asked[4..], ["/serverinfo", "/launch", "/resume"]);
}

/// Between the ignored `/launch` and the first RTSP message.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_try_works_when_the_host_lets_go_at_once() {
    let host = host_after_a_failed_connect(Duration::from_secs(60)).await;
    host.let_go_at_next_request();
    let (_session, mut events) = start(&host, CodecChoice::H264, ChromaChoice::Yuv420);
    let event = next(&mut events).await;
    assert!(matches!(event, SessionEvent::Started { .. }), "got {event:?}");
    assert_eq!(host.paths()[4..], ["/serverinfo", "/launch", "/resume"]);
}

/// The held session is no refusal of 4:4:4.
#[cfg(not(target_os = "macos"))]
#[tokio::test(flavor = "multi_thread")]
async fn a_second_try_keeps_its_chroma() {
    let host = host_after_a_failed_connect(Duration::from_secs(2)).await;
    let (_session, mut events) = start(&host, CodecChoice::H264, ChromaChoice::Auto);
    let event = next(&mut events).await;
    assert!(matches!(event, SessionEvent::Started { .. }), "got {event:?}");
    let announced = host.announced();
    assert_eq!(announced.len(), 1);
    assert!(announced[0].contains("a=x-ss-video[0].chromaSamplingType:1"), "{}", announced[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_person_can_end_the_wait() {
    let host = host_after_a_failed_connect(Duration::from_secs(60)).await;
    let (session, mut events) = start(&host, CodecChoice::H264, ChromaChoice::Yuv420);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let since = Instant::now();
    session.stop(true);
    let event = next(&mut events).await;
    assert!(matches!(event, SessionEvent::Ended(Ok(()))), "got {event:?}");
    assert!(since.elapsed() < Duration::from_secs(5), "ended after {:?}", since.elapsed());
    assert_eq!(host.paths().last().unwrap(), "/cancel");
}
