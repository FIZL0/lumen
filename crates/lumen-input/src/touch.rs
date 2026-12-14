//! Trackpad mode: turns raw touch points (as winit's `WindowEvent::Touch` gives them) into what a laptop
//! trackpad would send.
//!
//! * One finger moving moves the pointer (relative, scaled by [`TrackpadConfig::sensitivity`]).
//! * A quick one-finger tap left-clicks.
//! * A one-finger long press (held still for [`TrackpadConfig::long_press_ms`]) presses the left button;
//!   moving the finger then drags, and lifting it releases the button.
//! * Two fingers moving together scroll.
//! * Two- and three-finger taps and three-finger swipes are [`Gesture`]s, looked up in the [`GestureMap`].
//!
//! The recogniser is pure: the caller passes each touch event with its own time stamp in milliseconds
//! (any monotonic clock), and calls [`Trackpad::tick`] now and then so a long press starts a drag while
//! the finger is still held without moving.

use std::collections::BTreeMap;

use crate::action::Action;
use crate::gestures::{Gesture, GestureMap, MouseButton, TouchCommand};

/// Where a touch point is in its life, as winit reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

/// One touch point update.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchEvent {
    /// Finger id; stays the same from `Started` to `Ended`.
    pub id: u64,
    pub phase: TouchPhase,
    /// Position in physical pixels.
    pub x: f64,
    pub y: f64,
    /// Time stamp in milliseconds from any monotonic clock.
    pub time_ms: u64,
}

impl TouchEvent {
    pub fn new(id: u64, phase: TouchPhase, x: f64, y: f64, time_ms: u64) -> Self {
        Self {
            id,
            phase,
            x,
            y,
            time_ms,
        }
    }
}

/// What Trackpad mode sends on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackpadOutput {
    /// Move the Host's pointer by this many pixels.
    MouseMove {
        dx: i32,
        dy: i32,
    },
    ButtonDown(MouseButton),
    ButtonUp(MouseButton),
    /// Scroll by the fingers' movement in pixels (positive `dy`: fingers moved down). The caller picks the
    /// direction (natural or not) and the wheel scale.
    Scroll {
        dx: f64,
        dy: f64,
    },
    /// A gesture mapped to a local action.
    Action(Action),
    /// A gesture mapped to showing or hiding the soft keyboard.
    ToggleKeyboard,
    /// Put the Host's pointer under this point, in the touch events' physical pixels (Direct touch only;
    /// Trackpad mode never sends it).
    PointerAt {
        x: f64,
        y: f64,
    },
}

/// Thresholds for telling taps, presses and moves apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackpadConfig {
    /// A touch that lasts longer than this is not a tap.
    pub tap_max_ms: u64,
    /// Movement (pixels) under this still counts as holding still.
    pub slop_px: f64,
    /// Holding one finger still this long starts a drag.
    pub long_press_ms: u64,
    /// A three-finger move at least this long (pixels) is a swipe.
    pub swipe_min_px: f64,
    /// Pointer pixels per finger pixel.
    pub sensitivity: f64,
}

