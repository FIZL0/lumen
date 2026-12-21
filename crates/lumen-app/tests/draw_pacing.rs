//! A Stream's frame drawn on arrival reaches the screen at its next refresh, and pictures never queue up for it.
//! Time is counted here, not waited for, so the test is the same on a busy computer.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use lumen_app::shell::pacing::{GRACE, LOST, Pacer};

/// Microseconds between the screen's refreshes, and to draw a picture.
const REFRESH: u64 = 16_667;
const DRAW: u64 = 4_000;

/// Runs `arrivals` (microseconds, in order) through a screen that takes one picture per refresh. Returns how long
/// each shown frame took from its arrival to the screen.
fn run(arrivals: &[u64], paced: bool) -> Vec<u64> {
    let start = Instant::now();
    let at = |us: u64| start + Duration::from_micros(us);
    let mut pacer = Pacer::default();
    // Pictures on their way: number, frame's arrival, when it is drawn.
    let mut queue: VecDeque<(u64, u64, u64)> = VecDeque::new();
    let mut newest = None;
    let mut took = Vec::new();
    let end = arrivals.last().unwrap() + 20 * REFRESH;
    let mut arrivals = arrivals.iter().copied().peekable();
    for now in (0..end).step_by(100) {
        let mut draw = false;
        if now % REFRESH < 100 && queue.front().is_some_and(|(.., ready)| *ready <= now) {
            let (id, arrived, _) = queue.pop_front().unwrap();
            took.push(now - arrived);
            pacer.on_screen(id, at(now));
        }
        if pacer.retry_at().is_some_and(|t| t <= at(now)) {
            draw = pacer.ask(at(now));
        }
        if arrivals.next_if(|t| *t <= now).is_some() {
            newest = Some(now);
            draw = !paced || pacer.ask(at(now));
        }
        if draw && let Some(arrived) = newest.take() {
            queue.push_back((pacer.drawn(at(now)), arrived, now + DRAW));
        }
    }
    took
}

/// 60 frames a second, with a burst of three in one refresh after the first ten.
fn with_a_burst() -> Vec<u64> {
    let mut arrivals: Vec<u64> = (0..60).map(|i| i * REFRESH + 9_000).collect();
    arrivals.extend([10 * REFRESH + 10_000, 10 * REFRESH + 11_000]);
    arrivals.sort_unstable();
    arrivals
}

#[test]
fn a_burst_leaves_no_picture_waiting_behind_another() {
    let last = |paced| *run(&with_a_burst(), paced).last().unwrap();
    assert!(last(false) > 2 * REFRESH, "unpaced, the queue never ends");
    assert!(
        last(true) < REFRESH,
        "paced, a frame is on the next refresh"
    );
}

#[test]
fn a_steady_stream_shows_every_frame_at_the_next_refresh() {
    let arrivals: Vec<u64> = (0..60).map(|i| i * REFRESH + 9_000).collect();
    let took = run(&arrivals, true);
    assert_eq!(took.len(), arrivals.len());
    assert!(took.iter().all(|t| *t < REFRESH), "{took:?}");
}

#[test]
fn a_held_redraw_with_no_newer_frame_is_drawn_after_the_grace() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    assert!(pacer.ask(now));
    let first = pacer.drawn(now);
    assert!(!pacer.ask(now));
    assert!(!pacer.ask(now));
    let free = now + Duration::from_millis(5);
    assert!(pacer.on_screen(first, free));
    assert!(!pacer.on_screen(first, free), "only once");
    assert_eq!(pacer.retry_at(), Some(free + GRACE));
    assert!(pacer.ask(free + GRACE));
    // Nothing was held: the screen being free asks for no redraw.
    let second = pacer.drawn(now);
    assert!(!pacer.on_screen(second, now));
    assert_eq!(pacer.retry_at(), None);
}

#[test]
fn a_picture_the_screen_never_took_holds_nothing_for_long() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    pacer.drawn(now);
    assert_eq!(pacer.retry_at(), None, "no redraw is held");
    assert!(!pacer.ask(now));
    assert_eq!(pacer.retry_at(), Some(now + LOST));
    assert!(pacer.ask(now + LOST));
}
