//! The other two Touch modes (docs/features.md section 4), beside Trackpad mode in [`crate::touch`]:
//!
//! * [`DirectTouch`]: the Host's pointer jumps to the finger, as on a touch screen. A tap left-clicks where the
//!   finger is, a second tap close by in time and place clicks on the same spot (a double click), moving the
//!   finger drags with the left button, and a long press (held still for [`DirectConfig::long_press_ms`])
//!   right-clicks. Two fingers moving scroll, and two- and three-finger taps and three-finger swipes are
//!   [`Gesture`]s, as in Trackpad mode.
//! * [`TouchPassthrough`]: every finger reaches the Host as a touch of its own, for touch apps on the Host.
//!   lumen reads no gestures from it.
//!
//! Both are pure, like [`crate::Trackpad`]: the caller passes each touch event with its own time stamp in
//! milliseconds, and calls [`DirectTouch::tick`] while a finger is held so the long press comes without a lift.

use std::collections::BTreeMap;

use crate::gestures::{Gesture, GestureMap, MouseButton};
use crate::touch::{
    TouchEvent, TouchPhase, TrackpadOutput, dist, mean, push_gesture, three_finger_gesture,
};

/// Thresholds for Direct touch. The defaults are Artemis's (`AbsoluteTouchContext`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectConfig {
    /// Holding one finger still this long right-clicks.
    pub long_press_ms: u64,
    /// Movement (pixels) under this still counts as holding still.
    pub slop_px: f64,
    /// A tap this soon after the last one (from its lift to this touch)...
    pub double_tap_ms: u64,
    /// ...and this close to it (pixels) clicks on the same spot, so the Host sees a double click.
    pub double_tap_px: f64,
    /// Two- and three-finger touches longer than this are not taps.
    pub tap_max_ms: u64,
    /// A three-finger move at least this long (pixels) is a swipe.
    pub swipe_min_px: f64,
}

