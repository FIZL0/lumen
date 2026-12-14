//! Each Touch mode fed synthetic touch events: what it sends the Host.

use TrackpadOutput::{ButtonDown, ButtonUp, MouseMove, PointerAt, Scroll};
use lumen_input::touch::TouchPhase::{Cancelled, Ended, Moved, Started};
use lumen_input::{
    Action, DirectTouch, GestureMap, HostTouch, HostTouchPhase, MouseButton, TouchEvent,
    TouchPassthrough, TouchPhase, Trackpad, TrackpadOutput,
};

fn ev(id: u64, phase: TouchPhase, x: f64, y: f64, t: u64) -> TouchEvent {
    TouchEvent::new(id, phase, x, y, t)
}

fn feed(d: &mut DirectTouch, events: &[TouchEvent]) -> Vec<TrackpadOutput> {
    events.iter().flat_map(|&e| d.touch(e)).collect()
}

const LEFT_CLICK: [TrackpadOutput; 2] =
    [ButtonDown(MouseButton::Left), ButtonUp(MouseButton::Left)];
const RIGHT_CLICK: [TrackpadOutput; 2] =
    [ButtonDown(MouseButton::Right), ButtonUp(MouseButton::Right)];

fn at(x: f64, y: f64) -> TrackpadOutput {
    PointerAt { x, y }
}

// --- Trackpad mode: the same touches move the pointer relatively and never place it.

#[test]
fn trackpad_moves_relatively() {
    let mut p = Trackpad::default();
    let out: Vec<_> = [
        ev(1, Started, 500.0, 500.0, 0),
        ev(1, Moved, 540.0, 500.0, 20),
        ev(1, Ended, 540.0, 500.0, 40),
    ]
    .into_iter()
    .flat_map(|e| p.touch(e))
    .collect();
    // 40 px at the default sensitivity of 1.5.
    assert_eq!(out, [MouseMove { dx: 60, dy: 0 }]);
}

// --- Direct touch

#[test]
fn direct_tap_puts_the_pointer_under_the_finger_and_left_clicks() {
    let mut d = DirectTouch::default();
    let out = feed(
        &mut d,
        &[
            ev(1, Started, 300.0, 200.0, 0),
            ev(1, Moved, 310.0, 205.0, 40),
            ev(1, Ended, 310.0, 205.0, 120),
        ],
    );
    assert_eq!(out, [at(300.0, 200.0), LEFT_CLICK[0], LEFT_CLICK[1]]);
}

#[test]
fn direct_slow_still_touch_still_left_clicks() {
    let mut d = DirectTouch::default();
    let out = feed(
        &mut d,
        &[ev(1, Started, 10.0, 10.0, 0), ev(1, Ended, 10.0, 10.0, 500)],
    );
    assert_eq!(out, [at(10.0, 10.0), LEFT_CLICK[0], LEFT_CLICK[1]]);
}

#[test]
fn direct_long_press_right_clicks_once_by_tick() {
    let mut d = DirectTouch::default();
    let mut out = feed(&mut d, &[ev(1, Started, 100.0, 100.0, 0)]);
    assert_eq!(d.long_press_at(), Some(650));
    assert!(d.tick(649).is_empty());
    out.extend(d.tick(650));
    assert!(d.tick(800).is_empty(), "one right click");
    out.extend(feed(
        &mut d,
        &[
            ev(1, Moved, 200.0, 100.0, 900),
            ev(1, Ended, 200.0, 100.0, 1000),
        ],
    ));
    assert_eq!(out, [at(100.0, 100.0), RIGHT_CLICK[0], RIGHT_CLICK[1]]);
}

#[test]
fn direct_long_press_without_tick_right_clicks_on_lift() {
    let mut d = DirectTouch::default();
    let out = feed(
        &mut d,
        &[ev(1, Started, 5.0, 5.0, 0), ev(1, Ended, 5.0, 5.0, 700)],
    );
    assert_eq!(out, [at(5.0, 5.0), RIGHT_CLICK[0], RIGHT_CLICK[1]]);
}

#[test]
fn direct_long_press_within_slop_still_counts() {
    let mut d = DirectTouch::default();
    let mut out = feed(
        &mut d,
        &[ev(1, Started, 0.0, 0.0, 0), ev(1, Moved, 20.0, 10.0, 300)],
    );
    out.extend(d.tick(650));
    assert_eq!(out, [at(0.0, 0.0), RIGHT_CLICK[0], RIGHT_CLICK[1]]);
}

