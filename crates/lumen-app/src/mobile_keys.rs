//! The phone Stream screen's keyboard controls: the soft keyboard toggle and the extra-keys row.
//!
//! Soft keyboards on Android and iOS send text, not keys, and many give no usable key event for Esc, Tab,
//! the arrows or the modifiers (docs/mobile.md, "Android input and keyboard"). The Stream screen on a phone
//! therefore has a toolbar button that shows and hides the soft keyboard, and a row of extra keys above it:
//! Esc, Tab, Ctrl, Shift, Alt, Super and the four arrows ([`ExtraKey::ROW`]).
//!
//! Ctrl, Shift, Alt and Super in the row are sticky: a tap latches the modifier, and it applies to the next
//! key (another extra key, a key from the soft keyboard, or Backspace), sent to the Host as a whole chord
//! (modifiers down, key down, key up, modifiers up). A second tap on a latched modifier unlatches it. No key
//! is ever left held on the Host between taps, so nothing can get stuck down when the phone loses focus.
//!
//! Text the soft keyboard commits is sent as US-layout key presses wherever a character has a key, as
//! Moonlight's clients do: Sunshine on Linux types UTF-8 text packets with Ctrl+Shift+U, hex, Enter, which
//! many apps (an xterm) show as hex codes. Characters with no key (accents, emoji, other scripts) still go as
//! UTF-8 text packets. With a modifier latched, the first character's key takes it (Ctrl + `c` is the C key
//! with Ctrl); the rest of the commit is plain again. A newline is always the Enter key and a tab the Tab key.
//!
//! Option A of docs/ux.md adds two pieces. The ⋯ button on the toolbar opens a panel of [`more_keys`]: a
//! button for each of the person's Key combos (from their bindings), then Home, End, PgUp, PgDn, Insert,
//! Delete and PrintScreen ([`NAV_KEYS`]), and F1 to F12. The toolbar stays docked at the bottom while
//! the soft keyboard is hidden; [`KeyboardHandle`] is the old edge handle's place, no longer drawn.
//! A three-finger tap opens the keyboard too (lumen-input's default gesture map).
//!
//! This module is plain logic with no platform or UI code: the shell draws [`ExtraKey::ROW`] as buttons
//! (highlighting [`MobileKeys::is_latched`]) in `shell/overlay/extra_keys.rs`, and calls [`MobileKeys`] from
//! its button and soft keyboard handlers (`shell/soft_keys.rs`).

use std::collections::BTreeSet;

use lumen_input::{Action, Bindings, Key};
use lumen_proto::input::{InputPacket, text_packets};

use crate::keymap::{HostKeyboard, host_key};

/// One button of the extra-keys row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExtraKey {
    Esc,
    Tab,
    Ctrl,
    Shift,
    Alt,
    Super,
    Left,
    Up,
    Down,
    Right,
}

impl ExtraKey {
    /// The row, left to right.
    pub const ROW: [ExtraKey; 10] = [
        ExtraKey::Esc,
        ExtraKey::Tab,
        ExtraKey::Ctrl,
        ExtraKey::Shift,
        ExtraKey::Alt,
        ExtraKey::Super,
        ExtraKey::Left,
        ExtraKey::Up,
        ExtraKey::Down,
        ExtraKey::Right,
    ];

    /// The button's label.
    pub fn label(self) -> &'static str {
        match self {
            ExtraKey::Esc => "Esc",
            ExtraKey::Tab => "Tab",
            ExtraKey::Ctrl => "Ctrl",
            ExtraKey::Shift => "Shift",
            ExtraKey::Alt => "Alt",
            ExtraKey::Super => "Super",
            ExtraKey::Left => "←",
            ExtraKey::Up => "↑",
            ExtraKey::Down => "↓",
            ExtraKey::Right => "→",
        }
    }

    /// The key it sends.
    pub fn key(self) -> Key {
        match self {
            ExtraKey::Esc => Key::Escape,
            ExtraKey::Tab => Key::Tab,
            ExtraKey::Ctrl => Key::LeftCtrl,
            ExtraKey::Shift => Key::LeftShift,
            ExtraKey::Alt => Key::LeftAlt,
            ExtraKey::Super => Key::LeftSuper,
            ExtraKey::Left => Key::Left,
            ExtraKey::Up => Key::Up,
            ExtraKey::Down => Key::Down,
            ExtraKey::Right => Key::Right,
        }
    }

    /// True for the sticky modifiers (Ctrl, Shift, Alt, Super).
    pub fn is_modifier(self) -> bool {
        matches!(
            self,
            ExtraKey::Ctrl | ExtraKey::Shift | ExtraKey::Alt | ExtraKey::Super
        )
    }
}