impl Default for DirectConfig {
    fn default() -> Self {
        Self {
            long_press_ms: 650,
            slop_px: 30.0,
            double_tap_ms: 250,
            double_tap_px: 60.0,
            tap_max_ms: 250,
            swipe_min_px: 80.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Not decided yet: a tap, a long press, a drag or a two-finger touch.
    Pending,
    /// One finger dragging with the left button held.
    Drag,
    /// Two fingers scrolling.
    Scroll,
    /// Three or more fingers: a tap or a swipe, decided when the last finger lifts.
    Multi,
    /// Nothing more comes from this touch session (a long press already right-clicked, or it was cancelled).
    Ignore,
}

/// The Direct touch recogniser. One per Stream window. Its [`TrackpadOutput::PointerAt`] points are in the
/// touch events' pixels; the caller maps them onto the Stream.
#[derive(Debug, Clone)]
pub struct DirectTouch {
    config: DirectConfig,
    map: GestureMap,
    /// Each finger down and where it is now.
    fingers: BTreeMap<u64, (f64, f64)>,
    /// Where each finger started.
    origins: BTreeMap<u64, (f64, f64)>,
    mode: Mode,
    /// The finger that places the pointer (the first one down).
    primary: Option<u64>,
    start_ms: u64,
    max_fingers: usize,
    /// Any finger moved past the slop in this session.
    moved: bool,
    /// Where this session put the pointer when its first finger came down.
    anchor: (f64, f64),
    /// Sum of the centroid's movement while three or more fingers are down.
    multi_travel: (f64, f64),
    /// Where and when (lift time) the last tap clicked, for a double click on the same spot.
    last_tap: Option<((f64, f64), u64)>,
}

impl DirectTouch {
    pub fn new(config: DirectConfig, map: GestureMap) -> Self {
        Self {
            config,
            map,
            fingers: BTreeMap::new(),
            origins: BTreeMap::new(),
            mode: Mode::Pending,
            primary: None,
            start_ms: 0,
            max_fingers: 0,
            moved: false,
            anchor: (0.0, 0.0),
            multi_travel: (0.0, 0.0),
            last_tap: None,
        }
    }

    /// Replace the gesture map (after the bindings file changes).
    pub fn set_gesture_map(&mut self, map: GestureMap) {
        self.map = map;
    }

    pub fn config(&self) -> &DirectConfig {
        &self.config
    }

    /// Whether the left button is held for a drag.
    pub fn dragging(&self) -> bool {
        self.mode == Mode::Drag
    }

    /// When a still finger would turn into a long press (ms), while one finger alone is down and undecided.
    pub fn long_press_at(&self) -> Option<u64> {
        (self.mode == Mode::Pending && self.fingers.len() == 1 && self.max_fingers == 1)
            .then_some(self.start_ms + self.config.long_press_ms)
    }

    /// Feed one touch event; returns what to send, in order.
    pub fn touch(&mut self, ev: TouchEvent) -> Vec<TrackpadOutput> {
        let mut out = Vec::new();
        match ev.phase {
            TouchPhase::Started => self.started(ev, &mut out),
            TouchPhase::Moved => self.moved_finger(ev, &mut out),
            TouchPhase::Ended => self.ended(ev, &mut out),
            TouchPhase::Cancelled => self.cancelled(ev, &mut out),
        }
        out
    }

    /// Call with the current time while a finger may be held still; right-clicks after a long press.
    pub fn tick(&mut self, now_ms: u64) -> Vec<TrackpadOutput> {
        let mut out = Vec::new();
        self.check_long_press(now_ms, &mut out);
        out
    }

    fn started(&mut self, ev: TouchEvent, out: &mut Vec<TrackpadOutput>) {
        if self.fingers.is_empty() {
            self.mode = Mode::Pending;
            self.start_ms = ev.time_ms;
            self.max_fingers = 0;
            self.moved = false;
            self.origins.clear();
            self.multi_travel = (0.0, 0.0);
            self.primary = Some(ev.id);
            // A tap close to the last one, soon after it, lands on the same spot.
            let here = (ev.x, ev.y);
            self.anchor = match self.last_tap.take() {
                Some((at, lifted))
                    if ev.time_ms.saturating_sub(lifted) <= self.config.double_tap_ms
                        && dist(at, here) <= self.config.double_tap_px =>
                {
                    at
                }
                _ => here,
            };
            out.push(TrackpadOutput::PointerAt {
                x: self.anchor.0,
                y: self.anchor.1,
            });
        }
        self.fingers.insert(ev.id, (ev.x, ev.y));
        self.origins.insert(ev.id, (ev.x, ev.y));
        let n = self.fingers.len();
        self.max_fingers = self.max_fingers.max(n);
        match self.mode {
            // A drag keeps going with its one finger; extra fingers are ignored.
            Mode::Drag | Mode::Ignore => {}
            _ if n >= 3 => self.mode = Mode::Multi,
            _ => {}
        }
    }

    fn moved_finger(&mut self, ev: TouchEvent, out: &mut Vec<TrackpadOutput>) {
        if !self.fingers.contains_key(&ev.id) {
            return;
        }
        // A finger held still past the long press right-clicks before this move counts.
        self.check_long_press(ev.time_ms, out);

        let centroid_before = self.centroid();
        self.fingers.insert(ev.id, (ev.x, ev.y));
        let origin = self.origins.get(&ev.id).copied().unwrap_or((ev.x, ev.y));
        let past_slop = dist((ev.x, ev.y), origin) > self.config.slop_px;

        match self.mode {
            Mode::Pending => {
                if !past_slop {
                    return;
                }
                self.moved = true;
                match self.fingers.len() {
                    // The finger left from a two-finger touch: it neither drags nor clicks.
                    1 if self.max_fingers > 1 || Some(ev.id) != self.primary => {
                        self.mode = Mode::Ignore;
                    }
                    1 => {
                        // The button goes down where the pointer was put, then follows the finger.
                        self.mode = Mode::Drag;
                        out.push(TrackpadOutput::ButtonDown(MouseButton::Left));
                        out.push(TrackpadOutput::PointerAt { x: ev.x, y: ev.y });
                    }
                    2 => {
                        self.mode = Mode::Scroll;
                        let (c, o) = (self.centroid(), self.origin_centroid());
                        out.push(TrackpadOutput::Scroll {
                            dx: c.0 - o.0,
                            dy: c.1 - o.1,
                        });
                    }
                    _ => self.mode = Mode::Multi,
                }
            }
            Mode::Drag => {
                if Some(ev.id) == self.primary {
                    out.push(TrackpadOutput::PointerAt { x: ev.x, y: ev.y });
                }
            }
            Mode::Scroll => {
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
                    // A long press with no tick in between: the right click it would have sent.
                    out.push(TrackpadOutput::ButtonDown(MouseButton::Right));
                    out.push(TrackpadOutput::ButtonUp(MouseButton::Right));
                }
                1 => {
                    out.push(TrackpadOutput::ButtonDown(MouseButton::Left));
                    out.push(TrackpadOutput::ButtonUp(MouseButton::Left));
                    self.last_tap = Some((self.anchor, ev.time_ms));
                }
                2 if !self.moved && held <= self.config.tap_max_ms => {
                    push_gesture(&self.map, Gesture::TwoFingerTap, out)
                }
                _ => {}
            },
            Mode::Multi if self.max_fingers == 3 => {
                let tap = !self.moved && held <= self.config.tap_max_ms;
                if let Some(g) =
                    three_finger_gesture(self.multi_travel, self.config.swipe_min_px, tap)
                {
                    push_gesture(&self.map, g, out);
                }
            }
            _ => {}
        }
        self.mode = Mode::Pending;
    }

    fn cancelled(&mut self, ev: TouchEvent, out: &mut Vec<TrackpadOutput>) {
        if self.fingers.remove(&ev.id).is_none() {
            return;
        }
        self.last_tap = None;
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

    fn check_long_press(&mut self, now_ms: u64, out: &mut Vec<TrackpadOutput>) {
        if self.long_press_at().is_some_and(|at| now_ms >= at) {
            self.mode = Mode::Ignore;
            out.push(TrackpadOutput::ButtonDown(MouseButton::Right));
            out.push(TrackpadOutput::ButtonUp(MouseButton::Right));
        }
    }

    fn centroid(&self) -> (f64, f64) {
        mean(self.fingers.values().copied())
    }

    fn origin_centroid(&self) -> (f64, f64) {
        mean(
            self.fingers
                .keys()
                .filter_map(|id| self.origins.get(id).copied()),
        )
    }
}

impl Default for DirectTouch {
    fn default() -> Self {
        Self::new(DirectConfig::default(), GestureMap::default())
    }
}

/// What a passed-through touch says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostTouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One touch for the Host, in Touch passthrough.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostTouch {
    /// The Host's id for this finger: the smallest one free when it came down, so ids stay small.
    pub pointer_id: u32,
    pub phase: HostTouchPhase,
    /// Position in the touch events' physical pixels; the caller maps it onto the Stream.
    pub x: f64,
    pub y: f64,
}

/// Touch passthrough: hands every finger to the Host as a touch of its own. One per Stream window.
#[derive(Debug, Clone, Default)]
pub struct TouchPassthrough {
    /// Each finger down (the platform's id) and the Host's id for it.
    fingers: BTreeMap<u64, u32>,
}

impl TouchPassthrough {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fingers down now.
    pub fn down(&self) -> usize {
        self.fingers.len()
    }