#[test]
fn direct_moving_finger_drags_with_the_left_button() {
    let mut d = DirectTouch::default();
    let mut out = feed(
        &mut d,
        &[
            ev(1, Started, 100.0, 100.0, 0),
            ev(1, Moved, 150.0, 100.0, 50),
        ],
    );
    assert!(d.dragging());
    assert_eq!(d.long_press_at(), None, "a drag is no long press");
    out.extend(d.tick(2000));
    out.extend(feed(
        &mut d,
        &[
            ev(1, Moved, 200.0, 120.0, 100),
            ev(1, Ended, 200.0, 120.0, 150),
        ],
    ));
    assert_eq!(
        out,
        [
            at(100.0, 100.0),
            ButtonDown(MouseButton::Left),
            at(150.0, 100.0),
            at(200.0, 120.0),
            ButtonUp(MouseButton::Left),
        ]
    );
    assert!(!d.dragging());
}

#[test]
fn direct_second_tap_close_by_clicks_on_the_same_spot() {
    let mut d = DirectTouch::default();
    let first = feed(
        &mut d,
        &[
            ev(1, Started, 400.0, 300.0, 0),
            ev(1, Ended, 400.0, 300.0, 80),
        ],
    );
    assert_eq!(first, [at(400.0, 300.0), LEFT_CLICK[0], LEFT_CLICK[1]]);
    // 40 px away, 200 ms after the lift: a double click where the first tap was.
    let second = feed(
        &mut d,
        &[
            ev(2, Started, 440.0, 300.0, 280),
            ev(2, Ended, 440.0, 300.0, 330),
        ],
    );
    assert_eq!(second, [at(400.0, 300.0), LEFT_CLICK[0], LEFT_CLICK[1]]);
    // Too late: lands under the finger.
    let late = feed(
        &mut d,
        &[
            ev(3, Started, 440.0, 300.0, 900),
            ev(3, Ended, 440.0, 300.0, 950),
        ],
    );
    assert_eq!(late[0], at(440.0, 300.0));
    // Too far: lands under the finger.
    let far = feed(
        &mut d,
        &[
            ev(4, Started, 600.0, 300.0, 1000),
            ev(4, Ended, 600.0, 300.0, 1050),
        ],
    );
    assert_eq!(far[0], at(600.0, 300.0));
}

#[test]
fn direct_two_fingers_scroll_without_clicking() {
    let mut d = DirectTouch::default();
    let out = feed(
        &mut d,
        &[
            ev(1, Started, 100.0, 300.0, 0),
            ev(2, Started, 160.0, 300.0, 5),
            ev(1, Moved, 100.0, 260.0, 20),
            ev(2, Moved, 160.0, 260.0, 22),
            ev(1, Moved, 100.0, 220.0, 40),
            ev(2, Moved, 160.0, 220.0, 42),
            ev(1, Ended, 100.0, 220.0, 60),
            ev(2, Ended, 160.0, 220.0, 70),
        ],
    );
    assert_eq!(out[0], at(100.0, 300.0));
    let rest = &out[1..];
    assert!(rest.iter().all(|o| matches!(o, Scroll { .. })), "{out:?}");
    let sy: f64 = rest
        .iter()
        .map(|o| if let Scroll { dy, .. } = o { *dy } else { 0.0 })
        .sum();
    assert!((sy - -80.0).abs() < 1e-9, "fingers moved up 80 px: {sy}");
}

#[test]
fn direct_two_and_three_finger_taps_use_the_gesture_map() {
    let mut d = DirectTouch::default();
    let two = feed(
        &mut d,
        &[
            ev(1, Started, 100.0, 100.0, 0),
            ev(2, Started, 150.0, 100.0, 10),
            ev(1, Ended, 100.0, 100.0, 80),
            ev(2, Ended, 150.0, 100.0, 90),
        ],
    );
    assert_eq!(two, [at(100.0, 100.0), RIGHT_CLICK[0], RIGHT_CLICK[1]]);

    let three = feed(
        &mut d,
        &[
            ev(1, Started, 100.0, 300.0, 1000),
            ev(2, Started, 150.0, 300.0, 1005),
            ev(3, Started, 200.0, 300.0, 1010),
            ev(1, Moved, 100.0, 150.0, 1050),
            ev(2, Moved, 150.0, 150.0, 1052),
            ev(3, Moved, 200.0, 150.0, 1054),
            ev(1, Ended, 100.0, 150.0, 1200),
            ev(2, Ended, 150.0, 150.0, 1200),
            ev(3, Ended, 200.0, 150.0, 1200),
        ],
    );
    assert_eq!(
        three,
        [
            at(100.0, 300.0),
            TrackpadOutput::Action(Action::ToggleStats)
        ]
    );

    d.set_gesture_map(GestureMap::empty());
    let none = feed(
        &mut d,
        &[
            ev(1, Started, 100.0, 100.0, 5000),
            ev(2, Started, 150.0, 100.0, 5010),
            ev(1, Ended, 100.0, 100.0, 5080),
            ev(2, Ended, 150.0, 100.0, 5090),
        ],
    );
    assert_eq!(none, [at(100.0, 100.0)]);
}

