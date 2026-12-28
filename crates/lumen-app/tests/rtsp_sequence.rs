//! A connect that asks the Host again over RTSP with the same key (B125): AES-GCM is only safe while no two messages
//! share a key and a sequence number, so the numbers go on over the tries.
#![cfg(not(any(target_os = "ios", target_os = "android")))]

// The parts of the mock for restarts, refused `/cancel`s and media ports are not used here.
#[allow(dead_code)]
mod mock_host;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::session::{SCM_HEVC, Session, SessionEvent, SessionSink, StreamRequest};
use lumen_decode::CpuFrame;
use lumen_proto::http::App;
use mock_host::{Info, MockHost};
use tokio::sync::mpsc;

const WAIT: Duration = Duration::from_secs(25);

struct Events(mpsc::UnboundedSender<SessionEvent>);

impl SessionSink for Events {
    fn event(&self, event: SessionEvent) {
        let _ = self.0.send(event);
    }
    fn frame(&self, _frame: CpuFrame, _times: FrameTimes) {}
}

/// Connects to a mock Host that lists HEVC but does not offer it at RTSP, over encrypted RTSP, until the Stream starts.
async fn connect(refused_announces: usize, codec: CodecChoice, chroma: ChromaChoice) -> MockHost {
    let host = MockHost::start(&[Info::Free], false);
    host.hold_pending_session(Duration::from_secs(60));
    host.refuse_announces(refused_announces);
    let mut connected = host.connected.clone();
    connected.info.codec_mode_support |= SCM_HEVC;
    let request = StreamRequest {
        connected,
        app: App { id: 881448767, title: "Desktop".into(), hdr_supported: false, uuid: None, idx: None },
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
    let (tx, mut events) = mpsc::unbounded_channel();
    let _session = Session::start(&tokio::runtime::Handle::current(), request, Arc::new(Events(tx)));
    let event = tokio::time::timeout(WAIT, events.recv())
        .await
        .expect("the Stream says something in time")
        .expect("the Stream's sink is alive");
    assert!(matches!(event, SessionEvent::Started { .. }), "got {event:?}");
    host
}

/// The method and sequence number of each message; fails when a number comes twice.
fn numbered_once(host: &MockHost) -> Vec<String> {
    let mut seen = HashSet::new();
    let sent: Vec<(u32, String)> = host
        .sealed()
        .into_iter()
        .map(|(seq, message)| {
            let method = message.split(|b| *b == b' ').next().unwrap();
            (seq, String::from_utf8(method.to_vec()).unwrap())
        })
        .collect();
    for (seq, method) in &sent {
        assert!(seen.insert(*seq), "{method} uses sequence number {seq} again: {sent:?}");
    }
    sent.into_iter().map(|(_, method)| method).collect()
}

/// macOS asks for no 4:4:4 in H.264.
#[cfg(not(target_os = "macos"))]
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_444_and_the_420_after_it_share_no_sequence_number() {
    let host = connect(1, CodecChoice::H264, ChromaChoice::Auto).await;
    let announced = host.announced();
    assert_eq!(announced.len(), 2, "4:4:4, then 4:2:0");
    assert_ne!(announced[0], announced[1]);
    let methods = numbered_once(&host);
    assert_eq!(methods.iter().filter(|m| *m == "ANNOUNCE").count(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn h264_after_a_missing_hevc_shares_no_sequence_number() {
    let host = connect(0, CodecChoice::Auto, ChromaChoice::Yuv420).await;
    let methods = numbered_once(&host);
    assert_eq!(methods.iter().filter(|m| *m == "DESCRIBE").count(), 2, "HEVC, then H.264");
}
