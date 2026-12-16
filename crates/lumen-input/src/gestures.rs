//! The touch gesture map: which touch gesture clicks or runs which action (for phones and tablets).
//!
//! Gesture recognition itself (counting fingers, telling a tap from a swipe) belongs to the touch layer;
//! this map only says what a recognised gesture means. The one recogniser here is [`Pinch`] (pinch to zoom
//! the picture), which stays on the phone and maps to nothing on the Host.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use crate::action::Action;
use crate::touch::{TouchEvent, TouchPhase, dist};

/// A recognised multi-finger gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gesture {
    TwoFingerTap,
    ThreeFingerTap,
    ThreeFingerSwipeUp,
    ThreeFingerSwipeDown,
    ThreeFingerSwipeLeft,
    ThreeFingerSwipeRight,
}

impl Gesture {
    pub const ALL: [Gesture; 6] = [
        Gesture::TwoFingerTap,
        Gesture::ThreeFingerTap,
        Gesture::ThreeFingerSwipeUp,
        Gesture::ThreeFingerSwipeDown,
        Gesture::ThreeFingerSwipeLeft,
        Gesture::ThreeFingerSwipeRight,
    ];

    /// The name used in the bindings file.
    pub fn name(self) -> &'static str {
        match self {
            Gesture::TwoFingerTap => "two_finger_tap",
            Gesture::ThreeFingerTap => "three_finger_tap",
            Gesture::ThreeFingerSwipeUp => "three_finger_swipe_up",
            Gesture::ThreeFingerSwipeDown => "three_finger_swipe_down",
            Gesture::ThreeFingerSwipeLeft => "three_finger_swipe_left",
            Gesture::ThreeFingerSwipeRight => "three_finger_swipe_right",
        }
    }

    pub(crate) fn from_name(s: &str) -> Option<Gesture> {
        Gesture::ALL.into_iter().find(|g| g.name().eq_ignore_ascii_case(s.trim()))
    }
}

impl fmt::Display for Gesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A mouse button the Host should see clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// What a gesture does: a click sent to the Host, the same local action a key combo runs, or showing and
/// hiding the phone's soft keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchCommand {
    Click(MouseButton),
    Action(Action),
    /// Show the soft keyboard, or hide it when it is up (`keyboard` in the bindings file). Touch only: a
    /// computer has a keyboard, so no key combo runs it.
    ToggleKeyboard,
}

impl FromStr for TouchCommand {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "left_click" => Ok(TouchCommand::Click(MouseButton::Left)),
            "middle_click" => Ok(TouchCommand::Click(MouseButton::Middle)),
            "right_click" => Ok(TouchCommand::Click(MouseButton::Right)),
            "keyboard" => Ok(TouchCommand::ToggleKeyboard),
            other => other.parse::<Action>().map(TouchCommand::Action).map_err(|e| e.to_string()),
        }
    }
}

/// Gesture to command. A gesture with no entry does nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GestureMap {
    map: BTreeMap<Gesture, TouchCommand>,
}

impl Default for GestureMap {
    /// Two-finger tap right-clicks, three-finger tap shows or hides the soft keyboard (option A of
    /// docs/ux.md; `three_finger_tap = "middle_click"` brings the middle click back), three-finger swipe up
    /// shows stats, down pastes the clipboard as typing, left and right switch to the next Host display.
    fn default() -> Self {
        let map = BTreeMap::from([
            (Gesture::TwoFingerTap, TouchCommand::Click(MouseButton::Right)),
            (Gesture::ThreeFingerTap, TouchCommand::ToggleKeyboard),
            (Gesture::ThreeFingerSwipeUp, TouchCommand::Action(Action::ToggleStats)),
            (Gesture::ThreeFingerSwipeDown, TouchCommand::Action(Action::PasteAsTyping)),
            (Gesture::ThreeFingerSwipeLeft, TouchCommand::Action(Action::NextDisplay)),
            (Gesture::ThreeFingerSwipeRight, TouchCommand::Action(Action::NextDisplay)),
        ]);
        Self { map }
    }
}

