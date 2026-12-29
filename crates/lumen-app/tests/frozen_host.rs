//! B128: Apollo loses its Virtual display while it is frozen, and a `/resume` does not bring it back. A Stream started
//! again after such a freeze launches Desktop again; after a network outage, and for any other app, it resumes.
//! B143: so does a Stream that lives through a shorter freeze.

// Only a part of the mock is used here.
#[allow(dead_code)]
mod mock_host;

use std::sync::Arc;
use std::time::Duration;

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::session::{Session, SessionEvent, SessionSink, StreamRequest};
use lumen_decode::CpuFrame;
use lumen_proto::http::{App, HostKind};
use mock_host::{Info, MockHost};
use tokio::sync::mpsc;

/// The app that runs on the mock.
const RUNNING: u32 = 881448767;

struct Events(mpsc::UnboundedSender<SessionEvent>);

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        let _ = self.0.send(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {}
}

/// A Stream of the running app, called `title`, on `host` as an Apollo Host with the Virtual display.
fn request(host: &MockHost, title: &str) -> StreamRequest {
    let mut connected = host.connected.clone();
    connected.info.virtual_display_capable = Some(true);
    assert_eq!(connected.info.kind(), HostKind::Apollo);
    StreamRequest {
        connected,
        app: App {
            id: RUNNING,
            title: title.into(),
            hdr_supported: false,
            uuid: None,
            idx: None,
        },
        width: 1280,
        height: 720,
        fps: 60,
        bitrate_kbps: 10_000,
        codec: CodecChoice::H264,
        chroma: ChromaChoice::Yuv420,
        virtual_display: true,
        audio: false,
        display: None,
    }
}

type Start = fn(&tokio::runtime::Handle, StreamRequest, Arc<dyn SessionSink>) -> Session;

/// Starts the Stream with `start`, waits until it runs, and gives the requests the Host got.
async fn paths(host: &MockHost, request: StreamRequest, start: Start) -> Vec<String> {
    let (tx, mut events) = mpsc::unbounded_channel();
    let _session = start(&tokio::runtime::Handle::current(), request, Arc::new(Events(tx)));
    let event = tokio::time::timeout(Duration::from_secs(25), events.recv()).await;
    assert!(
        matches!(event, Ok(Some(SessionEvent::Started { .. }))),
        "the Stream starts again, got {event:?} after {:?}",
        host.paths()
    );
    host.paths()
}