/// One button of the ⋯ panel: one of the person's Key combos, one of [`NAV_KEYS`], or an F-key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoreKey {
    /// Runs the action the person's Key combo runs.
    Combo(Action),
    /// One of [`NAV_KEYS`], sent with the latched modifiers (Shift + End).
    Nav(Key),
    /// F1 to F12, sent with the latched modifiers (Alt + F4).
    F(u8),
}

/// The ⋯ panel's keys that soft keyboards lack, besides the F-keys, in order.
pub const NAV_KEYS: [Key; 7] = [
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    Key::Insert,
    Key::Delete,
    Key::PrintScreen,
];

/// Key combo actions with no use on a phone: there are no system keys to grab, and the Stream is always
/// full screen.
const NOT_ON_PHONE: [Action; 2] = [Action::ToggleGrab, Action::ToggleFullscreen];

impl MoreKey {
    /// The button's label.
    pub fn label(self) -> String {
        match self {
            MoreKey::Combo(action) => combo_label(action).to_string(),
            MoreKey::Nav(Key::PageUp) => "PgUp".to_string(),
            MoreKey::Nav(Key::PageDown) => "PgDn".to_string(),
            MoreKey::Nav(key) => key.name().to_string(),
            MoreKey::F(n) => format!("F{n}"),
        }
    }

    /// The key the button sends; None for a Key combo button.
    pub fn key(self) -> Option<Key> {
        const F: [Key; 12] = [
            Key::F1,
            Key::F2,
            Key::F3,
            Key::F4,
            Key::F5,
            Key::F6,
            Key::F7,
            Key::F8,
            Key::F9,
            Key::F10,
            Key::F11,
            Key::F12,
        ];
        match self {
            MoreKey::Nav(key) => Some(key),
            MoreKey::F(n @ 1..=12) => Some(F[usize::from(n) - 1]),
            _ => None,
        }
    }
}

/// A short button label for a Key combo's action (the cheat sheet's names, cut to fit a phone).
fn combo_label(action: Action) -> &'static str {
    match action {
        Action::ToggleGrab => "Input grab",
        Action::ToggleFullscreen => "Fullscreen",
        Action::Quit => "End Stream",
        Action::NextDisplay => "Next display",
        Action::ToggleStats => "Stats",
        Action::PasteAsTyping => "Paste as typing",
        Action::SendCtrlAltDel => "Ctrl+Alt+Del",
        Action::TogglePortrait => "Portrait",
        Action::FitPicture => "Fit picture",
    }
}

/// The ⋯ panel's buttons, in order: a button for each action the person's bindings give a Key combo (an
/// action they unbound has none), then [`NAV_KEYS`] and F1 to F12. Input grab and fullscreen are left
/// out, as they mean nothing on a phone.
pub fn more_keys(bindings: &Bindings) -> Vec<MoreKey> {
    Action::ALL
        .into_iter()
        .filter(|a| !NOT_ON_PHONE.contains(a) && bindings.key_for(*a).is_some())
        .map(MoreKey::Combo)
        .chain(NAV_KEYS.map(MoreKey::Nav))
        .chain((1..=12).map(MoreKey::F))
        .collect()
}

/// What a tap on a ⋯ panel button asks for.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MorePress {
    /// Packets for the Host.
    pub packets: Vec<InputPacket>,
    /// A local action for the shell to run.
    pub action: Option<Action>,
}

/// The screen edge the keyboard handle rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HandleSide {
    Left,
    #[default]
    Right,
}

/// The keyboard handle: a round button on the edge of the phone's Stream screen that opens the soft keyboard
/// when tapped. It is dragged up and down its edge, and across to the other edge; let go, it rests on the
/// nearer edge. All sizes are in points, in a screen (the safe area) whose top-left corner is (0, 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyboardHandle {
    side: HandleSide,
    /// Where it rests along the edge: 0 at the top of its travel, 1 at the bottom.
    along: f32,
    /// While dragged: its top-left corner, following the finger.
    dragged: Option<(f32, f32)>,
}

