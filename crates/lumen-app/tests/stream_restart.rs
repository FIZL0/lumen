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
