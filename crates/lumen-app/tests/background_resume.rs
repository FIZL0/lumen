//! A Stream whose phone showed another app for a while is there again on the way back (B71).

use std::time::{Duration, Instant, SystemTime};

use lumen_app::background::{Background, ENDED_BY_IT_WITHIN, GOES_ON_WITHIN, OnEnd, SessionNow};
use lumen_app::session::SessionEvent;

/// How the session ended on an iPhone after 2 min in the back: iOS had closed its sockets.
fn sockets_closed() -> SessionEvent {
    SessionEvent::Ended(Err("the video stream stopped".into()))
}

fn dropped() -> SessionEvent {
    SessionEvent::Dropped {
        stalled: Duration::from_secs(9),
    }
}

fn away_for(b: &mut Background, away: Duration, session: SessionNow) -> bool {
    let left = SystemTime::now();
    b.left(left);
    b.back(left + away, Instant::now(), session)
}

#[test]
fn after_ten_seconds_or_two_minutes_the_stream_starts_again_at_once() {
    for secs in [10, 120] {
        let mut b = Background::default();
        assert!(
            away_for(&mut b, Duration::from_secs(secs), SessionNow::Runs),
            "{secs} s"
        );
    }
}

#[test]
fn a_stream_that_ended_in_the_back_waits_for_the_front() {
    for end in [sockets_closed(), dropped()] {
        let mut b = Background::default();
        let left = SystemTime::now();
        b.left(left);
        assert_eq!(
            b.on_end(&end, false, Instant::now()),
            OnEnd::Wait,
            "{end:?}"
        );
        // However short it was: there is no session to go on with.
        assert!(b.back(
            left + Duration::from_secs(1),
            Instant::now(),
            SessionNow::Ended
        ));
    }
}

#[test]
fn after_a_moment_away_the_stream_goes_on() {
    let mut b = Background::default();
    let moment = GOES_ON_WITHIN - Duration::from_millis(1);
    assert!(!away_for(&mut b, moment, SessionNow::Runs));
}

#[test]
fn a_moment_away_that_closed_the_sockets_starts_the_stream_again_once() {
    let mut b = Background::default();
    assert!(!away_for(&mut b, Duration::from_secs(1), SessionNow::Runs));
    let now = Instant::now();
    assert_eq!(b.on_end(&sockets_closed(), false, now), OnEnd::StartAgain);
    assert_eq!(
        b.on_end(&sockets_closed(), false, now),
        OnEnd::AsUsual,
        "a Host that is gone"
    );
}

#[test]
fn an_end_long_after_the_way_back_is_as_usual() {
    let mut b = Background::default();
    assert!(!away_for(&mut b, Duration::from_secs(1), SessionNow::Runs));
    let later = Instant::now() + ENDED_BY_IT_WITHIN;
    assert_eq!(b.on_end(&dropped(), false, later), OnEnd::AsUsual);
}

#[test]
fn a_stream_started_again_that_fails_ends_as_usual() {
    let mut b = Background::default();
    assert!(away_for(&mut b, Duration::from_secs(120), SessionNow::Runs));
    assert_eq!(
        b.on_end(&sockets_closed(), false, Instant::now()),
        OnEnd::AsUsual
    );
}

#[test]
fn a_stream_the_person_ended_stays_ended() {
    let mut b = Background::default();
    b.left(SystemTime::now());
    assert_eq!(
        b.on_end(&SessionEvent::Ended(Ok(())), false, Instant::now()),
        OnEnd::AsUsual
    );
}

#[test]
fn a_clock_set_back_meanwhile_counts_as_long_away() {
    let mut b = Background::default();
    let left = SystemTime::now();
    b.left(left);
    assert!(b.back(
        left - Duration::from_secs(3600),
        Instant::now(),
        SessionNow::Runs
    ));
}

#[test]
fn opening_the_app_or_a_stream_never_in_the_back_changes_nothing() {
    let mut b = Background::default();
    assert!(!b.back(SystemTime::now(), Instant::now(), SessionNow::Runs));
    assert_eq!(b.on_end(&dropped(), false, Instant::now()), OnEnd::AsUsual);
}

#[test]
fn a_stream_still_ending_when_the_person_left_does_not_come_back() {
    let mut b = Background::default();
    assert!(!away_for(
        &mut b,
        Duration::from_secs(120),
        SessionNow::AskedToEnd
    ));
    b.left(SystemTime::now());
    assert_eq!(
        b.on_end(&sockets_closed(), true, Instant::now()),
        OnEnd::AsUsual
    );
}