impl Default for KeyboardHandle {
    /// On the right edge, a little below the middle (where the concept put it, and where a right thumb
    /// reaches).
    fn default() -> Self {
        Self {
            side: HandleSide::Right,
            along: 0.52,
            dragged: None,
        }
    }
}

impl KeyboardHandle {
    /// The handle's width and height: big enough for a finger.
    pub const SIZE: f32 = 44.0;
    /// The gap between the handle and the screen's edges.
    pub const MARGIN: f32 = 6.0;

    pub fn side(&self) -> HandleSide {
        self.side
    }

    /// Whether a finger is dragging it.
    pub fn is_dragged(&self) -> bool {
        self.dragged.is_some()
    }

    /// Its top-left corner on a `width` x `height` screen, always wholly on the screen (a screen too small
    /// for it puts it at the margin).
    pub fn position(&self, width: f32, height: f32) -> (f32, f32) {
        let (x, y) = match self.dragged {
            Some(at) => at,
            None => {
                let x = match self.side {
                    HandleSide::Left => Self::MARGIN,
                    HandleSide::Right => width - Self::SIZE - Self::MARGIN,
                };
                (x, Self::MARGIN + self.along * travel(height))
            }
        };
        (clamp_on(x, width), clamp_on(y, height))
    }

    /// A finger moved it by (`dx`, `dy`) on a `width` x `height` screen.
    pub fn drag(&mut self, dx: f32, dy: f32, width: f32, height: f32) {
        let (x, y) = self.position(width, height);
        self.dragged = Some((clamp_on(x + dx, width), clamp_on(y + dy, height)));
    }

