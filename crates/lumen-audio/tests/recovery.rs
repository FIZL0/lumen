//! The output's error gate: a flood of device errors gives a few log lines and one reopen.

use std::time::{Duration, Instant};

use lumen_audio::recovery::{ErrorGate, ErrorKind, LOG_EVERY, STUCK_ERRORS};

/// What cpal's ALSA loop does after an underrun on PipeWire: POLLERR every few microseconds.
#[test]
fn pollerr_flood_logs_a_few_lines_and_asks_one_reopen() {
    let mut gate = ErrorGate::new();
    let t0 = Instant::now();
    let mut logs = 0;
    let mut reopens = 0;
    // 3 s at one error every 30 µs: about 100k errors, as F10's live check saw.
    let mut t = Duration::ZERO;
    while t < Duration::from_secs(3) {
        let a = gate.on_error(ErrorKind::Other, t0 + t);
        logs += usize::from(a.log.is_some());
        reopens += usize::from(a.reopen);
        t += Duration::from_micros(30);
    }
    assert_eq!(logs, 1, "one line per LOG_EVERY");
    assert_eq!(reopens, 1, "the reopen is asked once until it happens");
    assert!(gate.reopen_pending());
}

#[test]
fn reopen_comes_after_stuck_errors_within_a_second() {
    let mut gate = ErrorGate::new();
    let t0 = Instant::now();
    for i in 0..STUCK_ERRORS - 1 {
        let a = gate.on_error(ErrorKind::Other, t0 + Duration::from_millis(u64::from(i)));
        assert!(!a.reopen);
    }
    let a = gate.on_error(ErrorKind::Other, t0 + Duration::from_millis(100));
    assert!(a.reopen);
}

#[test]
fn underruns_are_left_to_the_backend() {
    let mut gate = ErrorGate::new();
    let t0 = Instant::now();
    let mut logs = 0;
    for i in 0..1000u64 {
        // 100 underruns a second under heavy load: cpal recovers each one itself.
        let a = gate.on_error(ErrorKind::Underrun, t0 + Duration::from_millis(10 * i));
        assert!(!a.reopen, "underrun {i} asked a reopen");
        logs += usize::from(a.log.is_some());
    }
    assert_eq!(logs, 2, "10 s of underruns log one line per LOG_EVERY");
}

#[test]
fn the_next_log_line_counts_the_errors_not_shown() {
    let mut gate = ErrorGate::new();
    let t0 = Instant::now();
    assert_eq!(gate.on_error(ErrorKind::Other, t0).log, Some(0));
    for i in 1..=41u64 {
        assert_eq!(gate.on_error(ErrorKind::Other, t0 + Duration::from_millis(i)).log, None);
    }
    assert_eq!(gate.on_error(ErrorKind::Other, t0 + LOG_EVERY).log, Some(41));
}

#[test]
fn a_stream_that_breaks_again_after_a_reopen_is_reopened_again() {
    let mut gate = ErrorGate::new();
    let t0 = Instant::now();
    let flood = |gate: &mut ErrorGate, from: Duration| {
        (0..100u64)
            .filter(|i| {
                gate.on_error(ErrorKind::Other, t0 + from + Duration::from_micros(*i))
                    .reopen
            })
            .count()
    };
    assert_eq!(flood(&mut gate, Duration::ZERO), 1);
    // No reopen yet: the flood goes on and asks nothing more.
    assert_eq!(flood(&mut gate, Duration::from_millis(500)), 0);
    gate.reopened();
    assert!(!gate.reopen_pending());
    assert_eq!(flood(&mut gate, Duration::from_secs(2)), 1);
}
