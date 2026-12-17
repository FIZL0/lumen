//! B18: after all of lumen was starved of CPU long enough for the Host to drop the Stream, the control stream
//! reports the lost Stream within a few seconds, instead of showing no picture until ENet's 10 s timeout.
//! A Host that answers after the stall is left alone. B26: a network outage without a stall (a link change) is
//! reported once the Host stays silent for HOST_SILENT while lumen runs.

use std::time::{Duration, Instant};

use lumen_proto::link_watch::{HOST_SILENT, LinkState, LinkWatch, SILENCE_AFTER_STALL};

const MS: Duration = Duration::from_millis(1);

/// Polls every millisecond for `length`, hearing from the Host when `hears` says so; returns the first state
/// that is not Fine, with the time it came.
fn run(
    watch: &mut LinkWatch,
    now: &mut Instant,
    length: Duration,
    hears: bool,
) -> Option<(LinkState, Instant)> {
    let end = *now + length;
    while *now < end {
        *now += MS;
        let state = watch.poll(*now);
        watch.heard(hears, *now);
        if state != LinkState::Fine {
            return Some((state, *now));
        }
    }
    None
}

/// One poll after a gap of `gap`, hearing from the Host in that same poll when `hears` says so.
fn stall(watch: &mut LinkWatch, now: &mut Instant, gap: Duration, hears: bool) -> LinkState {
    *now += gap;
    let state = watch.poll(*now);
    watch.heard(hears, *now);
    state
}

#[test]
fn a_6_s_stall_and_a_silent_host_is_a_lost_stream() {
    let start = Instant::now();
    let mut now = start;
    let mut watch = LinkWatch::new(now);
    assert_eq!(
        run(&mut watch, &mut now, Duration::from_secs(5), true),
        None
    );
    // What waited in the socket during the stall is read in the poll right after it: it does not count.
    assert_eq!(
        stall(&mut watch, &mut now, Duration::from_secs(6), true),
        LinkState::Stalled(Duration::from_secs(6))
    );
    let back = now;
    let (state, at) = run(&mut watch, &mut now, Duration::from_secs(5), false)
        .expect("the lost Stream is reported");
    assert!(
        matches!(state, LinkState::Lost { stalled } if stalled >= Duration::from_secs(6)),
        "{state:?}"
    );
    assert_eq!(at - back, SILENCE_AFTER_STALL);
}

#[test]
fn a_host_that_answers_after_the_stall_keeps_the_stream() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    assert_eq!(
        stall(&mut watch, &mut now, Duration::from_secs(6), false),
        LinkState::Stalled(Duration::from_secs(6))
    );
    // The Host acknowledges the next ping.
    assert_eq!(
        run(&mut watch, &mut now, Duration::from_millis(5), true),
        None
    );
    // Quiet for less than HOST_SILENT afterwards: the stall is forgiven.
    assert_eq!(run(&mut watch, &mut now, HOST_SILENT - MS, false), None);
}

#[test]
fn starving_in_short_slices_adds_up() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    // lumen gets a few milliseconds every 200 ms for 6 s; the Host is gone, so nothing comes.
    for _ in 0..30 {
        assert_eq!(
            stall(&mut watch, &mut now, Duration::from_millis(200), false),
            LinkState::Fine
        );
        assert_eq!(
            run(&mut watch, &mut now, Duration::from_millis(3), false),
            None
        );
    }
    let (state, _) = run(&mut watch, &mut now, Duration::from_secs(5), false)
        .expect("the lost Stream is reported");
    assert!(
        matches!(state, LinkState::Lost { stalled } if stalled >= Duration::from_secs(6)),
        "{state:?}"
    );
}

#[test]
fn a_short_stall_is_not_counted_as_silence() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    assert_eq!(
        stall(&mut watch, &mut now, Duration::from_millis(1500), false),
        LinkState::Stalled(Duration::from_millis(1500))
    );
    let back = now;
    // A short stall is not a busy drop; the Host still has HOST_SILENT of lumen's running time to answer, and one
    // that does not went away by itself (B29: no stall is reported).
    let (state, at) = run(&mut watch, &mut now, Duration::from_secs(20), false)
        .expect("a Host that stays silent is reported");
    assert_eq!(
        state,
        LinkState::Lost {
            stalled: Duration::ZERO
        }
    );
    assert_eq!(at - back, HOST_SILENT);
}

/// B26: a link change (a phone moving between Wi-Fi and mobile data, a Host over Tailscale) is noticed while
/// lumen runs, long before ENet's 10 s timeout.
#[test]
fn a_network_outage_without_a_stall_is_a_lost_stream() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    assert_eq!(
        run(&mut watch, &mut now, Duration::from_secs(2), true),
        None
    );
    let gone = now;
    let (state, at) = run(&mut watch, &mut now, Duration::from_secs(20), false)
        .expect("the lost link is reported");
    assert_eq!(
        state,
        LinkState::Lost {
            stalled: Duration::ZERO
        }
    );
    assert_eq!(at - gone, HOST_SILENT);
}

#[test]
fn a_host_silent_for_less_than_host_silent_keeps_the_stream() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    // A link that loses everything for a while and comes back, again and again.
    for _ in 0..10 {
        assert_eq!(
            run(
                &mut watch,
                &mut now,
                HOST_SILENT - Duration::from_millis(100),
                false
            ),
            None
        );
        assert_eq!(
            run(&mut watch, &mut now, Duration::from_millis(5), true),
            None
        );
    }
}

#[test]
fn slow_polls_on_a_live_link_do_not_add_up() {
    let mut now = Instant::now();
    let mut watch = LinkWatch::new(now);
    // A busy machine: a 100 ms gap every so often for a minute, the Host heard in between.
    for _ in 0..600 {
        assert_eq!(
            stall(&mut watch, &mut now, Duration::from_millis(100), false),
            LinkState::Fine
        );
        assert_eq!(
            run(&mut watch, &mut now, Duration::from_millis(2), true),
            None
        );
    }
}