    /// The finger let go: it rests on the nearer edge, where it was along it.
    pub fn drop(&mut self, width: f32, height: f32) {
        let Some((x, y)) = self.dragged.take() else {
            return;
        };
        self.side = if x + Self::SIZE / 2.0 < width / 2.0 {
            HandleSide::Left
        } else {
            HandleSide::Right
        };
        let travel = travel(height);
        self.along = if travel > 0.0 {
            ((y - Self::MARGIN) / travel).clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
}

/// How far the handle's top can move along an edge `length` points long.
fn travel(length: f32) -> f32 {
    (length - KeyboardHandle::SIZE - 2.0 * KeyboardHandle::MARGIN).max(0.0)
}

/// `at` kept so the handle lies wholly on an edge `length` points long, inside the margins.
fn clamp_on(at: f32, length: f32) -> f32 {
    at.clamp(
        KeyboardHandle::MARGIN,
        KeyboardHandle::MARGIN + travel(length),
    )
}

/// The US-layout key for a character, and whether it needs Shift. None for characters no key types.
pub fn char_key(c: char) -> Option<(Key, bool)> {
    #[rustfmt::skip]
    const LETTERS: [Key; 26] = [
        Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::J, Key::K, Key::L,
        Key::M, Key::N, Key::O, Key::P, Key::Q, Key::R, Key::S, Key::T, Key::U, Key::V, Key::W, Key::X,
        Key::Y, Key::Z,
    ];
    #[rustfmt::skip]
    const DIGITS: [Key; 10] = [
        Key::Digit0, Key::Digit1, Key::Digit2, Key::Digit3, Key::Digit4, Key::Digit5, Key::Digit6,
        Key::Digit7, Key::Digit8, Key::Digit9,
    ];
    let plain = |k| Some((k, false));
    let shifted = |k| Some((k, true));
    match c {
        'a'..='z' => plain(LETTERS[(c as u8 - b'a') as usize]),
        'A'..='Z' => shifted(LETTERS[(c as u8 - b'A') as usize]),
        '0'..='9' => plain(DIGITS[(c as u8 - b'0') as usize]),
        ' ' => plain(Key::Space),
        '\n' | '\r' => plain(Key::Enter),
        '\t' => plain(Key::Tab),
        '-' => plain(Key::Minus),
        '_' => shifted(Key::Minus),
        '=' => plain(Key::Equal),
        '+' => shifted(Key::Equal),
        '[' => plain(Key::LeftBracket),
        '{' => shifted(Key::LeftBracket),
        ']' => plain(Key::RightBracket),
        '}' => shifted(Key::RightBracket),
        '\\' => plain(Key::Backslash),
        '|' => shifted(Key::Backslash),
        ';' => plain(Key::Semicolon),
        ':' => shifted(Key::Semicolon),
        '\'' => plain(Key::Quote),
        '"' => shifted(Key::Quote),
        '`' => plain(Key::Backquote),
        '~' => shifted(Key::Backquote),
        ',' => plain(Key::Comma),
        '<' => shifted(Key::Comma),
        '.' => plain(Key::Period),
        '>' => shifted(Key::Period),
        '/' => plain(Key::Slash),
        '?' => shifted(Key::Slash),
        '!' => shifted(Key::Digit1),
        '@' => shifted(Key::Digit2),
        '#' => shifted(Key::Digit3),
        '$' => shifted(Key::Digit4),
        '%' => shifted(Key::Digit5),
        '^' => shifted(Key::Digit6),
        '&' => shifted(Key::Digit7),
        '*' => shifted(Key::Digit8),
        '(' => shifted(Key::Digit9),
        ')' => shifted(Key::Digit0),
        _ => None,
    }
}

/// The phone Stream screen's keyboard state: whether the soft keyboard is shown, and the latched modifiers.
#[derive(Debug, Default, Clone)]
pub struct MobileKeys {
    soft_keyboard: bool,
    latched: BTreeSet<ExtraKey>,
    /// The ⋯ panel is open (only while the soft keyboard is shown).
    more: bool,
    /// Where the keyboard handle is, for this Stream.
    handle: KeyboardHandle,
}

impl MobileKeys {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether the soft keyboard (and the extra-keys row) should be shown.
    pub fn soft_keyboard_shown(&self) -> bool {
        self.soft_keyboard
    }

    /// The toolbar button: shows or hides the soft keyboard, and returns the new state for the shell to
    /// apply (`set_ime_allowed` on Android, first responder on iOS). Hiding it drops latched modifiers.
    pub fn toggle_soft_keyboard(&mut self) -> bool {
        self.set_soft_keyboard(!self.soft_keyboard);
        self.soft_keyboard
    }

    /// Shows or hides the soft keyboard (the system hid it, or a hardware keyboard was attached).
    pub fn set_soft_keyboard(&mut self, shown: bool) {
        self.soft_keyboard = shown;
        if !shown {
            self.latched.clear();
            self.more = false;
        }
    }

    /// Whether the ⋯ panel (the person's Key combo buttons, [`NAV_KEYS`] and the F-keys) is open.
    pub fn more_shown(&self) -> bool {
        self.more
    }

    /// The ⋯ button: opens or closes the panel, with the soft keyboard shown or hidden (the toolbar stays
    /// docked at the bottom then). Hiding the keyboard closes it. Returns whether it is open now.
    pub fn toggle_more(&mut self) -> bool {
        self.more = !self.more;
        self.more
    }

    /// The keyboard handle, drawn while the soft keyboard is hidden.
    pub fn handle(&self) -> KeyboardHandle {
        self.handle
    }

    /// The handle moved (dragged or let go).
    pub fn set_handle(&mut self, handle: KeyboardHandle) {
        self.handle = handle;
    }

    /// A tap on a ⋯ panel button. A key is sent as a tap with the latched modifiers. Ctrl+Alt+Del is sent as
    /// that chord. Any other Key combo button gives back its action for the shell to run, as the Key combo
    /// would. Either way the latch is used up, and the panel stays open for the next tap.
    pub fn press_more(&mut self, key: MoreKey, kb: &mut HostKeyboard) -> MorePress {
        match key {
            MoreKey::Nav(_) | MoreKey::F(_) => MorePress {
                packets: key
                    .key()
                    .map(|k| self.tap(k, false, kb))
                    .unwrap_or_default(),
                action: None,
            },
            MoreKey::Combo(Action::SendCtrlAltDel) => {
                self.latched = BTreeSet::from([ExtraKey::Ctrl, ExtraKey::Alt]);
                MorePress {
                    packets: self.tap(Key::Delete, false, kb),
                    action: None,
                }
            }
            MoreKey::Combo(action) => {
                self.latched.clear();
                MorePress {
                    packets: Vec::new(),
                    action: Some(action),
                }
            }
        }
    }

    /// Whether a sticky modifier button is latched (draw it highlighted).
    pub fn is_latched(&self, key: ExtraKey) -> bool {
        self.latched.contains(&key)
    }

    /// Whether any sticky modifier is latched (the next key goes as a chord).
    pub fn has_latched(&self) -> bool {
        !self.latched.is_empty()
    }

    /// Drops the latched modifiers without sending anything (the Stream screen lost focus).
    pub fn clear_latched(&mut self) {
        self.latched.clear();
    }

    /// A tap on an extra-keys button. A modifier latches or unlatches and sends nothing; any other key is
    /// sent as a tap with the latched modifiers, which are then released.
    pub fn press(&mut self, key: ExtraKey, kb: &mut HostKeyboard) -> Vec<InputPacket> {
        if key.is_modifier() {
            if !self.latched.remove(&key) {
                self.latched.insert(key);
            }
            return Vec::new();
        }
        self.tap(key.key(), false, kb)
    }

    /// A key the soft keyboard sends as a key rather than text (Backspace, Enter), with the latched
    /// modifiers.
    pub fn key(&mut self, key: Key, kb: &mut HostKeyboard) -> Vec<InputPacket> {
        self.tap(key, false, kb)
    }

    /// Text the soft keyboard committed. Each character with a US-layout key ([`char_key`]) is sent as that
    /// key (with Shift when it needs it); newlines (`\n`, `\r` or `\r\n`) are Enter and tabs Tab. Runs of
    /// other characters (accents, emoji, other scripts) go as UTF-8 text packets. With a modifier latched,
    /// the first character takes the modifiers and the latch is released: a latch covers one key, even when
    /// the keyboard commits a whole word at once.
    pub fn commit_text(&mut self, text: &str, kb: &mut HostKeyboard) -> Vec<InputPacket> {
        let mut packets = Vec::new();
        let mut run = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\r' && chars.peek() == Some(&'\n') {
                continue;
            }
            match char_key(c) {
                Some((k, shift)) => {
                    packets.extend(text_packets(&run));
                    run.clear();
                    packets.extend(self.tap(k, shift, kb));
                }
                None => {
                    // A character with no key takes no modifier, and uses the latch up all the same.
                    self.latched.clear();
                    run.push(c);
                }
            }
        }
        packets.extend(text_packets(&run));
        self.latched.clear();
        packets
    }