impl GestureMap {
    /// An empty map (every gesture does nothing).
    pub fn empty() -> Self {
        Self { map: BTreeMap::new() }
    }

    /// What `gesture` does, if anything.
    pub fn resolve(&self, gesture: Gesture) -> Option<TouchCommand> {
        self.map.get(&gesture).copied()
    }

    /// Set (`Some`) or clear (`None`) what `gesture` does.
    pub fn set(&mut self, gesture: Gesture, command: Option<TouchCommand>) {
        match command {
            Some(c) => self.map.insert(gesture, c),
            None => self.map.remove(&gesture),
        };
    }
}

/// Thresholds for telling a pinch from a two-finger scroll.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinchConfig {
    /// How far (pixels) the two fingers must spread apart or close in before it is a pinch.
    pub slop_px: f64,
}

impl Default for PinchConfig {
    fn default() -> Self {
        Self { slop_px: 40.0 }
    }
}

/// One step of a pinch: zoom by `ratio` about `from` (where the fingers' midpoint was, pixels), then follow
/// the midpoint to `to` (the drag that pans the picture).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinchMove {
    /// The new finger spread over the old one: above 1 spreads apart (zoom in), below 1 closes in.
    pub ratio: f64,
    pub from: (f64, f64),
    pub to: (f64, f64),
}

/// Recognises a two-finger pinch: two fingers down whose spread changes by [`PinchConfig::slop_px`], and by
/// more than their midpoint has travelled, so two fingers moving side by side stay a scroll (decided once
/// the midpoint has travelled half the slop, more than the spread changed). From then on
/// the pinch has the touch ([`Pinch::active`]) until every finger lifts: each move of the two fingers is a
/// [`PinchMove`] (zoom and pan together). The first one catches up with all the fingers did since the
/// second came down. A third finger, or one lifting, ends the moves; positions are pixels, as the caller
/// gives them.
#[derive(Debug, Clone, Default)]
pub struct Pinch {
    pub config: PinchConfig,
    /// Fingers down now and where they are.
    fingers: BTreeMap<u64, (f64, f64)>,
    /// The spread and midpoint when the second finger came down.
    start: Option<(f64, (f64, f64))>,
    /// The spread and midpoint at the last move of an active pinch.
    last: Option<(f64, (f64, f64))>,
    /// The pinch has this touch, until every finger lifts.
    active: bool,
    /// A third finger came, or the two fingers moved together (a scroll): no pinch until every finger lifts.
    spoiled: bool,
}

impl Pinch {
    pub fn new(config: PinchConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// True once a pinch was recognised, until every finger lifts: the touch is the pinch's, not the
    /// Host's.
    pub fn active(&self) -> bool {
        self.active
    }

    /// True while two fingers are down and it is not yet known whether they pinch or scroll: a caller that
    /// wants nothing of a pinch to reach the Host holds their updates back until this turns false (then
    /// [`Self::active`] says which). Their midpoint moving half [`PinchConfig::slop_px`], more than their
    /// spread changed, makes it a scroll.
    pub fn deciding(&self) -> bool {
        self.fingers.len() == 2 && !self.active && !self.spoiled && self.start.is_some()
    }

    /// Forget every finger.
    pub fn reset(&mut self) {
        *self = Self::new(self.config);
    }

    /// The spread and midpoint of the two fingers down, if exactly two are.
    fn shape(&self) -> Option<(f64, (f64, f64))> {
        if self.fingers.len() != 2 {
            return None;
        }
        let mut it = self.fingers.values().copied();
        let (a, b) = (it.next()?, it.next()?);
        Some((dist(a, b), ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)))
    }

