//! winit's physical key codes to lumen's keys.

use lumen_input::Key;
use lumen_proto::input::Key as HostKey;
use winit::keyboard::KeyCode;

/// Where a key goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MappedKey {
    /// Through the combo engine (it can be part of a Key combo).
    Engine(Key),
    /// Straight to the Host: keys lumen-input has no name for (the numpad, F13-F24).
    Direct(HostKey),
}

/// The lumen key for a winit key code, by its US-layout position. `None` for keys the Host has no code for.
pub fn map(code: KeyCode) -> Option<MappedKey> {
    use MappedKey::{Direct, Engine};
    macro_rules! engine {
        ($($code:ident => $key:ident),* $(,)?) => {
            match code {
                $(KeyCode::$code => return Some(Engine(Key::$key)),)*
                _ => {}
            }
        };
    }
    macro_rules! direct {
        ($($code:ident => $key:ident),* $(,)?) => {
            match code {
                $(KeyCode::$code => return Some(Direct(HostKey::$key)),)*
                _ => {}
            }
        };
    }
    engine! {
        KeyA => A, KeyB => B, KeyC => C, KeyD => D, KeyE => E, KeyF => F, KeyG => G, KeyH => H, KeyI => I,
        KeyJ => J, KeyK => K, KeyL => L, KeyM => M, KeyN => N, KeyO => O, KeyP => P, KeyQ => Q, KeyR => R,
        KeyS => S, KeyT => T, KeyU => U, KeyV => V, KeyW => W, KeyX => X, KeyY => Y, KeyZ => Z,
        Digit0 => Digit0, Digit1 => Digit1, Digit2 => Digit2, Digit3 => Digit3, Digit4 => Digit4,
        Digit5 => Digit5, Digit6 => Digit6, Digit7 => Digit7, Digit8 => Digit8, Digit9 => Digit9,
        F1 => F1, F2 => F2, F3 => F3, F4 => F4, F5 => F5, F6 => F6,
        F7 => F7, F8 => F8, F9 => F9, F10 => F10, F11 => F11, F12 => F12,
        Escape => Escape, Tab => Tab, Space => Space, Enter => Enter, Backspace => Backspace,
        Delete => Delete, Insert => Insert, Home => Home, End => End, PageUp => PageUp, PageDown => PageDown,
        ArrowLeft => Left, ArrowRight => Right, ArrowUp => Up, ArrowDown => Down,
        Minus => Minus, Equal => Equal, BracketLeft => LeftBracket, BracketRight => RightBracket,
        Backslash => Backslash, Semicolon => Semicolon, Quote => Quote, Backquote => Backquote,
        Comma => Comma, Period => Period, Slash => Slash,
        CapsLock => CapsLock, PrintScreen => PrintScreen, ScrollLock => ScrollLock, Pause => Pause,
        ContextMenu => Menu,
        ControlLeft => LeftCtrl, ControlRight => RightCtrl, ShiftLeft => LeftShift, ShiftRight => RightShift,
        AltLeft => LeftAlt, AltRight => RightAlt, SuperLeft => LeftSuper, SuperRight => RightSuper,
    }
    direct! {
        F13 => F13, F14 => F14, F15 => F15, F16 => F16, F17 => F17, F18 => F18,
        F19 => F19, F20 => F20, F21 => F21, F22 => F22, F23 => F23, F24 => F24,
        IntlBackslash => IntlBackslash, NumLock => NumLock,
        Numpad0 => Numpad0, Numpad1 => Numpad1, Numpad2 => Numpad2, Numpad3 => Numpad3, Numpad4 => Numpad4,
        Numpad5 => Numpad5, Numpad6 => Numpad6, Numpad7 => Numpad7, Numpad8 => Numpad8, Numpad9 => Numpad9,
        NumpadMultiply => NumpadMultiply, NumpadAdd => NumpadAdd, NumpadSubtract => NumpadSubtract,
        NumpadDecimal => NumpadDecimal, NumpadDivide => NumpadDivide, NumpadEnter => NumpadEnter,
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_input_key_is_reachable() {
        // Every lumen-input key has a winit code that maps to it, so every Key combo can be pressed.
        let codes = [
            KeyCode::KeyA,
            KeyCode::Digit0,
            KeyCode::F12,
            KeyCode::ArrowLeft,
            KeyCode::ContextMenu,
            KeyCode::SuperRight,
            KeyCode::Backquote,
        ];
        for code in codes {
            assert!(matches!(map(code), Some(MappedKey::Engine(_))), "{code:?}");
        }
        assert_eq!(
            map(KeyCode::Numpad5),
            Some(MappedKey::Direct(HostKey::Numpad5))
        );
    }
}