    /// One key tap with the latched modifiers (and Shift when asked), releasing the latch.
    fn tap(&mut self, key: Key, shift: bool, kb: &mut HostKeyboard) -> Vec<InputPacket> {
        let packets = self.chord(key, shift, kb);
        self.latched.clear();
        packets
    }

    /// Modifiers down, key down, key up, modifiers up (in reverse order).
    fn chord(&self, key: Key, shift: bool, kb: &mut HostKeyboard) -> Vec<InputPacket> {
        let mut mods: Vec<Key> = self.latched.iter().map(|m| m.key()).collect();
        // A latched Shift already covers a character that needs it.
        if shift && !self.latched.contains(&ExtraKey::Shift) {
            mods.push(Key::LeftShift);
        }
        let mut packets = Vec::new();
        let mut send = |k: Key, down: bool| {
            if let Some(hk) = host_key(k) {
                packets.push(kb.packet(hk, down));
            }
        };
        for &m in &mods {
            send(m, true);
        }
        send(key, true);
        send(key, false);
        for &m in mods.iter().rev() {
            send(m, false);
        }
        packets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_proto::input::{Key as HostKey, Modifiers, key_packet};

    fn down(k: HostKey, m: Modifiers) -> InputPacket {
        key_packet(k, true, m)
    }
    fn up(k: HostKey, m: Modifiers) -> InputPacket {
        key_packet(k, false, m)
    }

    #[test]
    fn row_is_esc_tab_modifiers_arrows() {
        let labels: Vec<_> = ExtraKey::ROW.iter().map(|k| k.label()).collect();
        assert_eq!(
            labels,
            [
                "Esc", "Tab", "Ctrl", "Shift", "Alt", "Super", "←", "↑", "↓", "→"
            ]
        );
        let mods: Vec<_> = ExtraKey::ROW.iter().filter(|k| k.is_modifier()).collect();
        assert_eq!(
            mods,
            [
                &ExtraKey::Ctrl,
                &ExtraKey::Shift,
                &ExtraKey::Alt,
                &ExtraKey::Super
            ]
        );
    }

    #[test]
    fn toggle_shows_and_hides_and_hiding_drops_latches() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        assert!(!mk.soft_keyboard_shown());
        assert!(mk.toggle_soft_keyboard());
        assert!(mk.press(ExtraKey::Ctrl, &mut kb).is_empty());
        assert!(mk.is_latched(ExtraKey::Ctrl));
        assert!(!mk.toggle_soft_keyboard());
        assert!(!mk.is_latched(ExtraKey::Ctrl));
    }

