//! A Stream's frame drawn on arrival reaches the screen at the first refresh it can make, and pictures never queue
//! up for it. Time is counted here, not waited for, so the test is the same on a busy computer.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use lumen_app::shell::pacing::{FLOWING, LEAD, LOST, MARGIN, Pacer, REFRESH, SLACK};

const TICK: Duration = Duration::from_micros(100);

/// Runs frames that arrive at `arrivals` through a screen that shows one picture per refresh, each [`LEAD`] after
/// it was drawn at the earliest. Returns how long each shown frame took from its arrival to the screen.
fn run(arrivals: &[Duration], paced: bool) -> Vec<Duration> {
    let start = Instant::now();
    let mut pacer = Pacer::default();
    // Pictures on their way: number, its frame's arrival, when it was drawn.
    let mut queue: VecDeque<(u64, Duration, Duration)> = VecDeque::new();
    let (mut newest, mut took) = (None, Vec::new());
    let (mut now, mut refresh) = (Duration::ZERO, REFRESH);
    let end = *arrivals.last().unwrap() + 20 * REFRESH;
    let mut arrivals = arrivals.iter().copied().peekable();
    while now < end {
        if now >= refresh {
            if queue.front().is_some_and(|(.., t)| *t + LEAD <= refresh) {
                let (id, arrived, _) = queue.pop_front().unwrap();
                took.push(refresh - arrived);
                pacer.on_screen(id, Some(start + refresh));
            }
            refresh += REFRESH;
        }
        let mut draw = false;
        while let Some(arrived) = arrivals.next_if(|t| *t <= now) {
            newest = Some(arrived);
            draw = !paced || pacer.frame(start + now);
        }
        if pacer.retry_at().is_some_and(|t| t <= start + now) {
            draw = pacer.ask(start + now);
        }
        if draw && let Some(arrived) = newest.take() {
            queue.push_back((pacer.drawn(start + now), arrived, now));
        }
        now += TICK;
    }
    took
}

/// 60 frames, one per refresh, each `phase` after one.
fn steady(phase: Duration) -> Vec<Duration> {
    (1..=60).map(|i| i * REFRESH + phase).collect()
}

#[test]
fn a_burst_leaves_no_picture_waiting_behind_another() {
    let mut arrivals = steady(Duration::from_millis(5));
    // Two more frames within one refresh.
    arrivals.extend([6, 8].map(|ms| 10 * REFRESH + Duration::from_millis(ms)));
    arrivals.sort_unstable();
    let last = |paced| *run(&arrivals, paced).last().unwrap();
    let soonest = LEAD + REFRESH;
    assert!(
        last(false) > soonest + REFRESH,
        "unpaced, the queue never ends"
    );
    assert!(last(true) <= soonest, "paced, it takes {:?}", last(true));
}

#[test]
fn a_steady_stream_shows_every_frame_as_soon_as_it_can_whenever_in_a_refresh_it_arrives() {
    for ms in 0..16 {
        let took = run(&steady(Duration::from_millis(ms)), true);
        assert_eq!(took.len(), 60, "frames {ms} ms after a refresh");
        let longest = took.iter().max().unwrap();
        assert!(
            *longest <= LEAD + REFRESH + TICK,
            "{ms} ms after a refresh it takes {longest:?}"
        );
    }
}

/// A picture shown at `now`, and one drawn right after it, that will be shown at the refresh given back.
fn one_on_its_way(pacer: &mut Pacer, now: Instant) -> Instant {
    let first = pacer.drawn(now - 2 * REFRESH);
    pacer.on_screen(first, Some(now));
    assert!(pacer.ask(now));
    pacer.drawn(now);
    assert!(pacer.retry_at().is_none(), "no redraw is held");
    now + 2 * REFRESH
}

#[test]
fn a_held_redraw_with_no_newer_frame_is_drawn_for_the_next_refresh() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    let taken = one_on_its_way(&mut pacer, now);
    assert!(!pacer.ask(now + Duration::from_millis(3)));
    let at = pacer.retry_at().unwrap();
    pacer.on_screen(2, Some(taken));
    assert_eq!(
        pacer.retry_at(),
        Some(at),
        "still held when the screen is free"
    );
    assert_eq!(at, taken + REFRESH - LEAD - MARGIN);
    assert!(pacer.ask(at), "it is drawn then");
    assert!(pacer.retry_at().is_none());
}

#[test]
fn frames_around_the_last_moment_for_a_refresh_are_not_held() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    let taken = one_on_its_way(&mut pacer, now);
    let last_moment = taken - LEAD;
    assert!(pacer.ask(last_moment - SLACK / 2));
    assert!(!pacer.ask(last_moment - 2 * SLACK), "clearly early");
    // For a whole Stream: every frame is shown, and none much later than the latest it has to be.
    let phase = 2 * REFRESH - LEAD;
    let arrivals: Vec<Duration> = (1..=60)
        .map(|i| i * REFRESH + phase + Duration::from_micros(500 * u64::from(i % 3)))
        .map(|t| t - Duration::from_micros(500))
        .collect();
    let took = run(&arrivals, true);
    assert_eq!(took.len(), 60);
    assert!(
        took.iter().all(|t| *t <= LEAD + REFRESH + SLACK),
        "{took:?}"
    );
}

#[test]
fn a_redraw_with_no_frame_leaves_the_refresh_to_the_frame_that_is_due() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    assert!(pacer.redraw(now), "no frame is due: drawn at once");
    let taken = one_on_its_way(&mut pacer, now);
    assert!(pacer.frame(taken - LEAD));
    pacer.drawn(taken - LEAD);
    let frame = taken - LEAD;
    // A finger moves: a redraw at each refresh, until the next frame.
    assert!(!pacer.redraw(frame + Duration::from_millis(8)));
    assert_eq!(pacer.retry_at(), Some(frame + FLOWING));
    assert!(
        pacer.frame(frame + REFRESH),
        "the frame is drawn on arrival"
    );
    pacer.drawn(frame + REFRESH);
    // The Stream goes still: the last redraw is not lost, and later ones are not held.
    assert!(!pacer.redraw(frame + 2 * REFRESH));
    assert!(pacer.ask(pacer.retry_at().unwrap()));
    assert!(pacer.redraw(frame + 6 * REFRESH));
}

#[test]
fn a_picture_counts_from_the_start_of_its_drawing() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    let first = pacer.drawn(now - 2 * REFRESH);
    pacer.on_screen(first, Some(now));
    // In time for the second refresh from now, though its drawable is taken a slow upload later.
    let began = now + 2 * REFRESH - LEAD;
    assert!(pacer.ask(began));
    pacer.drawn(began + Duration::from_millis(4));
    assert!(pacer.ask(began + REFRESH), "the third refresh is free");
}

#[test]
fn a_frame_for_a_free_refresh_is_drawn_while_another_picture_waits() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    one_on_its_way(&mut pacer, now);
    assert!(pacer.ask(now + REFRESH));
}

#[test]
fn a_picture_the_screen_never_showed_holds_nothing_for_long() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    one_on_its_way(&mut pacer, now);
    assert!(pacer.ask(now + LOST));
    // Dropped: the screen says so, and its refresh is free.
    let id = pacer.drawn(now + LOST);
    pacer.on_screen(id, None);
    assert!(pacer.ask(now + LOST));
}
