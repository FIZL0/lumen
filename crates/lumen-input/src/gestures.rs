//! The touch gesture map: which touch gesture clicks or runs which action (for phones and tablets).
//!
//! Gesture recognition itself (counting fingers, telling a tap from a swipe) belongs to the touch layer;
//! this map only says what a recognised gesture means.

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use crate::action::Action;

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