impl Default for TrackpadConfig {
    fn default() -> Self {
        Self {
            tap_max_ms: 250,
            slop_px: 12.0,
            long_press_ms: 500,
            swipe_min_px: 80.0,
            sensitivity: 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Not decided yet: could still be a tap, a long press or a move.
    Pending,
    /// One finger moving the pointer.
    Pointer,
    /// One finger dragging with the left button held.
    Drag,
    /// Two fingers scrolling.
    Scroll,
    /// Three or more fingers: a tap or a swipe, decided when the last finger lifts.
    Multi,
    /// Nothing more comes from this touch session (cancelled, or a gesture was already sent).
    Ignore,
}

#[derive(Debug, Clone, Copy)]
struct Finger {
    last: (f64, f64),
}

/// The Trackpad mode recogniser. One per stream window.
#[derive(Debug, Clone)]
pub struct Trackpad {
    config: TrackpadConfig,
    map: GestureMap,
    fingers: BTreeMap<u64, Finger>,
    mode: Mode,
    /// The finger that moves the pointer (the first one down).
    primary: Option<u64>,
    start_ms: u64,
    /// Most fingers down at once in this session.
    max_fingers: usize,
    /// Any finger moved past the slop in this session.
    moved: bool,
    /// Where each finger started, to measure slop.
    origins: BTreeMap<u64, (f64, f64)>,
    /// Sum of the centroid's movement while three or more fingers are down.
    multi_travel: (f64, f64),
    /// Sub-pixel pointer movement not yet sent.
    remainder: (f64, f64),
}

impl Trackpad {
    pub fn new(config: TrackpadConfig, map: GestureMap) -> Self {
        Self {
            config,
            map,
            fingers: BTreeMap::new(),
            mode: Mode::Pending,
            primary: None,
            start_ms: 0,
            max_fingers: 0,
            moved: false,
            origins: BTreeMap::new(),
            multi_travel: (0.0, 0.0),
            remainder: (0.0, 0.0),
        }
    }

    /// Replace the gesture map (after the bindings file changes).
    pub fn set_gesture_map(&mut self, map: GestureMap) {
        self.map = map;
    }

    pub fn config(&self) -> &TrackpadConfig {
        &self.config
    }

    /// Feed one touch event; returns what to send, in order.
    pub fn touch(&mut self, ev: TouchEvent) -> Vec<TrackpadOutput> {
        let mut out = Vec::new();
        match ev.phase {
            TouchPhase::Started => self.started(ev),
            TouchPhase::Moved => self.moved_finger(ev, &mut out),
            TouchPhase::Ended => self.ended(ev, &mut out),
            TouchPhase::Cancelled => self.cancelled(ev, &mut out),
        }
        out
    }

    /// Call with the current time while a finger may be held still; starts a drag after a long press.
    pub fn tick(&mut self, now_ms: u64) -> Vec<TrackpadOutput> {
        let mut out = Vec::new();
        self.check_long_press(now_ms, &mut out);
        out
    }

    /// Whether the left button is held for a drag.
    pub fn dragging(&self) -> bool {
        self.mode == Mode::Drag
    }

    fn started(&mut self, ev: TouchEvent) {
        if self.fingers.is_empty() {
            self.reset_session(ev.time_ms);
            self.primary = Some(ev.id);
        }
        self.fingers.insert(ev.id, Finger { last: (ev.x, ev.y) });
        self.origins.insert(ev.id, (ev.x, ev.y));
        let n = self.fingers.len();
        self.max_fingers = self.max_fingers.max(n);
        match self.mode {
            // A drag keeps going with its one finger; extra fingers are ignored.
            Mode::Drag | Mode::Ignore => {}
            _ if n >= 3 => self.mode = Mode::Multi,
            // A second finger turns a pointer move into a scroll (as on a laptop trackpad).
            Mode::Pointer if n == 2 => self.mode = Mode::Scroll,
            _ => {}
        }
    }

    fn moved_finger(&mut self, ev: TouchEvent, out: &mut Vec<TrackpadOutput>) {
        let Some(finger) = self.fingers.get(&ev.id).copied() else {
            return;
        };
        let n = self.fingers.len();
        let centroid_before = self.centroid();
        self.fingers.insert(ev.id, Finger { last: (ev.x, ev.y) });
        let (dx, dy) = (ev.x - finger.last.0, ev.y - finger.last.1);

        let origin = self.origins.get(&ev.id).copied().unwrap_or((ev.x, ev.y));
        let past_slop = dist((ev.x, ev.y), origin) > self.config.slop_px;

        // A finger held still past the long press starts a drag even when no tick came in between and
        // this first move already goes past the slop.
        self.check_long_press(ev.time_ms, out);

        match self.mode {
            Mode::Pending => {
                if !past_slop {
                    return;
                }
                self.moved = true;
                match n {
                    1 => {
                        self.mode = Mode::Pointer;
                        // Send the whole move since the finger landed, so the pointer does not lag.
                        self.pointer_move(ev.x - origin.0, ev.y - origin.1, out);
                    }
                    2 => {
                        self.mode = Mode::Scroll;
                        let c = self.centroid();
                        let o = self.origin_centroid();
                        out.push(TrackpadOutput::Scroll {
                            dx: c.0 - o.0,
                            dy: c.1 - o.1,
                        });
                    }
                    _ => self.mode = Mode::Multi,
                }
            }
            Mode::Pointer => {
                if Some(ev.id) == self.primary {
                    self.pointer_move(dx, dy, out);
                }
            }
            Mode::Drag => {
                if Some(ev.id) == self.primary {
                    self.pointer_move(dx, dy, out);
                }
            }
            Mode::Scroll => {
                self.moved = true;
                let c = self.centroid();
                out.push(TrackpadOutput::Scroll {
                    dx: c.0 - centroid_before.0,
                    dy: c.1 - centroid_before.1,
                });
            }
            Mode::Multi => {
                self.moved |= past_slop;
                let c = self.centroid();
                self.multi_travel.0 += c.0 - centroid_before.0;
                self.multi_travel.1 += c.1 - centroid_before.1;
            }
            Mode::Ignore => {}
        }
    }

    fn ended(&mut self, ev: TouchEvent, out: &mut Vec<TrackpadOutput>) {
        if self.fingers.remove(&ev.id).is_none() {
            return;
        }
        // A finger lifting while others stay moves the centroid; that is not a scroll.
        if self.mode == Mode::Drag && Some(ev.id) == self.primary {
            out.push(TrackpadOutput::ButtonUp(MouseButton::Left));
            self.mode = Mode::Ignore;
        }
        if !self.fingers.is_empty() {
            return;
        }
        let held = ev.time_ms.saturating_sub(self.start_ms);
        match self.mode {
            Mode::Pending => match self.max_fingers {
                1 if held >= self.config.long_press_ms => {
                    // Long press with no tick in between: press and release, as the tick would have.
                    out.push(TrackpadOutput::ButtonDown(MouseButton::Left));
                    out.push(TrackpadOutput::ButtonUp(MouseButton::Left));
                }
                1 if held <= self.config.tap_max_ms => {
                    out.push(TrackpadOutput::ButtonDown(MouseButton::Left));
                    out.push(TrackpadOutput::ButtonUp(MouseButton::Left));
                }
                2 if held <= self.config.tap_max_ms => self.gesture(Gesture::TwoFingerTap, out),
                _ => {}
            },
            Mode::Multi => self.multi_end(held, out),
            _ => {}
        }
        self.mode = Mode::Pending;
    }

    fn cancelled(&mut self, ev: TouchEvent, out: &mut Vec<TrackpadOutput>) {
        if self.fingers.remove(&ev.id).is_none() {
            return;
        }
        if self.mode == Mode::Drag {
            // An extra finger is ignored during a drag, so cancelling it does not end the drag.
            if Some(ev.id) != self.primary {
                return;
            }
            out.push(TrackpadOutput::ButtonUp(MouseButton::Left));
        }
        self.mode = if self.fingers.is_empty() {
            Mode::Pending
        } else {
            Mode::Ignore
        };
    }

    fn multi_end(&mut self, held: u64, out: &mut Vec<TrackpadOutput>) {
        if self.max_fingers != 3 {
            return;
        }
        let tap = !self.moved && held <= self.config.tap_max_ms;
        if let Some(g) = three_finger_gesture(self.multi_travel, self.config.swipe_min_px, tap) {
            self.gesture(g, out);
        }
    }

    fn check_long_press(&mut self, now_ms: u64, out: &mut Vec<TrackpadOutput>) {
        if self.mode == Mode::Pending
            && self.fingers.len() == 1
            && self.max_fingers == 1
            && now_ms.saturating_sub(self.start_ms) >= self.config.long_press_ms
        {
            self.mode = Mode::Drag;
            out.push(TrackpadOutput::ButtonDown(MouseButton::Left));
        }
    }

    fn gesture(&self, g: Gesture, out: &mut Vec<TrackpadOutput>) {
        push_gesture(&self.map, g, out);
    }

    fn pointer_move(&mut self, dx: f64, dy: f64, out: &mut Vec<TrackpadOutput>) {
        let x = dx * self.config.sensitivity + self.remainder.0;
        let y = dy * self.config.sensitivity + self.remainder.1;
        let (ix, iy) = (x.trunc(), y.trunc());
        self.remainder = (x - ix, y - iy);
        if ix != 0.0 || iy != 0.0 {
            out.push(TrackpadOutput::MouseMove {
                dx: ix as i32,
                dy: iy as i32,
            });
        }
    }

    fn reset_session(&mut self, now_ms: u64) {
        self.mode = Mode::Pending;
        self.start_ms = now_ms;
        self.max_fingers = 0;
        self.moved = false;
        self.origins.clear();
        self.multi_travel = (0.0, 0.0);
        self.remainder = (0.0, 0.0);
    }

    fn centroid(&self) -> (f64, f64) {
        mean(self.fingers.values().map(|f| f.last))
    }

    fn origin_centroid(&self) -> (f64, f64) {
        mean(
            self.fingers
                .keys()
                .filter_map(|id| self.origins.get(id).copied()),
        )
    }
}

impl Default for Trackpad {
    fn default() -> Self {
        Self::new(TrackpadConfig::default(), GestureMap::default())
    }
}

/// What the gesture map says for `g`, as outputs.
pub(crate) fn push_gesture(map: &GestureMap, g: Gesture, out: &mut Vec<TrackpadOutput>) {
    match map.resolve(g) {
        Some(TouchCommand::Click(b)) => {
            out.push(TrackpadOutput::ButtonDown(b));
            out.push(TrackpadOutput::ButtonUp(b));
        }
        Some(TouchCommand::Action(a)) => out.push(TrackpadOutput::Action(a)),
        Some(TouchCommand::ToggleKeyboard) => out.push(TrackpadOutput::ToggleKeyboard),
        None => {}
    }
}

/// The three-finger gesture for fingers whose centroid travelled `travel`: a swipe when it went at least
/// `swipe_min_px`, else a tap when `tap` says the touch was quick and still.
pub(crate) fn three_finger_gesture(
    travel: (f64, f64),
    swipe_min_px: f64,
    tap: bool,
) -> Option<Gesture> {
    let (tx, ty) = travel;
    if tx.abs().max(ty.abs()) >= swipe_min_px {
        Some(if tx.abs() > ty.abs() {
            if tx > 0.0 {
                Gesture::ThreeFingerSwipeRight
            } else {
                Gesture::ThreeFingerSwipeLeft
            }
        } else if ty > 0.0 {
            Gesture::ThreeFingerSwipeDown
        } else {
            Gesture::ThreeFingerSwipeUp
        })
    } else if tap {
        Some(Gesture::ThreeFingerTap)
    } else {
        None
    }
}

pub(crate) fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

pub(crate) fn mean(points: impl Iterator<Item = (f64, f64)>) -> (f64, f64) {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for (x, y) in points {
        sx += x;
        sy += y;
        n += 1.0;
    }
    if n == 0.0 {
        (0.0, 0.0)
    } else {
        (sx / n, sy / n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::*;
    use TrackpadOutput::{ButtonDown, ButtonUp, MouseMove, Scroll};

    #[allow(non_snake_case)]
    fn Action(a: crate::action::Action) -> TrackpadOutput {
        TrackpadOutput::Action(a)
    }

    fn ev(id: u64, phase: TouchPhase, x: f64, y: f64, t: u64) -> TouchEvent {
        TouchEvent::new(id, phase, x, y, t)
    }

    fn pad() -> Trackpad {
        Trackpad::new(
            TrackpadConfig {
                sensitivity: 1.0,
                ..TrackpadConfig::default()
            },
            GestureMap::default(),
        )
    }

    fn feed(p: &mut Trackpad, events: &[TouchEvent]) -> Vec<TrackpadOutput> {
        events.iter().flat_map(|&e| p.touch(e)).collect()
    }

    const LEFT_CLICK: [TrackpadOutput; 2] =
        [ButtonDown(MouseButton::Left), ButtonUp(MouseButton::Left)];
    const RIGHT_CLICK: [TrackpadOutput; 2] =
        [ButtonDown(MouseButton::Right), ButtonUp(MouseButton::Right)];

    #[test]
    fn quick_tap_left_clicks() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[
                ev(1, Started, 100.0, 100.0, 0),
                ev(1, Moved, 103.0, 101.0, 40),
                ev(1, Ended, 103.0, 101.0, 90),
            ],
        );
        assert_eq!(out, LEFT_CLICK);
    }

    #[test]
    fn slow_still_touch_under_long_press_does_nothing() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[
                ev(1, Started, 100.0, 100.0, 0),
                ev(1, Ended, 100.0, 100.0, 400),
            ],
        );
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn one_finger_moves_pointer_without_click() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[
                ev(1, Started, 100.0, 100.0, 0),
                ev(1, Moved, 120.0, 100.0, 20),
                ev(1, Moved, 125.0, 90.0, 40),
                ev(1, Ended, 125.0, 90.0, 60),
            ],
        );
        assert_eq!(
            out,
            [MouseMove { dx: 20, dy: 0 }, MouseMove { dx: 5, dy: -10 }]
        );
    }

    #[test]
    fn sensitivity_scales_and_keeps_subpixel_remainder() {
        let mut p = Trackpad::new(
            TrackpadConfig {
                sensitivity: 1.5,
                ..TrackpadConfig::default()
            },
            GestureMap::default(),
        );
        let mut out = feed(
            &mut p,
            &[ev(1, Started, 0.0, 0.0, 0), ev(1, Moved, 20.0, 0.0, 10)],
        );
        for i in 1..=4 {
            out.extend(p.touch(ev(1, Moved, 20.0 + i as f64, 0.0, 10 + i)));
        }
        let total: i32 = out
            .iter()
            .map(|o| if let MouseMove { dx, .. } = o { *dx } else { 0 })
            .sum();
        assert_eq!(total, 36, "24 px * 1.5, with no fraction lost: {out:?}");
    }

    #[test]
    fn two_finger_tap_uses_gesture_map() {
        let mut p = pad();
        let taps = [
            ev(1, Started, 100.0, 100.0, 0),
            ev(2, Started, 150.0, 100.0, 10),
            ev(1, Ended, 100.0, 100.0, 80),
            ev(2, Ended, 150.0, 100.0, 90),
        ];
        assert_eq!(feed(&mut p, &taps), RIGHT_CLICK);

        let mut map = GestureMap::empty();
        map.set(
            Gesture::TwoFingerTap,
            Some(TouchCommand::Action(Action::ToggleStats)),
        );
        p.set_gesture_map(map);
        assert_eq!(feed(&mut p, &taps), [Action(Action::ToggleStats)]);

        p.set_gesture_map(GestureMap::empty());
        assert!(feed(&mut p, &taps).is_empty());
    }

    #[test]
    fn two_finger_drag_scrolls_and_does_not_click() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[
                ev(1, Started, 100.0, 300.0, 0),
                ev(2, Started, 160.0, 300.0, 5),
                ev(1, Moved, 100.0, 280.0, 20),
                ev(2, Moved, 160.0, 280.0, 22),
                ev(1, Moved, 100.0, 260.0, 40),
                ev(2, Moved, 160.0, 260.0, 42),
                ev(1, Ended, 100.0, 260.0, 60),
                ev(2, Ended, 160.0, 260.0, 70),
            ],
        );
        assert!(out.iter().all(|o| matches!(o, Scroll { .. })), "{out:?}");
        let (sx, sy) = out.iter().fold((0.0, 0.0), |(ax, ay), o| match o {
            Scroll { dx, dy } => (ax + dx, ay + dy),
            _ => (ax, ay),
        });
        assert!(sx.abs() < 1e-9);
        assert!((sy - -40.0).abs() < 1e-9, "fingers moved up 40 px: {sy}");
    }

    #[test]
    fn second_finger_during_pointer_move_switches_to_scroll() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[
                ev(1, Started, 0.0, 0.0, 0),
                ev(1, Moved, 30.0, 0.0, 10),
                ev(2, Started, 60.0, 0.0, 20),
                ev(2, Moved, 60.0, 20.0, 30),
                ev(1, Ended, 30.0, 0.0, 40),
                ev(2, Ended, 60.0, 20.0, 50),
            ],
        );
        assert_eq!(
            out,
            [MouseMove { dx: 30, dy: 0 }, Scroll { dx: 0.0, dy: 10.0 }]
        );
    }

    #[test]
    fn long_press_by_tick_drags_until_lift() {
        let mut p = pad();
        let mut out = feed(
            &mut p,
            &[
                ev(1, Started, 100.0, 100.0, 0),
                ev(1, Moved, 102.0, 100.0, 200),
            ],
        );
        assert!(out.is_empty());
        assert!(p.tick(499).is_empty());
        out.extend(p.tick(500));
        assert!(p.dragging());
        assert!(p.tick(600).is_empty(), "the button is pressed once");
        out.extend(feed(
            &mut p,
            &[
                ev(1, Moved, 150.0, 120.0, 700),
                ev(1, Ended, 150.0, 120.0, 800),
            ],
        ));
        assert_eq!(
            out,
            [
                ButtonDown(MouseButton::Left),
                MouseMove { dx: 48, dy: 20 },
                ButtonUp(MouseButton::Left)
            ]
        );
        assert!(!p.dragging());
    }

    #[test]
    fn long_press_seen_on_a_still_move_event() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[ev(1, Started, 0.0, 0.0, 0), ev(1, Moved, 1.0, 0.0, 550)],
        );
        // The button goes down first, then the small move is part of the drag.
        assert_eq!(
            out,
            [ButtonDown(MouseButton::Left), MouseMove { dx: 1, dy: 0 }]
        );
    }

    #[test]
    fn long_press_without_tick_clicks_on_lift() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[ev(1, Started, 0.0, 0.0, 0), ev(1, Ended, 0.0, 0.0, 700)],
        );
        assert_eq!(out, LEFT_CLICK);
    }

    #[test]
    fn moving_before_long_press_is_not_a_drag() {
        let mut p = pad();
        let mut out = feed(
            &mut p,
            &[ev(1, Started, 0.0, 0.0, 0), ev(1, Moved, 40.0, 0.0, 100)],
        );
        out.extend(p.tick(900));
        out.extend(p.touch(ev(1, Ended, 40.0, 0.0, 1000)));
        assert_eq!(out, [MouseMove { dx: 40, dy: 0 }]);
    }

    #[test]
    fn three_finger_tap_and_swipes() {
        let three = |dx: f64, dy: f64, end: u64| {
            vec![
                ev(1, Started, 100.0, 300.0, 0),
                ev(2, Started, 150.0, 300.0, 5),
                ev(3, Started, 200.0, 300.0, 10),
                ev(1, Moved, 100.0 + dx, 300.0 + dy, 50),
                ev(2, Moved, 150.0 + dx, 300.0 + dy, 52),
                ev(3, Moved, 200.0 + dx, 300.0 + dy, 54),
                ev(1, Ended, 100.0 + dx, 300.0 + dy, end),
                ev(2, Ended, 150.0 + dx, 300.0 + dy, end),
                ev(3, Ended, 200.0 + dx, 300.0 + dy, end),
            ]
        };
        let mut p = pad();
        assert_eq!(
            feed(&mut p, &three(0.0, 0.0, 100)),
            [TrackpadOutput::ToggleKeyboard]
        );
        assert_eq!(
            feed(&mut p, &three(0.0, -150.0, 300)),
            [Action(Action::ToggleStats)]
        );
        assert_eq!(
            feed(&mut p, &three(0.0, 150.0, 300)),
            [Action(Action::PasteAsTyping)]
        );
        assert_eq!(
            feed(&mut p, &three(-150.0, 10.0, 300)),
            [Action(Action::NextDisplay)]
        );
        assert_eq!(
            feed(&mut p, &three(150.0, -10.0, 300)),
            [Action(Action::NextDisplay)]
        );
        // A short wobble that is neither a tap (too long) nor a swipe does nothing.
        assert!(feed(&mut p, &three(30.0, 0.0, 600)).is_empty());
    }

    #[test]
    fn cancel_releases_a_drag_and_sends_no_click() {
        let mut p = pad();
        let mut out = feed(&mut p, &[ev(1, Started, 0.0, 0.0, 0)]);
        out.extend(p.tick(600));
        out.extend(p.touch(ev(1, Cancelled, 0.0, 0.0, 650)));
        assert_eq!(out, LEFT_CLICK);

        let out = feed(
            &mut p,
            &[
                ev(5, Started, 0.0, 0.0, 1000),
                ev(5, Cancelled, 0.0, 0.0, 1050),
            ],
        );
        assert!(
            out.is_empty(),
            "a cancelled quick touch is not a tap: {out:?}"
        );
    }

    #[test]
    fn long_press_then_first_move_past_slop_drags_without_tick() {
        let mut p = pad();
        let out = feed(
            &mut p,
            &[
                ev(1, Started, 0.0, 0.0, 0),
                ev(1, Moved, 30.0, 0.0, 600),
                ev(1, Ended, 30.0, 0.0, 700),
            ],
        );
        assert_eq!(
            out,
            [
                ButtonDown(MouseButton::Left),
                MouseMove { dx: 30, dy: 0 },
                ButtonUp(MouseButton::Left)
            ]
        );
    }

    #[test]
    fn cancelling_an_extra_finger_keeps_the_drag() {
        let mut p = pad();
        let mut out = feed(&mut p, &[ev(1, Started, 0.0, 0.0, 0)]);
        out.extend(p.tick(600));
        out.extend(feed(
            &mut p,
            &[
                ev(2, Started, 50.0, 50.0, 650),
                ev(2, Cancelled, 50.0, 50.0, 700),
            ],
        ));
        assert!(p.dragging());
        out.extend(p.touch(ev(1, Ended, 0.0, 0.0, 800)));
        assert_eq!(out, LEFT_CLICK);
    }

    #[test]
    fn unknown_finger_events_are_ignored() {
        let mut p = pad();
        assert!(
            feed(
                &mut p,
                &[ev(9, Moved, 5.0, 5.0, 0), ev(9, Ended, 5.0, 5.0, 10)]
            )
            .is_empty()
        );
    }

    #[test]
    fn sessions_are_independent() {
        let mut p = pad();
        let tap = |t: u64| [ev(1, Started, 0.0, 0.0, t), ev(1, Ended, 0.0, 0.0, t + 50)];
        assert_eq!(feed(&mut p, &tap(0)), LEFT_CLICK);
        assert_eq!(feed(&mut p, &tap(5000)), LEFT_CLICK);
    }
}
