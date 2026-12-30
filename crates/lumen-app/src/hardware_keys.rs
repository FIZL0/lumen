//! Which keys of an iPad's or iPhone's hardware keyboard go to the Host as real key presses.
//!
//! On iOS a hardware keyboard types into the Swift host's hidden text field, and what it types reaches the Host
//! as text ([`crate::soft_keyboard`]), in the layout the person picked. Keys that type nothing (Tab, Esc, the
//! arrows, F1) and chords with Ctrl would be lost there. The field therefore asks [`HardwareKeys`] about every
//! key first: a key taken here goes to the Host as a press and a release, and the field never sees it, so no
//! key is sent twice.
//!
//! Ctrl goes to the Host at once. Shift and Alt wait until a key taken here needs them: with a letter they only
//! choose the character, which arrives as text with the Shift it needs. Command, and any key pressed with it,
//! stays with iOS, as the Super keys stay local while Input grab is off. With the Command key set to send Ctrl
//! ([`HardwareKeys::set_command_sends_ctrl`]) it is handled as Ctrl is: it and its chords are taken, still named as
//! the Super keys here, and the combo engine makes Ctrl of them.

use winit::keyboard::KeyCode;

/// A key press (true) or release (false) for the Host.
pub type KeyChange = (KeyCode, bool);

/// The keys held on the hardware keyboard, as far as the Host is concerned.
#[derive(Debug, Default)]
pub struct HardwareKeys {
    /// Command is Ctrl to the Host.
    command_sends_ctrl: bool,
    /// Ctrl, Shift and Alt keys held (Command too when it is Ctrl to the Host), and whether the Host was told.
    modifiers: Vec<(KeyCode, bool)>,
    /// Command keys held that stay with iOS.
    command: Vec<KeyCode>,
    /// Other keys the Host was told are down.
    taken: Vec<KeyCode>,
}

impl HardwareKeys {
    pub const NONE: Self = Self {
        command_sends_ctrl: false,
        modifiers: Vec::new(),
        command: Vec::new(),
        taken: Vec::new(),
    };

    /// Sets whether Command is Ctrl to the Host. A change forgets every key held, as [`Self::release_all`] does.
    pub fn set_command_sends_ctrl(&mut self, on: bool, out: &mut Vec<KeyChange>) {
        if self.command_sends_ctrl != on {
            self.release_all(out);
            self.command_sends_ctrl = on;
        }
    }

    pub fn command_sends_ctrl(&self) -> bool {
        self.command_sends_ctrl
    }

    /// A key went down. True when it was taken: it must not reach the text field too.
    pub fn press(&mut self, code: KeyCode, out: &mut Vec<KeyChange>) -> bool {
        if is_command(code) && !self.command_sends_ctrl {
            self.command.push(code);
            return false;
        }
        if is_modifier(code) || is_command(code) {
            if !self.modifiers.iter().any(|(m, _)| *m == code) {
                self.modifiers.push((code, false));
            }
            if self.ctrl_held() && self.command.is_empty() {
                self.send_modifiers(out);
            }
            return false;
        }
        if !self.command.is_empty() {
            return false;
        }
        if types_text(code, !self.modifiers.is_empty()) && !self.ctrl_held() {
            // The text brings its own Shift: one still down on the Host from a chord would mix with it.
            for (m, sent) in &mut self.modifiers {
                if std::mem::take(sent) {
                    out.push((*m, false));
                }
            }
            return false;
        }
        self.send_modifiers(out);
        if !self.taken.contains(&code) {
            self.taken.push(code);
        }
        out.push((code, true));
        true
    }

    /// A key went up. True when its press was taken.
    pub fn release(&mut self, code: KeyCode, out: &mut Vec<KeyChange>) -> bool {
        self.command.retain(|c| *c != code);
        if let Some(i) = self.modifiers.iter().position(|(m, _)| *m == code) {
            if is_command(code) {
                // iOS may keep the release of a key pressed with Command to itself.
                out.extend(self.taken.drain(..).map(|c| (c, false)));
            }
            if self.modifiers.remove(i).1 {
                out.push((code, false));
            }
            return false;
        }
        let Some(i) = self.taken.iter().position(|c| *c == code) else {
            return false;
        };
        self.taken.remove(i);
        out.push((code, false));
        true
    }

    /// Forgets every key, with a release for each one the Host was told is down: the text field lost the focus or
    /// lumen is no longer in front, so the real releases may never come.
    pub fn release_all(&mut self, out: &mut Vec<KeyChange>) {
        self.command.clear();
        let modifiers = std::mem::take(&mut self.modifiers);
        let taken = std::mem::take(&mut self.taken);
        out.extend(taken.into_iter().map(|c| (c, false)));
        out.extend(
            modifiers
                .into_iter()
                .filter(|(_, sent)| *sent)
                .map(|(m, _)| (m, false)),
        );
    }

    fn ctrl_held(&self) -> bool {
        self.modifiers
            .iter()
            .any(|(m, _)| matches!(m, KeyCode::ControlLeft | KeyCode::ControlRight) || is_command(*m))
    }

    fn send_modifiers(&mut self, out: &mut Vec<KeyChange>) {
        for (m, sent) in &mut self.modifiers {
            if !std::mem::replace(sent, true) {
                out.push((*m, true));
            }
        }
    }
}

fn is_command(code: KeyCode) -> bool {
    matches!(code, KeyCode::SuperLeft | KeyCode::SuperRight)
}

