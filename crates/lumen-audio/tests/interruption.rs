//! When an interruption by the system (iOS: Siri, a phone call) makes the output reopen, and what the log says
//! about the output running.

use std::time::{Duration, Instant};

use lumen_audio::interruption::{Interruption, Pulse, SILENT_AFTER};

#[test]
fn the_output_reopens_when_an_interruption_ends_and_not_when_it_begins() {
    assert!(!Interruption::Began.reopens());
    for should_resume in [true, false] {
        assert!(Interruption::Ended { should_resume }.reopens());
    }
}

#[test]
fn the_pulse_tells_once_when_the_output_stops_and_runs_again() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let silent = SILENT_AFTER.as_millis() as u64;
    let mut pulse = Pulse::new(start);

    assert_eq!(pulse.check(0, at(10)), None, "too early to say");
    assert_eq!(pulse.check(5, at(100)), Some(true));
    assert_eq!(pulse.check(9, at(200)), None, "still running");
    assert_eq!(pulse.check(9, at(200 + silent - 1)), None);
    assert_eq!(pulse.check(9, at(200 + silent)), Some(false));
    assert_eq!(pulse.check(9, at(5000)), None, "said already");
    assert_eq!(pulse.check(10, at(5100)), Some(true));
}
