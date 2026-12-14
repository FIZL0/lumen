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
fn an_underrun_now_and_then_is_left_to_the_backend() {
    let mut gate = ErrorGate::new();
    let t0 = Instant::now();
    for i in 0..60u64 {
        // One underrun every two seconds for two minutes: cpal recovers these itself.
        let a = gate.on_error(ErrorKind::Underrun, t0 + Duration::from_secs(2 * i));
        assert!(!a.reopen, "underrun {i} asked a reopen");
    }
}

#[test]
fn a_lost_device_is_reopened_at_once() {
    let mut gate = ErrorGate::new();
    let a = gate.on_error(ErrorKind::DeviceGone, Instant::now());
    assert!(a.reopen);
    assert_eq!(a.log, Some(0));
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
