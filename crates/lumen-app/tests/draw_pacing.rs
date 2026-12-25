//! A Stream's frame drawn on arrival reaches the screen at the first refresh it can make, and pictures never queue
//! up for it. Time is counted here, not waited for, so the test is the same on a busy computer.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use lumen_app::shell::pacing::{LATE, LOST, MARGIN, MOST_EARLY, Pacer, REFRESH, SLACK, lead};
use lumen_app::shell::refresh_rate::Wanted;
use winit::event::TouchPhase;

/// [`lead`] at 60 Hz.
const LEAD: Duration = lead(REFRESH);

/// A 120 Hz screen's refresh.
const FAST: Duration = Duration::from_nanos(8_333_333);

const TICK: Duration = Duration::from_micros(100);

/// Runs frames that arrive at `arrivals` through a screen that shows one picture per refresh, each [`LEAD`] after
/// it was drawn at the earliest. Returns how long each shown frame took from its arrival to the screen.
fn run(arrivals: &[Duration], paced: bool) -> Vec<Duration> {
    run_on(arrivals, paced, REFRESH, LEAD)
}

/// [`run`] on a screen with `every` between its refreshes, that needs a picture `lead` before one.
fn run_on(arrivals: &[Duration], paced: bool, every: Duration, lead: Duration) -> Vec<Duration> {
    let start = Instant::now();
    let mut pacer = Pacer::default();
    pacer.refresh_every(every);
    // Pictures on their way: number, its frame's arrival, when it was drawn.
    let mut queue: VecDeque<(u64, Duration, Duration)> = VecDeque::new();
    let (mut newest, mut took) = (None, Vec::new());
    let (mut now, mut refresh) = (Duration::ZERO, every);
    let end = *arrivals.last().unwrap() + 20 * REFRESH;
    let mut arrivals = arrivals.iter().copied().peekable();
    while now < end {
        if now >= refresh {
            if queue.front().is_some_and(|(.., t)| *t + lead <= refresh) {
                let (id, arrived, _) = queue.pop_front().unwrap();
                took.push(refresh - arrived);
                pacer.on_screen(id, Some(start + refresh));
            }
            refresh += every;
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
fn frames_that_all_come_a_little_early_do_not_stay_a_refresh_behind() {
    // Two frames in one refresh, then every frame just before the last moment for one that is always taken.
    let phase = 2 * REFRESH - LEAD - SLACK / 2;
    let mut arrivals = steady(phase);
    arrivals.push(5 * REFRESH + phase + SLACK);
    arrivals.sort_unstable();
    let took = run(&arrivals, true);
    let behind = took.iter().filter(|t| **t > LEAD + REFRESH).count();
    assert!((1..=10).contains(&behind), "{behind} frames were behind");
    assert!(*took.last().unwrap() < LEAD + SLACK);
}

#[test]
fn a_redraw_with_no_frame_leaves_the_refresh_to_the_frame_that_is_due() {
    // At 60 and at 30 frames a second.
    for apart in [REFRESH, 2 * REFRESH] {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        assert!(pacer.redraw(start), "no frame is due: drawn at once");
        let id = pacer.drawn(start);
        pacer.on_screen(id, Some(start + 2 * REFRESH));
        let mut frame = start + 3 * REFRESH;
        for _ in 0..3 {
            assert!(pacer.frame(frame), "a frame is drawn on arrival");
            let id = pacer.drawn(frame);
            pacer.on_screen(id, Some(frame + LEAD));
            frame += apart;
        }
        frame -= apart;
        // A finger moves: redraws until the next frame.
        assert!(!pacer.redraw(frame + apart / 2));
        assert_eq!(pacer.retry_at(), Some(frame + apart + LATE));
        assert!(!pacer.redraw(frame + apart));
        // The Stream goes still: the last redraw is not lost, and later ones are not held.
        assert!(pacer.ask(pacer.retry_at().unwrap()));
        assert!(pacer.redraw(frame + 6 * REFRESH));
    }
}

#[test]
fn a_redraw_held_again_has_a_new_time() {
    let now = Instant::now();
    let mut pacer = Pacer::default();
    one_on_its_way(&mut pacer, now);
    assert!(!pacer.frame(now + Duration::from_millis(3)));
    let at = pacer.retry_at().unwrap();
    // The screen is two refreshes later than it was thought to be, so its next one is taken still.
    pacer.on_screen(0, Some(now + 3 * REFRESH));
    assert!(!pacer.ask(at));
    assert!(pacer.retry_at().unwrap() > at);
}

#[test]
fn a_screen_twice_as_fast_shows_every_frame_and_none_later() {
    for ms in 0..16 {
        let arrivals = steady(Duration::from_millis(ms));
        let took = run_on(&arrivals, true, FAST, lead(FAST));
        assert_eq!(took.len(), 60, "frames {ms} ms after a refresh");
        assert!(
            took.iter().all(|t| *t <= lead(FAST) + FAST + TICK),
            "{took:?}"
        );
    }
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

#[test]
fn a_120_fps_stream_on_a_120_hz_screen_shows_every_frame_with_none_left_waiting() {
    for tenths in 0..83 {
        let phase = Duration::from_micros(100 * tenths);
        let mut arrivals: Vec<Duration> = (1..=120).map(|i| i * FAST + phase).collect();
        let took = run_on(&arrivals, true, FAST, lead(FAST));
        assert_eq!(took.len(), 120, "frames {phase:?} after a refresh");
        assert!(took.iter().all(|t| *t <= lead(FAST) + FAST + TICK));
        // One more frame within a refresh: soon none is behind.
        arrivals.push(10 * FAST + phase + Duration::from_millis(3));
        arrivals.sort_unstable();
        let took = run_on(&arrivals, true, FAST, lead(FAST));
        let behind = took
            .iter()
            .filter(|t| **t > lead(FAST) + FAST + TICK)
            .count();
        // Frames just early for a refresh that is taken are let through a few times, then one catches up.
        assert!(
            behind <= MOST_EARLY as usize,
            "{behind} frames behind at {phase:?}"
        );
        assert!(*took.last().unwrap() <= lead(FAST) + FAST + TICK);
    }
}

#[test]
fn the_pacer_counts_with_the_screens_real_refresh_time() {
    // One picture on its way: the time a second one is held until, on a screen of this speed.
    let held = |refresh: Duration| {
        let now = Instant::now();
        let mut pacer = Pacer::default();
        pacer.refresh_every(refresh);
        // No refresh time: the last real one counts still.
        pacer.refresh_every(Duration::ZERO);
        pacer.refresh_every(Duration::from_secs(1));
        let first = pacer.drawn(now - 2 * refresh);
        pacer.on_screen(first, Some(now));
        assert!(pacer.ask(now));
        pacer.drawn(now);
        assert!(!pacer.ask(now));
        pacer.retry_at().unwrap() - now
    };
    // Both are drawn for the refresh after the one the picture on its way takes, the second.
    assert_eq!(held(REFRESH), 3 * REFRESH - LEAD - MARGIN);
    assert_eq!(held(FAST), 3 * FAST - lead(FAST) - MARGIN);
}

#[test]
fn the_top_rate_is_asked_for_only_while_something_moves() {
    let mut wanted = Wanted::default();
    assert!(!wanted.now(), "an idle screen");
    wanted.touch(1, TouchPhase::Started);
    assert!(wanted.now(), "a finger is down, before anything moved");
    wanted.touch(2, TouchPhase::Started);
    wanted.touch(1, TouchPhase::Ended);
    wanted.drawn(true, false);
    wanted.touch(2, TouchPhase::Cancelled);
    assert!(wanted.now(), "a sheet slides on");
    wanted.drawn(false, false);
    assert!(!wanted.now(), "it came to rest");
    wanted.drawn(false, true);
    assert!(wanted.now(), "a Stream shows");
}
