//! Platform-neutral key names, modifiers and key events.
//!
//! The platform capture layer maps its own key codes (evdev, Win32 virtual keys, macOS key codes, UIKit,
//! Android) to [`Key`]; the combo engine and the bindings file only see these names.

use std::fmt;
use std::str::FromStr;

macro_rules! keys {
    ($($variant:ident => $name:literal $(| $alias:literal)*),* $(,)?) => {
        /// A physical key, by its US-layout position.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Key {
            $($variant,)*
        }

        impl Key {
            /// Every key, in declaration order.
            pub const ALL: &'static [Key] = &[$(Key::$variant,)*];

            /// The name used in the bindings file.
            pub fn name(self) -> &'static str {
                match self {
                    $(Key::$variant => $name,)*
                }
            }

            fn from_name(s: &str) -> Option<Key> {
                $(
                    if s.eq_ignore_ascii_case($name) $(|| s.eq_ignore_ascii_case($alias))* {
                        return Some(Key::$variant);
                    }
                )*
                None
            }
        }
    };
}

keys! {
    A => "A", B => "B", C => "C", D => "D", E => "E", F => "F", G => "G", H => "H", I => "I",
    J => "J", K => "K", L => "L", M => "M", N => "N", O => "O", P => "P", Q => "Q", R => "R",
    S => "S", T => "T", U => "U", V => "V", W => "W", X => "X", Y => "Y", Z => "Z",
    Digit0 => "0", Digit1 => "1", Digit2 => "2", Digit3 => "3", Digit4 => "4",
    Digit5 => "5", Digit6 => "6", Digit7 => "7", Digit8 => "8", Digit9 => "9",
    F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6",
    F7 => "F7", F8 => "F8", F9 => "F9", F10 => "F10", F11 => "F11", F12 => "F12",
    Escape => "Escape" | "Esc",
    Tab => "Tab",
    Space => "Space",
    Enter => "Enter" | "Return",
    Backspace => "Backspace",
    Delete => "Delete" | "Del",
    Insert => "Insert" | "Ins",
    Home => "Home",
    End => "End",
    PageUp => "PageUp",
    PageDown => "PageDown",
    Left => "Left",
    Right => "Right",
    Up => "Up",
    Down => "Down",
    Minus => "Minus",
    Equal => "Equal",
    LeftBracket => "LeftBracket",
    RightBracket => "RightBracket",
    Backslash => "Backslash",
    Semicolon => "Semicolon",
    Quote => "Quote",
    Backquote => "Backquote" | "Grave",
    Comma => "Comma",
    Period => "Period",
    Slash => "Slash",
    CapsLock => "CapsLock",
    PrintScreen => "PrintScreen",
    ScrollLock => "ScrollLock",
    Pause => "Pause",
    Menu => "Menu",
    LeftCtrl => "LeftCtrl",
    RightCtrl => "RightCtrl",
    LeftShift => "LeftShift",
    RightShift => "RightShift",
    LeftAlt => "LeftAlt",
    RightAlt => "RightAlt",
    LeftSuper => "LeftSuper" | "LeftMeta" | "LeftWin",
    RightSuper => "RightSuper" | "RightMeta" | "RightWin",
}

impl Key {
    /// The modifier this key is, if it is one.
    pub fn modifier(self) -> Option<Modifier> {
        match self {
            Key::LeftCtrl | Key::RightCtrl => Some(Modifier::Ctrl),
            Key::LeftShift | Key::RightShift => Some(Modifier::Shift),
            Key::LeftAlt | Key::RightAlt => Some(Modifier::Alt),
            Key::LeftSuper | Key::RightSuper => Some(Modifier::Super),
            _ => None,
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A key name that is not in the list of [`Key`] names.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown key name \"{0}\"")]
pub struct UnknownKey(pub String);

impl FromStr for Key {
    type Err = UnknownKey;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Key::from_name(s.trim()).ok_or_else(|| UnknownKey(s.to_string()))
    }
}

/// A modifier, either side's key counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
}

impl Modifier {
    pub const ALL: [Modifier; 4] = [Modifier::Ctrl, Modifier::Alt, Modifier::Shift, Modifier::Super];

    pub fn name(self) -> &'static str {
        match self {
            Modifier::Ctrl => "Ctrl",
            Modifier::Alt => "Alt",
            Modifier::Shift => "Shift",
            Modifier::Super => "Super",
        }
    }

    /// The left-hand key of this modifier (what lumen sends when it makes up a key press).
    pub fn left_key(self) -> Key {
        match self {
            Modifier::Ctrl => Key::LeftCtrl,
            Modifier::Alt => Key::LeftAlt,
            Modifier::Shift => Key::LeftShift,
            Modifier::Super => Key::LeftSuper,
        }
    }
}

impl fmt::Display for Modifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Modifier {
    type Err = UnknownKey;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        let m = match s.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Modifier::Ctrl,
            "alt" | "option" => Modifier::Alt,
            "shift" => Modifier::Shift,
            "super" | "meta" | "win" | "cmd" | "command" => Modifier::Super,
            _ => return Err(UnknownKey(s.to_string())),
        };
        Ok(m)
    }
}

/// A key going down (`pressed`, repeats included) or up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub pressed: bool,
}

impl KeyEvent {
    pub fn down(key: Key) -> Self {
        Self { key, pressed: true }
    }
    pub fn up(key: Key) -> Self {
        Self { key, pressed: false }
    }
}
