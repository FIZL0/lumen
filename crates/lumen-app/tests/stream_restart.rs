//! The restart decision after a Stream ends: a Stream the Host dropped because this computer was too busy is
//! started again, a few times at most; every other end goes back to the Hosts screen.

use std::time::{Duration, Instant};

use lumen_app::session::{
    AfterStream, MAX_RESTARTS, RESTART_WINDOW, SessionEvent, StreamRestarts, lost_stream_message,
};

fn dropped() -> SessionEvent {
    SessionEvent::Dropped {
        stalled: Duration::from_secs(6),
    }
}

#[test]
fn a_busy_drop_starts_the_stream_again() {
    let mut r = StreamRestarts::new();
    assert_eq!(
        r.after(&dropped(), Instant::now()),
        Some(AfterStream::Restart)
    );
}

#[test]
fn other_ends_go_back_to_the_hosts_screen() {
    let mut r = StreamRestarts::new();
    let now = Instant::now();
    assert_eq!(
        r.after(&SessionEvent::Ended(Ok(())), now),
        Some(AfterStream::End(None))
    );
    let why = "the Host ended the Stream: Graceful".to_string();
    assert_eq!(
        r.after(&SessionEvent::Ended(Err(why.clone())), now),
        Some(AfterStream::End(Some(why)))
    );
}

#[test]
fn events_that_do_not_end_the_stream_decide_nothing() {
    let mut r = StreamRestarts::new();
    let started = SessionEvent::Started {
        width: 1280,
        height: 720,
        codec: lumen_proto::rtsp::VideoCodec::H264,
        decoder: "software".into(),
        pen_touch: true,
    };
    assert_eq!(r.after(&started, Instant::now()), None);
}

#[test]
fn a_computer_that_stays_busy_gets_the_reason_after_a_few_restarts() {
    let mut r = StreamRestarts::new();
    let t0 = Instant::now();
    for i in 0..MAX_RESTARTS {
        let at = t0 + Duration::from_secs(10 * i as u64);
        assert_eq!(
            r.after(&dropped(), at),
            Some(AfterStream::Restart),
            "drop {i}"
        );
    }
    let at = t0 + Duration::from_secs(10 * MAX_RESTARTS as u64);
    assert_eq!(
        r.after(&dropped(), at),
        Some(AfterStream::End(Some(lost_stream_message(
            Duration::from_secs(6)
        ))))
    );
}

#[test]
fn restarts_long_ago_do_not_count() {
    let mut r = StreamRestarts::new();
    let t0 = Instant::now();
    for _ in 0..MAX_RESTARTS {
        assert!(r.after_busy_drop(t0));
    }
    assert!(!r.after_busy_drop(t0 + Duration::from_secs(1)));
    assert!(r.after_busy_drop(t0 + RESTART_WINDOW));
}

// B21: the busy-restart status stays readable after the new Stream's picture is back.

use lumen_app::stats::{NOTICE_FOR, StatsLevel, StatusNotice, overlay_lines, with_notice};

const CODEC: &str = "1280x720 H.264 (software)";

/// The overlay's lines as the App shell draws them: stats off (the default), the Stream's status, and the
/// notice while it shows.
fn lines(started: bool, status: &str, notice: &StatusNotice, now: Instant) -> Vec<String> {
    let showing = notice.showing(now).then(|| notice.text());
    with_notice(
        overlay_lines(StatsLevel::Off, None, status, CODEC, 0, started),
        showing,
    )
}

#[test]
fn the_busy_restart_status_shows_until_the_picture_is_back() {
    let notice = StatusNotice::busy_restart();
    let t0 = Instant::now();
    // While the Stream is set up again, the status is the notice's text: one line, not two.
    let before = lines(false, notice.text(), &notice, t0 + Duration::from_secs(30));
    assert_eq!(before, vec![notice.text().to_string()]);
    assert!(before[0].contains("too busy"));
}

#[test]
fn the_busy_restart_status_stays_a_few_seconds_after_the_picture_is_back() {
    let mut notice = StatusNotice::busy_restart();
    let back = Instant::now();
    notice.picture_back(back);
    // The new Stream's start sets the status to its codec, which the default overlay does not show: without
    // the notice the overlay would be empty here (the bug: the message was on screen for about 0.3 s).
    assert!(overlay_lines(StatsLevel::Off, None, CODEC, CODEC, 0, true).is_empty());
    for after in [
        Duration::ZERO,
        Duration::from_secs(2),
        NOTICE_FOR - Duration::from_millis(1),
    ] {
        let shown = lines(true, CODEC, &notice, back + after);
        assert_eq!(shown.len(), 1, "{after:?}: {shown:?}");
        assert!(shown[0].contains("too busy"), "{after:?}: {shown:?}");
    }
    assert!(NOTICE_FOR >= Duration::from_secs(2));
    assert!(lines(true, CODEC, &notice, back + NOTICE_FOR).is_empty());
    assert_eq!(notice.until(), Some(back + NOTICE_FOR));
}