    /// One touch update; a pinch step when it zooms or pans.
    pub fn touch(&mut self, ev: TouchEvent) -> Option<PinchMove> {
        match ev.phase {
            TouchPhase::Started => {
                self.fingers.insert(ev.id, (ev.x, ev.y));
                match self.fingers.len() {
                    2 => self.start = self.shape(),
                    n if n > 2 => {
                        self.spoiled = true;
                        self.start = None;
                        self.last = None;
                    }
                    _ => {}
                }
                None
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.fingers.remove(&ev.id);
                // Once a finger of the two lifts, the rest of the touch neither zooms nor pans.
                self.start = None;
                self.last = None;
                if self.fingers.is_empty() {
                    self.active = false;
                    self.spoiled = false;
                }
                None
            }
            TouchPhase::Moved => {
                let finger = self.fingers.get_mut(&ev.id)?;
                *finger = (ev.x, ev.y);
                if self.spoiled {
                    return None;
                }
                let (spread, mid) = self.shape()?;
                if let Some((last_spread, last_mid)) = self.last {
                    self.last = Some((spread, mid));
                    return Some(PinchMove {
                        ratio: ratio(spread, last_spread),
                        from: last_mid,
                        to: mid,
                    });
                }
                if self.active {
                    return None;
                }
                let (start_spread, start_mid) = self.start?;
                let change = (spread - start_spread).abs();
                let travel = dist(mid, start_mid);
                if travel >= self.config.slop_px / 2.0 && travel > change {
                    // Moving together: a two-finger scroll.
                    self.spoiled = true;
                    return None;
                }
                if change < self.config.slop_px || change <= travel {
                    return None;
                }
                self.active = true;
                self.last = Some((spread, mid));
                Some(PinchMove {
                    ratio: ratio(spread, start_spread),
                    from: start_mid,
                    to: mid,
                })
            }
        }
    }
}

