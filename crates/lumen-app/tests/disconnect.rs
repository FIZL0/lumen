//! Disconnect (F90): out of the Stream with the Host's app left open, so the next Stream resumes it. End Stream
//! closes the app. The actions of the Key combos, run against the mock Host as the shell runs them, and the Edge menu's
//! button.

mod mock_host;

use std::sync::Arc;
use std::time::Duration;

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::leave::Leave;
use lumen_app::session::{AfterStream, Session, SessionEvent, SessionSink, StreamRequest};
use lumen_app::shell::phone_shots;
use lumen_decode::CpuFrame;
use lumen_input::{Action, Bindings, Key};
use lumen_proto::http::App;
use mock_host::{Info, MockHost};
use tokio::sync::mpsc;

struct Events(mpsc::UnboundedSender<SessionEvent>);

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        let _ = self.0.send(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {}
}

/// The Stream's next event that is not its statistics.
async fn next(events: &mut mpsc::UnboundedReceiver<SessionEvent>) -> SessionEvent {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(25), events.recv())
            .await
            .expect("the Stream says something")
            .expect("the Stream's sink is alive");
        if !matches!(event, SessionEvent::Stats(_)) {
            return event;
        }
    }
}

/// Streams from `host` until the person runs `action`.
async fn stream_until(host: &MockHost, action: Action) {
    let request = StreamRequest {
        connected: host.connected.clone(),
        app: App {
            id: 881448767,
            title: "Desktop".into(),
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
        virtual_display: false,
        audio: false,
        display: None,
    };
    let (tx, mut events) = mpsc::unbounded_channel();
    let runtime = tokio::runtime::Handle::current();
    let session = Session::start(&runtime, request, Arc::new(Events(tx)));
    let started = next(&mut events).await;
    assert!(matches!(started, SessionEvent::Started { .. }), "got {started:?}");
    let leave = Leave::by(action).expect("a way out of the Stream");
    session.stop(leave.quits_app());
    assert_eq!(next(&mut events).await, SessionEvent::Ended(Ok(())));
}

#[tokio::test(flavor = "multi_thread")]
async fn disconnect_keeps_the_app_open_and_the_next_stream_resumes_it() {
    let host = MockHost::start(&[Info::Free, Info::Running], false);
    let action = Bindings::default().action_for(Key::D).expect("D has a Key combo");
    assert_eq!(action, Action::Disconnect);
    stream_until(&host, action).await;
    assert_eq!(host.paths(), ["/serverinfo", "/launch"], "no /cancel");

    stream_until(&host, action).await;
    assert_eq!(
        host.paths(),
        ["/serverinfo", "/launch", "/serverinfo", "/resume"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn end_stream_still_closes_the_app() {
    let host = MockHost::start(&[Info::Free], false);
    let action = Bindings::default().action_for(Key::Q).expect("Q has a Key combo");
    stream_until(&host, action).await;
    assert_eq!(host.paths(), ["/serverinfo", "/launch", "/cancel"]);
}

#[test]
fn the_edge_menu_has_a_disconnect_button() {
    for size in [egui::vec2(393.0, 852.0), egui::vec2(852.0, 393.0)] {
        assert_eq!(
            phone_shots::edge_menu_action(size, "Disconnect"),
            Some(Action::Disconnect),
            "at {size:?}"
        );
    }
}

#[test]
fn a_stream_dropped_while_the_person_leaves_does_not_start_again() {
    let dropped = SessionEvent::Dropped { stalled: Duration::from_secs(6) };
    for leave in [Leave::End, Leave::Disconnect] {
        assert_eq!(leave.after(&dropped), AfterStream::End(None));
        assert_eq!(leave.after(&SessionEvent::Ended(Ok(()))), AfterStream::End(None));
    }
}

#[test]
fn only_end_stream_and_disconnect_leave_the_stream() {
    let ways: Vec<_> = Action::ALL
        .into_iter()
        .filter_map(|a| Leave::by(a).map(|l| (a, l.quits_app())))
        .collect();
    assert_eq!(ways, [(Action::Quit, true), (Action::Disconnect, false)]);
}