#[test]
fn the_busy_restart_status_sits_on_top_of_the_stats() {
    let mut notice = StatusNotice::busy_restart();
    let back = Instant::now();
    notice.picture_back(back);
    let showing = notice.showing(back).then(|| notice.text());
    let shown = with_notice(
        overlay_lines(StatsLevel::Full, None, CODEC, CODEC, 20_000, true),
        showing,
    );
    assert!(shown[0].contains("too busy"), "{shown:?}");
    assert!(shown[1].starts_with(CODEC), "{shown:?}");
}

#[test]
fn a_second_start_does_not_keep_the_notice_longer() {
    let mut notice = StatusNotice::busy_restart();
    let back = Instant::now();
    notice.picture_back(back);
    notice.picture_back(back + Duration::from_secs(4));
    assert_eq!(notice.until(), Some(back + NOTICE_FOR));
}

// B47: a Stream set up again after a Host freeze asks whether the app still runs, and resumes it.

mod mock_host;

use std::sync::Arc;

use lumen_app::config::{ChromaChoice, CodecChoice};
use lumen_app::frame_times::FrameTimes;
use lumen_app::session::{Session, SessionSink, StreamRequest};
use lumen_decode::CpuFrame;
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

/// Starts a Stream on `host`, as the window does after a drop: with the server info from connect time.
fn start_stream(host: &MockHost) -> (Session, mpsc::UnboundedReceiver<SessionEvent>) {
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
    let (tx, rx) = mpsc::unbounded_channel();
    let runtime = tokio::runtime::Handle::current();
    (Session::start(&runtime, request, Arc::new(Events(tx))), rx)
}

/// The Stream's next event, within a time no working setup comes near.
async fn next(events: &mut mpsc::UnboundedReceiver<SessionEvent>) -> SessionEvent {
    tokio::time::timeout(Duration::from_secs(25), events.recv())
        .await
        .expect("the Stream says something")
        .expect("the Stream's sink is alive")
}

/// Starts a Stream on `host` and checks that it runs: it starts, and still sends statistics after.
async fn assert_streams(host: &MockHost) {
    let (_session, mut events) = start_stream(host);
    let started = next(&mut events).await;
    assert!(
        matches!(started, SessionEvent::Started { .. }),
        "the Stream starts again, got {started:?} after {:?}",
        host.paths()
    );
    let running = next(&mut events).await;
    assert!(
        matches!(running, SessionEvent::Stats(_)),
        "the Stream continues, got {running:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_answers_after_a_freeze_gets_a_resume() {
    let host = MockHost::start(&[Info::Silent, Info::Running], true);
    assert_streams(&host).await;
    assert_eq!(host.paths(), ["/serverinfo", "/serverinfo", "/resume"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_hangs_up_a_few_times_gets_a_resume() {
    let host = MockHost::start(&[Info::HangUp, Info::HangUp, Info::Running], true);
    assert_streams(&host).await;
    assert_eq!(host.paths().last().unwrap(), "/resume");
    assert!(!host.paths().contains(&"/launch".to_string()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_launch_refused_for_a_running_app_becomes_a_resume() {
    let host = MockHost::start(&[Info::Free], true);
    assert_streams(&host).await;
    assert_eq!(host.paths(), ["/serverinfo", "/launch", "/resume"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_with_no_app_running_gets_a_launch() {
    let host = MockHost::start(&[Info::Free], false);
    assert_streams(&host).await;
    assert_eq!(host.paths(), ["/serverinfo", "/launch"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_that_refuses_this_client_ends_the_stream_at_once() {
    let host = MockHost::start(&[Info::Unpaired], true);
    let (_session, mut events) = start_stream(&host);
    let end = next(&mut events).await;
    assert!(
        matches!(&end, SessionEvent::Ended(Err(why)) if why.contains("not authorized")),
        "got {end:?}"
    );
    assert_eq!(host.paths(), ["/serverinfo"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn ending_the_stream_while_the_host_is_silent_starts_nothing() {
    let host = MockHost::start(&[Info::Silent], true);
    let (session, mut events) = start_stream(&host);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let asked = Instant::now();
    session.stop(false);
    assert_eq!(next(&mut events).await, SessionEvent::Ended(Ok(())));
    assert!(asked.elapsed() < Duration::from_secs(2));
    assert!(host.paths().iter().all(|p| p == "/serverinfo"));
}
