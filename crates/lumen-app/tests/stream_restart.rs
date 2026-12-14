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