fn is_modifier(code: KeyCode) -> bool {
    use KeyCode as K;
    matches!(
        code,
        K::ControlLeft | K::ControlRight | K::ShiftLeft | K::ShiftRight | K::AltLeft | K::AltRight
    )
}

/// Whether the text field turns this key into text. Return and Backspace do so only alone: with a modifier
/// `held` the text would lose it (Shift+Return).
fn types_text(code: KeyCode, held: bool) -> bool {
    use KeyCode as K;
    match code {
        K::Enter | K::NumpadEnter | K::Backspace => !held,
        K::Escape | K::Tab | K::Delete | K::Insert | K::Home | K::End | K::PageUp | K::PageDown => {
            false
        }
        K::ArrowLeft | K::ArrowRight | K::ArrowUp | K::ArrowDown => false,
        K::PrintScreen | K::ScrollLock | K::Pause | K::ContextMenu => false,
        _ => !F_KEYS.contains(&code),
    }
}

#[rustfmt::skip]
const LETTERS: [KeyCode; 26] = [
    KeyCode::KeyA, KeyCode::KeyB, KeyCode::KeyC, KeyCode::KeyD, KeyCode::KeyE, KeyCode::KeyF, KeyCode::KeyG,
    KeyCode::KeyH, KeyCode::KeyI, KeyCode::KeyJ, KeyCode::KeyK, KeyCode::KeyL, KeyCode::KeyM, KeyCode::KeyN,
    KeyCode::KeyO, KeyCode::KeyP, KeyCode::KeyQ, KeyCode::KeyR, KeyCode::KeyS, KeyCode::KeyT, KeyCode::KeyU,
    KeyCode::KeyV, KeyCode::KeyW, KeyCode::KeyX, KeyCode::KeyY, KeyCode::KeyZ,
];
#[rustfmt::skip]
const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6,
    KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9, KeyCode::Digit0,
];
#[rustfmt::skip]
const NUMPAD: [KeyCode; 10] = [
    KeyCode::Numpad1, KeyCode::Numpad2, KeyCode::Numpad3, KeyCode::Numpad4, KeyCode::Numpad5, KeyCode::Numpad6,
    KeyCode::Numpad7, KeyCode::Numpad8, KeyCode::Numpad9, KeyCode::Numpad0,
];
#[rustfmt::skip]
const F_KEYS: [KeyCode; 24] = [
    KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4, KeyCode::F5, KeyCode::F6, KeyCode::F7, KeyCode::F8,
    KeyCode::F9, KeyCode::F10, KeyCode::F11, KeyCode::F12, KeyCode::F13, KeyCode::F14, KeyCode::F15, KeyCode::F16,
    KeyCode::F17, KeyCode::F18, KeyCode::F19, KeyCode::F20, KeyCode::F21, KeyCode::F22, KeyCode::F23, KeyCode::F24,
];

/// The key for a `UIKey.keyCode`, a usage number of the USB HID keyboard page. None for keys left to iOS: Caps
/// Lock and Num Lock, whose effect is already in the text, and keys the Host has no code for.
pub fn from_hid(usage: u16) -> Option<KeyCode> {
    use KeyCode as K;
    let nth = |first: u16| usize::from(usage - first);
    Some(match usage {
        0x04..=0x1D => LETTERS[nth(0x04)],
        0x1E..=0x27 => DIGITS[nth(0x1E)],
        0x28 => K::Enter,
        0x29 => K::Escape,
        0x2A => K::Backspace,
        0x2B => K::Tab,
        0x2C => K::Space,
        0x2D => K::Minus,
        0x2E => K::Equal,
        0x2F => K::BracketLeft,
        0x30 => K::BracketRight,
        // 0x32 is the same key on keyboards with a tall Return.
        0x31 | 0x32 => K::Backslash,
        0x33 => K::Semicolon,
        0x34 => K::Quote,
        0x35 => K::Backquote,
        0x36 => K::Comma,
        0x37 => K::Period,
        0x38 => K::Slash,
        0x3A..=0x45 => F_KEYS[nth(0x3A)],
        0x46 => K::PrintScreen,
        0x47 => K::ScrollLock,
        0x48 => K::Pause,
        0x49 => K::Insert,
        0x4A => K::Home,
        0x4B => K::PageUp,
        0x4C => K::Delete,
        0x4D => K::End,
        0x4E => K::PageDown,
        0x4F => K::ArrowRight,
        0x50 => K::ArrowLeft,
        0x51 => K::ArrowDown,
        0x52 => K::ArrowUp,
        0x54 => K::NumpadDivide,
        0x55 => K::NumpadMultiply,
        0x56 => K::NumpadSubtract,
        0x57 => K::NumpadAdd,
        0x58 => K::NumpadEnter,
        0x59..=0x62 => NUMPAD[nth(0x59)],
        0x63 => K::NumpadDecimal,
        0x64 => K::IntlBackslash,
        0x65 => K::ContextMenu,
        0x68..=0x73 => F_KEYS[nth(0x68) + 12],
        0xE0 => K::ControlLeft,
        0xE1 => K::ShiftLeft,
        0xE2 => K::AltLeft,
        0xE3 => K::SuperLeft,
        0xE4 => K::ControlRight,
        0xE5 => K::ShiftRight,
        0xE6 => K::AltRight,
        0xE7 => K::SuperRight,
        _ => return None,
    })
}