fn ratio(now: f64, before: f64) -> f64 {
    if before > 0.0 && now > 0.0 {
        now / before
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(id: u64, phase: TouchPhase, x: f64, y: f64) -> TouchEvent {
        TouchEvent::new(id, phase, x, y, 0)
    }

    fn down(p: &mut Pinch, a: (f64, f64), b: (f64, f64)) {
        assert_eq!(p.touch(ev(1, TouchPhase::Started, a.0, a.1)), None);
        assert_eq!(p.touch(ev(2, TouchPhase::Started, b.0, b.1)), None);
    }

    #[test]
    fn spreading_fingers_is_a_pinch_after_the_slop() {
        let mut p = Pinch::default();
        down(&mut p, (400.0, 500.0), (600.0, 500.0));
        // 20 px wider: not yet.
        assert_eq!(p.touch(ev(2, TouchPhase::Moved, 620.0, 500.0)), None);
        assert!(!p.active());
        // 200 -> 300 px: the first step catches up with everything since the second finger came down.
        let m = p.touch(ev(2, TouchPhase::Moved, 700.0, 500.0)).expect("a pinch");
        assert!(p.active());
        assert!((m.ratio - 1.5).abs() < 1e-9, "{m:?}");
        assert_eq!((m.from, m.to), ((500.0, 500.0), (550.0, 500.0)));
        // Then each move is a step from the last one.
        let m = p.touch(ev(1, TouchPhase::Moved, 250.0, 500.0)).expect("a step");
        assert!((m.ratio - 1.5).abs() < 1e-9, "{m:?}");
        assert_eq!((m.from, m.to), ((550.0, 500.0), (475.0, 500.0)));
    }

    #[test]
    fn closing_in_zooms_out() {
        let mut p = Pinch::default();
        down(&mut p, (100.0, 100.0), (500.0, 500.0));
        let m = p.touch(ev(1, TouchPhase::Moved, 300.0, 300.0)).expect("a pinch");
        assert!(m.ratio < 1.0, "{m:?}");
    }

    #[test]
    fn side_by_side_fingers_scroll_not_pinch() {
        let mut p = Pinch::default();
        down(&mut p, (400.0, 500.0), (600.0, 500.0));
        // Both fingers go down 300 px in 10 px steps, one after the other, the second drifting 45 px
        // sideways on the way: the spread changes by less than the midpoint travels.
        for step in 1..=30 {
            let y = 500.0 + 10.0 * f64::from(step);
            assert_eq!(p.touch(ev(1, TouchPhase::Moved, 400.0, y)), None);
            let x = 600.0 + 1.5 * f64::from(step);
            assert_eq!(p.touch(ev(2, TouchPhase::Moved, x, y)), None);
        }
        assert!(!p.active());
        assert!(!p.deciding(), "a scroll is decided");
    }

    #[test]
    fn deciding_lasts_from_the_second_finger_to_the_verdict() {
        let mut p = Pinch::default();
        assert_eq!(p.touch(ev(1, TouchPhase::Started, 400.0, 500.0)), None);
        assert!(!p.deciding(), "one finger is no pinch");
        assert_eq!(p.touch(ev(2, TouchPhase::Started, 600.0, 500.0)), None);
        assert!(p.deciding());
        assert!(p.touch(ev(2, TouchPhase::Moved, 700.0, 500.0)).is_some());
        assert!(!p.deciding() && p.active());
        // A two-finger tap: lifting ends the wait.
        let mut p = Pinch::default();
        down(&mut p, (400.0, 500.0), (600.0, 500.0));
        p.touch(ev(1, TouchPhase::Ended, 400.0, 500.0));
        assert!(!p.deciding() && !p.active());
    }

    #[test]
    fn a_lone_finger_is_never_a_pinch() {
        let mut p = Pinch::default();
        assert_eq!(p.touch(ev(1, TouchPhase::Started, 0.0, 0.0)), None);
        assert_eq!(p.touch(ev(1, TouchPhase::Moved, 900.0, 900.0)), None);
        assert!(!p.active());
    }

    #[test]
    fn a_third_finger_spoils_it_until_all_lift() {
        let mut p = Pinch::default();
        down(&mut p, (400.0, 500.0), (600.0, 500.0));
        assert_eq!(p.touch(ev(3, TouchPhase::Started, 500.0, 700.0)), None);
        assert_eq!(p.touch(ev(3, TouchPhase::Ended, 500.0, 700.0)), None);
        assert_eq!(p.touch(ev(2, TouchPhase::Moved, 900.0, 500.0)), None);
        assert!(!p.active());
        for id in [1, 2] {
            p.touch(ev(id, TouchPhase::Ended, 0.0, 0.0));
        }
        down(&mut p, (400.0, 500.0), (600.0, 500.0));
        assert!(p.touch(ev(2, TouchPhase::Moved, 900.0, 500.0)).is_some());
    }

    #[test]
    fn lifting_a_finger_ends_the_steps_but_keeps_the_touch() {
        let mut p = Pinch::default();
        down(&mut p, (400.0, 500.0), (600.0, 500.0));
        assert!(p.touch(ev(2, TouchPhase::Moved, 900.0, 500.0)).is_some());
        assert_eq!(p.touch(ev(2, TouchPhase::Ended, 900.0, 500.0)), None);
        assert!(p.active(), "the last finger still belongs to the pinch");
        assert_eq!(p.touch(ev(1, TouchPhase::Moved, 100.0, 100.0)), None);
        // A finger coming back does not pinch again in the same touch.
        assert_eq!(p.touch(ev(4, TouchPhase::Started, 600.0, 500.0)), None);
        assert_eq!(p.touch(ev(4, TouchPhase::Moved, 900.0, 900.0)), None);
        p.touch(ev(1, TouchPhase::Ended, 0.0, 0.0));
        p.touch(ev(4, TouchPhase::Ended, 0.0, 0.0));
        assert!(!p.active());
    }
}