#[test]
fn direct_cancel_releases_a_drag_and_clicks_nothing() {
    let mut d = DirectTouch::default();
    let out = feed(
        &mut d,
        &[
            ev(1, Started, 0.0, 0.0, 0),
            ev(1, Moved, 50.0, 0.0, 10),
            ev(1, Cancelled, 50.0, 0.0, 20),
        ],
    );
    assert_eq!(
        out,
        [
            at(0.0, 0.0),
            ButtonDown(MouseButton::Left),
            at(50.0, 0.0),
            ButtonUp(MouseButton::Left),
        ]
    );
    let quick = feed(
        &mut d,
        &[
            ev(2, Started, 9.0, 9.0, 100),
            ev(2, Cancelled, 9.0, 9.0, 120),
        ],
    );
    assert_eq!(quick, [at(9.0, 9.0)], "a cancelled tap does not click");
}

#[test]
fn direct_finger_left_from_two_does_not_drag() {
    let mut d = DirectTouch::default();
    let out = feed(
        &mut d,
        &[
            ev(1, Started, 100.0, 100.0, 0),
            ev(2, Started, 200.0, 100.0, 10),
            ev(1, Ended, 100.0, 100.0, 300),
            ev(2, Moved, 300.0, 100.0, 350),
            ev(2, Ended, 300.0, 100.0, 400),
        ],
    );
    assert_eq!(out, [at(100.0, 100.0)]);
    assert!(!d.dragging());
}

#[test]
fn direct_ignores_unknown_fingers() {
    let mut d = DirectTouch::default();
    assert!(
        feed(
            &mut d,
            &[ev(9, Moved, 1.0, 1.0, 0), ev(9, Ended, 1.0, 1.0, 5)]
        )
        .is_empty()
    );
}

// --- Touch passthrough

fn touch(pointer_id: u32, phase: HostTouchPhase, x: f64, y: f64) -> HostTouch {
    HostTouch {
        pointer_id,
        phase,
        x,
        y,
    }
}

#[test]
fn passthrough_hands_each_finger_over_with_small_ids() {
    use HostTouchPhase::*;
    let mut p = TouchPassthrough::new();
    let out: Vec<_> = [
        ev(0xdead_beef_0001, Started, 10.0, 20.0, 0),
        ev(0xdead_beef_0002, Started, 30.0, 40.0, 5),
        ev(0xdead_beef_0001, Moved, 12.0, 22.0, 10),
        ev(0xdead_beef_0001, Ended, 12.0, 22.0, 20),
        // A new finger takes the freed id 0.
        ev(0xdead_beef_0003, Started, 50.0, 60.0, 30),
        ev(0xdead_beef_0002, Cancelled, 30.0, 40.0, 40),
        ev(0xdead_beef_0003, Ended, 50.0, 60.0, 50),
    ]
    .into_iter()
    .filter_map(|e| p.touch(e))
    .collect();
    assert_eq!(
        out,
        [
            touch(0, Down, 10.0, 20.0),
            touch(1, Down, 30.0, 40.0),
            touch(0, Move, 12.0, 22.0),
            touch(0, Up, 12.0, 22.0),
            touch(0, Down, 50.0, 60.0),
            touch(1, Cancel, 30.0, 40.0),
            touch(0, Up, 50.0, 60.0),
        ]
    );
    assert_eq!(p.down(), 0);
}

#[test]
fn passthrough_reads_no_gestures_and_drops_unknown_fingers() {
    let mut p = TouchPassthrough::new();
    assert_eq!(p.touch(ev(7, Moved, 1.0, 1.0, 0)), None);
    assert_eq!(p.touch(ev(7, Ended, 1.0, 1.0, 0)), None);
    // A long still press is still just a touch down and up.
    assert!(p.touch(ev(1, Started, 1.0, 1.0, 0)).is_some());
    assert_eq!(
        p.touch(ev(1, Ended, 1.0, 1.0, 5000)).map(|t| t.phase),
        Some(HostTouchPhase::Up)
    );
}

#[test]
fn passthrough_release_says_whether_fingers_were_down() {
    let mut p = TouchPassthrough::new();
    assert!(!p.release());
    p.touch(ev(1, Started, 1.0, 1.0, 0));
    assert!(p.release());
    assert_eq!(p.down(), 0);
    assert_eq!(p.touch(ev(1, Moved, 2.0, 2.0, 10)), None);
}