    #[test]
    fn plain_extra_keys_send_a_tap() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        for (extra, hk) in [
            (ExtraKey::Esc, HostKey::Escape),
            (ExtraKey::Tab, HostKey::Tab),
            (ExtraKey::Left, HostKey::Left),
            (ExtraKey::Up, HostKey::Up),
            (ExtraKey::Down, HostKey::Down),
            (ExtraKey::Right, HostKey::Right),
        ] {
            let got = mk.press(extra, &mut kb);
            assert_eq!(
                got,
                [down(hk, Modifiers::NONE), up(hk, Modifiers::NONE)],
                "{extra:?}"
            );
        }
        assert_eq!(kb.modifiers(), Modifiers::NONE);
    }

    #[test]
    fn latched_modifiers_wrap_the_next_key_then_release() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        assert!(mk.press(ExtraKey::Ctrl, &mut kb).is_empty());
        assert!(mk.press(ExtraKey::Alt, &mut kb).is_empty());
        let ca = Modifiers::CTRL | Modifiers::ALT;
        let got = mk.press(ExtraKey::Left, &mut kb);
        assert_eq!(
            got,
            [
                down(HostKey::LeftCtrl, Modifiers::CTRL),
                down(HostKey::LeftAlt, ca),
                down(HostKey::Left, ca),
                up(HostKey::Left, ca),
                up(HostKey::LeftAlt, Modifiers::CTRL),
                up(HostKey::LeftCtrl, Modifiers::NONE),
            ]
        );
        assert!(!mk.is_latched(ExtraKey::Ctrl) && !mk.is_latched(ExtraKey::Alt));
        // The next key is plain again.
        assert_eq!(
            mk.press(ExtraKey::Esc, &mut kb),
            [
                down(HostKey::Escape, Modifiers::NONE),
                up(HostKey::Escape, Modifiers::NONE)
            ]
        );
    }

    #[test]
    fn second_tap_unlatches() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        mk.press(ExtraKey::Super, &mut kb);
        assert!(mk.is_latched(ExtraKey::Super));
        assert!(mk.press(ExtraKey::Super, &mut kb).is_empty());
        assert!(!mk.is_latched(ExtraKey::Super));
        assert_eq!(mk.press(ExtraKey::Tab, &mut kb).len(), 2);
    }

    #[test]
    fn text_without_keys_goes_as_utf8_with_newline_as_enter() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        let mut want = text_packets("é👋");
        want.push(down(HostKey::Enter, Modifiers::NONE));
        want.push(up(HostKey::Enter, Modifiers::NONE));
        want.extend(text_packets("ü"));
        assert_eq!(mk.commit_text("é👋\nü", &mut kb), want);
        assert!(mk.commit_text("", &mut kb).is_empty());
    }

    #[test]
    fn text_with_a_latched_modifier_is_sent_as_keys() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        mk.press(ExtraKey::Ctrl, &mut kb);
        let cs = Modifiers::CTRL | Modifiers::SHIFT;
        assert_eq!(
            mk.commit_text("T", &mut kb),
            [
                down(HostKey::LeftCtrl, Modifiers::CTRL),
                down(HostKey::LeftShift, cs),
                down(HostKey::T, cs),
                up(HostKey::T, cs),
                up(HostKey::LeftShift, Modifiers::CTRL),
                up(HostKey::LeftCtrl, Modifiers::NONE),
            ]
        );
        // The latch is used up: the next character is a plain key.
        assert_eq!(
            mk.commit_text("c", &mut kb),
            [
                down(HostKey::C, Modifiers::NONE),
                up(HostKey::C, Modifiers::NONE)
            ]
        );
    }

    #[test]
    fn latched_text_without_a_key_falls_back_to_utf8() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        mk.press(ExtraKey::Ctrl, &mut kb);
        let got = mk.commit_text("é", &mut kb);
        assert_eq!(got, text_packets("é"));
        assert_eq!(kb.modifiers(), Modifiers::NONE);
    }

    #[test]
    fn latch_covers_only_the_first_character_of_a_commit() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        mk.press(ExtraKey::Ctrl, &mut kb);
        let mut want = vec![
            down(HostKey::LeftCtrl, Modifiers::CTRL),
            down(HostKey::A, Modifiers::CTRL),
            up(HostKey::A, Modifiers::CTRL),
            up(HostKey::LeftCtrl, Modifiers::NONE),
        ];
        want.push(down(HostKey::B, Modifiers::NONE));
        want.push(up(HostKey::B, Modifiers::NONE));
        assert_eq!(mk.commit_text("ab", &mut kb), want);
        assert!(!mk.is_latched(ExtraKey::Ctrl));
    }

    #[test]
    fn crlf_is_one_enter_and_tab_is_the_tab_key() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        let enter = [
            down(HostKey::Enter, Modifiers::NONE),
            up(HostKey::Enter, Modifiers::NONE),
        ];
        let tab = [
            down(HostKey::Tab, Modifiers::NONE),
            up(HostKey::Tab, Modifiers::NONE),
        ];
        let mut want = text_packets("é");
        want.extend(enter.clone());
        want.extend(tab.clone());
        want.extend(enter.clone());
        assert_eq!(mk.commit_text("é\r\n\t\r", &mut kb), want);
    }

    #[test]
    fn backspace_takes_the_latched_modifier() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        mk.press(ExtraKey::Ctrl, &mut kb);
        assert_eq!(
            mk.key(Key::Backspace, &mut kb),
            [
                down(HostKey::LeftCtrl, Modifiers::CTRL),
                down(HostKey::Backspace, Modifiers::CTRL),
                up(HostKey::Backspace, Modifiers::CTRL),
                up(HostKey::LeftCtrl, Modifiers::NONE),
            ]
        );
        assert_eq!(
            mk.key(Key::Backspace, &mut kb),
            [
                down(HostKey::Backspace, Modifiers::NONE),
                up(HostKey::Backspace, Modifiers::NONE)
            ]
        );
    }

    fn tap(k: HostKey) -> [InputPacket; 2] {
        [down(k, Modifiers::NONE), up(k, Modifiers::NONE)]
    }

    fn shifted_tap(k: HostKey) -> [InputPacket; 4] {
        let s = Modifiers::SHIFT;
        [
            down(HostKey::LeftShift, s),
            down(k, s),
            up(k, s),
            up(HostKey::LeftShift, Modifiers::NONE),
        ]
    }

    // B11: Sunshine on Linux types text packets as Ctrl+Shift+U, hex, Enter, so a plain ASCII commit must
    // reach the Host as key presses, not text.
    #[test]
    fn plain_ascii_commit_becomes_key_chords() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        let mut want = Vec::new();
        want.extend(tap(HostKey::L));
        want.extend(tap(HostKey::U));
        want.extend(tap(HostKey::Space));
        want.extend(shifted_tap(HostKey::T));
        want.extend(shifted_tap(HostKey::Digit1));
        assert_eq!(mk.commit_text("lu T!", &mut kb), want);
        assert_eq!(kb.modifiers(), Modifiers::NONE);
    }

    #[test]
    fn emoji_and_accents_stay_text_packets_between_keys() {
        let mut mk = MobileKeys::new();
        let mut kb = HostKeyboard::default();
        let mut want = Vec::new();
        want.extend(tap(HostKey::A));
        want.extend(text_packets("👋é"));
        want.extend(tap(HostKey::B));
        assert_eq!(mk.commit_text("a👋éb", &mut kb), want);
        assert_eq!(mk.commit_text("👋", &mut kb), text_packets("👋"));
    }

    #[test]
    fn every_printable_ascii_has_a_key() {
        for c in (0x20u8..0x7f).map(char::from) {
            assert!(char_key(c).is_some(), "{c:?} has no key");
        }
    }
}