#[tokio::test(flavor = "multi_thread")]
async fn desktop_is_launched_again_after_a_freeze() {
    let host = MockHost::start(&[Info::Silent, Info::Running], true);
    let paths = paths(&host, request(&host, "Desktop"), Session::start_after_silence).await;
    assert_eq!(paths, ["/serverinfo", "/serverinfo", "/cancel", "/launch"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn another_app_stays_open_after_a_freeze() {
    let host = MockHost::start(&[Info::Silent, Info::Running], true);
    let paths = paths(&host, request(&host, "Notepad"), Session::start_after_silence).await;
    assert_eq!(paths, ["/serverinfo", "/serverinfo", "/resume"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn desktop_without_the_virtual_display_is_resumed_after_a_freeze() {
    let host = MockHost::start(&[Info::Silent, Info::Running], true);
    let mut request = request(&host, "Desktop");
    request.virtual_display = false;
    let paths = paths(&host, request, Session::start_after_silence).await;
    assert_eq!(paths, ["/serverinfo", "/serverinfo", "/resume"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_answers_at_once_was_not_frozen() {
    let host = MockHost::start(&[Info::HangUp, Info::Running], true);
    let paths = paths(&host, request(&host, "Desktop"), Session::start_after_silence).await;
    assert_eq!(paths, ["/serverinfo", "/serverinfo", "/resume"]);
}

/// A new connect or a resize is not told that the Host fell silent.
#[tokio::test(flavor = "multi_thread")]
async fn an_ordinary_start_resumes_a_slow_host() {
    let host = MockHost::start(&[Info::Silent, Info::Running], true);
    let paths = paths(&host, request(&host, "Desktop"), Session::start).await;
    assert_eq!(paths, ["/serverinfo", "/serverinfo", "/resume"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_keeps_the_app_gets_a_resume() {
    let host = MockHost::start(&[Info::Silent, Info::Running], true);
    host.refuse_cancels(1);
    let paths = paths(&host, request(&host, "Desktop"), Session::start_after_silence).await;
    assert_eq!(paths, ["/serverinfo", "/serverinfo", "/cancel", "/resume"]);
}

/// A running Stream of the app `title`, once the Host resumed it.
async fn running(host: &MockHost, title: &str) -> (Session, mpsc::UnboundedReceiver<SessionEvent>) {
    let (tx, mut events) = mpsc::unbounded_channel();
    let session = Session::start(&tokio::runtime::Handle::current(), request(host, title), Arc::new(Events(tx)));
    assert!(matches!(next(&mut events).await, SessionEvent::Started { .. }));
    assert_eq!(host.paths(), ["/serverinfo", "/resume"]);
    (session, events)
}

/// The Stream's next event but statistics.
async fn next(events: &mut mpsc::UnboundedReceiver<SessionEvent>) -> SessionEvent {
    let next = async {
        loop {
            match events.recv().await.expect("the Stream says how it ended") {
                SessionEvent::Stats(_) => {}
                event => return event,
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(25), next).await.expect("an event in time")
}

/// Freezes the Host for less than the 4 s that lose a Stream.
async fn freeze_briefly(host: &MockHost) {
    host.freeze(true);
    tokio::time::sleep(Duration::from_millis(2500)).await;
    host.freeze(false);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_stream_launches_desktop_again_after_a_short_freeze() {
    let host = MockHost::start(&[Info::Running, Info::Free], true);
    let (_session, mut events) = running(&host, "Desktop").await;
    freeze_briefly(&host).await;
    let event = next(&mut events).await;
    assert!(matches!(event, SessionEvent::Started { .. }), "got {event:?}");
    assert_eq!(host.paths(), ["/serverinfo", "/resume", "/cancel", "/serverinfo", "/launch"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_stream_of_another_app_goes_on_after_a_short_freeze() {
    let host = MockHost::start(&[Info::Running], true);
    let (_session, mut events) = running(&host, "Notepad").await;
    freeze_briefly(&host).await;
    let quiet = tokio::time::timeout(Duration::from_secs(2), next(&mut events)).await;
    assert!(quiet.is_err(), "got {quiet:?}");
    assert_eq!(host.paths(), ["/serverinfo", "/resume"]);
}

/// The Stream is lost after 4 s, and the Host goes on before the next one asks it anything.
#[tokio::test(flavor = "multi_thread")]
async fn a_freeze_that_ends_as_the_stream_is_lost_is_remembered() {
    let host = MockHost::start(&[Info::Running], true);
    let (_session, mut events) = running(&host, "Desktop").await;
    host.freeze(true);
    let event = next(&mut events).await;
    assert!(matches!(event, SessionEvent::Dropped { .. }), "got {event:?}");
    host.freeze(false);
    let paths = paths(&host, request(&host, "Desktop"), Session::start_after_silence).await;
    assert_eq!(paths[2..], ["/serverinfo", "/cancel", "/launch"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_first_keeps_the_app_after_a_short_freeze_is_asked_again() {
    let host = MockHost::start(&[Info::Running], true);
    let (_session, mut events) = running(&host, "Desktop").await;
    host.refuse_cancels(3);
    freeze_briefly(&host).await;
    let event = next(&mut events).await;
    assert!(matches!(event, SessionEvent::Started { .. }), "got {event:?}");
    assert_eq!(host.paths()[2..], ["/cancel", "/cancel", "/cancel", "/serverinfo", "/cancel", "/launch"]);
}