    /// Feed one touch event; returns the touch for the Host, if any. A move or lift of a finger that never
    /// came down is dropped.
    pub fn touch(&mut self, ev: TouchEvent) -> Option<HostTouch> {
        let (pointer_id, phase) = match ev.phase {
            TouchPhase::Started => {
                // The same id starting again (its lift was lost) keeps its Host id.
                let id = match self.fingers.get(&ev.id) {
                    Some(&id) => id,
                    None => {
                        let id = (0u32..)
                            .find(|i| !self.fingers.values().any(|v| v == i))
                            .unwrap_or(0);
                        self.fingers.insert(ev.id, id);
                        id
                    }
                };
                (id, HostTouchPhase::Down)
            }
            TouchPhase::Moved => (*self.fingers.get(&ev.id)?, HostTouchPhase::Move),
            TouchPhase::Ended => (self.fingers.remove(&ev.id)?, HostTouchPhase::Up),
            TouchPhase::Cancelled => (self.fingers.remove(&ev.id)?, HostTouchPhase::Cancel),
        };
        Some(HostTouch {
            pointer_id,
            phase,
            x: ev.x,
            y: ev.y,
        })
    }

    /// Forget every finger (focus lost, the Stream ends). True when some were down, so the caller tells the
    /// Host to cancel its touches.
    pub fn release(&mut self) -> bool {
        let any = !self.fingers.is_empty();
        self.fingers.clear();
        any
    }
}
