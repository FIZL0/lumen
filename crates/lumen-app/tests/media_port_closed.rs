//! A running Stream goes on when the Host's video or audio port is closed for a moment (B103): `link_watch`, on the
//! control stream, decides when the Host has been gone too long.

// The parts of the mock for restarts are not used here.
#[allow(dead_code)]
mod mock_host;

use std::sync::Arc;
use std::time::Duration;

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::session::{Session, SessionEvent, SessionSink, StreamRequest};
use lumen_decode::CpuFrame;
use lumen_proto::http::App;
use lumen_proto::video::PING_INTERVAL;
use mock_host::{Info, MediaPort, MockHost};
use tokio::sync::mpsc;

/// A time no working Stream comes near.
const WAIT: Duration = Duration::from_secs(25);

struct Events(mpsc::UnboundedSender<SessionEvent>);

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        let _ = self.0.send(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {}
}

fn request(host: &MockHost) -> StreamRequest {
    StreamRequest {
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
    }
}

/// Starts a Stream, closes one media port for a few pings, opens it again, and checks that the Stream runs on and
/// pings that port again.
async fn assert_goes_on(port: fn(&MockHost) -> &MediaPort) {
    let host = MockHost::start(&[Info::Free], false);
    let port = port(&host);
    let (tx, mut events) = mpsc::unbounded_channel();
    let runtime = tokio::runtime::Handle::current();
    let _session = Session::start(&runtime, request(&host), Arc::new(Events(tx)));
    let started = tokio::time::timeout(WAIT, events.recv()).await.expect("the Stream says something");
    assert!(matches!(started, Some(SessionEvent::Started { .. })), "got {started:?}");
    assert!(port.pinged_within(WAIT).await, "the Stream pings the open port");

    port.close();
    tokio::time::sleep(PING_INTERVAL * 3).await;
    port.open_again().await;

    let pinged = port.pinged_within(PING_INTERVAL * 10).await;
    while let Ok(event) = events.try_recv() {
        assert!(matches!(event, SessionEvent::Stats(_)), "the Stream goes on, got {event:?}");
    }
    assert!(pinged, "the Stream pings the port again");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stream_goes_on_after_its_video_port_was_closed() {
    assert_goes_on(|host| &host.video).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stream_goes_on_after_its_audio_port_was_closed() {
    assert_goes_on(|host| &host.audio).await;
}
