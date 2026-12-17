//! B29: the reason lumen gives when it starts a Stream again after the Host stopped answering. A Host that
//! restarts (or a link that breaks) while lumen keeps running gets a Host-side reason, never "this computer was
//! too busy"; only a Host that went quiet right after lumen itself did not run for long is blamed on this computer.

use std::time::{Duration, Instant};

use lumen_app::session::{dropped_while_busy, lost_stream_message};
use lumen_app::stats::StatusNotice;
use lumen_proto::link_watch::{LinkState, LinkWatch};

const MS: Duration = Duration::from_millis(1);

/// One poll at `now`, hearing from the Host when `hears` says so.
fn poll(watch: &mut LinkWatch, now: Instant, hears: bool) -> LinkState {
    let state = watch.poll(now);
    watch.heard(hears, now);
    state
}

/// The Host talks for 2 s, then restarts and says nothing. lumen keeps running, but like a phone's control thread
/// it comes round late now and then: a `slow` gap after every `fast` of millisecond polls. Returns the `stalled`
/// the lost Stream is reported with.
fn host_restarts_while_lumen_runs(slow: Duration, fast: Duration) -> Duration {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    for _ in 0..2000 {
        now += MS;
        assert_eq!(poll(&mut watch, now, true), LinkState::Fine);
    }
    let gone = now;
    while now - gone < Duration::from_secs(30) {
        now += slow;
        if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
            return stalled;
        }
        let end = now + fast;
        while now < end {
            now += MS;
            if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
                return stalled;
            }
        }
    }
    panic!("the Host that restarted was never reported");
}

fn assert_host_side(stalled: Duration) {
    assert!(
        !dropped_while_busy(stalled),
        "a Host that restarted while lumen ran is blamed on this computer (stalled {stalled:?})"
    );
    let why = lost_stream_message(stalled);
    assert!(!why.contains("busy"), "{why}");
    assert!(why.contains("restarted"), "{why}");
    let notice = StatusNotice::restart(stalled);
    assert!(!notice.text().contains("busy"), "{}", notice.text());
    assert!(notice.text().contains("Host stopped answering"), "{}", notice.text());
}

/// The late polls add up to over 3 s (60 ms late after every 40 ms of running, for 5 s), then lumen polls on time
/// while the Host stays silent: lumen ran for much of that time, so the Host went away by itself.
#[test]
fn late_polls_then_a_silent_host_is_host_side() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    for _ in 0..2000 {
        now += MS;
        assert_eq!(poll(&mut watch, now, true), LinkState::Fine);
    }
    let gone = now;
    while now - gone < Duration::from_secs(5) {
        now += Duration::from_millis(60);
        assert_eq!(poll(&mut watch, now, false), LinkState::Fine);
        for _ in 0..40 {
            now += MS;
            assert_eq!(poll(&mut watch, now, false), LinkState::Fine);
        }
    }
    let stalled = loop {
        now += MS;
        if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
            break stalled;
        }
    };
    assert_host_side(stalled);
}

/// What B18 is for still holds: lumen not running for 6 s, then a Host that stays quiet, is this computer's.
#[test]
fn a_host_that_goes_quiet_after_a_long_stall_is_this_computers() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    for _ in 0..2000 {
        now += MS;
        poll(&mut watch, now, true);
    }
    now += Duration::from_secs(6);
    poll(&mut watch, now, false);
    let stalled = loop {
        now += MS;
        if let LinkState::Lost { stalled } = poll(&mut watch, now, false) {
            break stalled;
        }
    };
    assert!(dropped_while_busy(stalled), "{stalled:?}");
    assert!(lost_stream_message(stalled).contains("too busy"));
    assert!(StatusNotice::restart(stalled).text().contains("too busy"));
}

#[test]
fn a_host_restart_while_lumen_polls_steadily_is_host_side() {
    assert_host_side(host_restarts_while_lumen_runs(MS, Duration::from_millis(10)));
}

/// What T56 saw on the iPhone: the Host restarted, lumen polled on with some late polls (60 ms here, half the
/// time), and the late polls added up to over 3 s before the Host had been silent for 4 s of lumen's running time.
#[test]
fn a_host_restart_with_late_polls_is_host_side() {
    assert_host_side(host_restarts_while_lumen_runs(
        Duration::from_millis(60),
        Duration::from_millis(60),
    ));
}
