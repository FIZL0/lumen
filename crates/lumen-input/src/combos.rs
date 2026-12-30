//! The key combo engine: decides, for each key event, whether it goes to the Host or runs a local action.
//!
//! Rules:
//!
//! * Holding the prefix (default Ctrl+Alt+Shift, and no other modifier) and pressing a bound key runs that
//!   key's action. Before the action, every key the Host holds down gets a key-up, so the Host never keeps
//!   the prefix modifiers stuck; the combo key itself never reaches the Host.
//! * While input grab is on, every other key goes to the Host, Super and Alt+Tab included (the platform
//!   layer grabs them from the local system; this engine only decides).
//! * While input grab is off, the Super keys stay with the local system and everything else goes to the
//!   Host, as moonlight-qt does.
//! * With [`ComboEngine::set_super_sends_ctrl`] on (a Mac's Command key), a Super key reaches the Host as the Ctrl
//!   key of its side, with input grab on or off. The prefix still sees the key as Super, and keys sent with
//!   [`ComboEngine::send_chord`] stay as they are. While both are held, the Host has one Ctrl key down, until
//!   the last of them is let go.
//! * When grab drops (by combo, by [`ComboEngine::set_grabbed`], or on [`ComboEngine::focus_lost`]), every
//!   key the Host holds down gets a key-up. A key-up is only ever sent for a key the Host was told is down,
//!   so the later physical release of those keys sends nothing, and key-repeat presses of a key still held
//!   are swallowed until it is physically released (they would press it on the Host again).
//!
//! Key-repeat must reach [`ComboEngine::key`] as more presses with no release between them, as Windows,
//! macOS and Wayland deliver it (on macOS the platform layer turns modifier flagsChanged events into presses
//! and releases). On X11 the platform layer must turn on detectable auto-repeat: X11's
//! default release+press pairs would look like fresh presses and run a held combo key's action again.
//!
//! The engine is pure logic: no platform code, no clock, no I/O.

use std::collections::BTreeSet;

use crate::action::Action;
use crate::bindings::Bindings;
use crate::keys::{Key, KeyEvent, Modifier};

/// What the caller must do for an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Send this key event to the Host.
    Host(KeyEvent),
    /// Run this local action. [`Action::SendCtrlAltDel`] never appears here: the engine sends its keys
    /// as [`Output::Host`] events itself. [`Action::ToggleGrab`] appears after the engine has already
    /// switched its own grab state; the caller grabs or releases the platform keyboard to match
    /// [`ComboEngine::is_grabbed`].
    Action(Action),
}

/// The key combo engine. One per stream window.
#[derive(Debug, Clone)]
pub struct ComboEngine {
    bindings: Bindings,
    grabbed: bool,
    /// A Super key is Ctrl to the Host.
    super_sends_ctrl: bool,
    /// Keys physically down on the local keyboard.
    physical: BTreeSet<Key>,
    /// Keys the Host was told are down and not yet told are up, in press order: the key held here, and the key
    /// it is to the Host.
    host_down: Vec<(Key, Key)>,
    /// Keys whose press ran an action; their repeats and release are swallowed.
    combo_keys: BTreeSet<Key>,
    /// Keys still physically held whose key-up the Host already got (on a combo or when grab dropped);
    /// their key-repeat presses are swallowed until the physical release.
    swallowed: BTreeSet<Key>,
}

impl ComboEngine {
    /// A new engine with input grab off.
    pub fn new(bindings: Bindings) -> Self {
        Self {
            bindings,
            grabbed: false,
            super_sends_ctrl: false,
            physical: BTreeSet::new(),
            host_down: Vec::new(),
            combo_keys: BTreeSet::new(),
            swallowed: BTreeSet::new(),
        }
    }

    pub fn bindings(&self) -> &Bindings {
        &self.bindings
    }

    pub fn is_grabbed(&self) -> bool {
        self.grabbed
    }

    /// Whether a Super key is Ctrl to the Host. A key held now stays what it was until its release.
    pub fn set_super_sends_ctrl(&mut self, on: bool) {
        self.super_sends_ctrl = on;
    }

    /// The key that `key` is to the Host.
    pub fn sent_as(&self, key: Key) -> Key {
        match key {
            Key::LeftSuper if self.super_sends_ctrl => Key::LeftCtrl,
            Key::RightSuper if self.super_sends_ctrl => Key::RightCtrl,
            other => other,
        }
    }

    /// Keys the Host currently holds down (as far as lumen has told it).
    pub fn host_keys_down(&self) -> impl Iterator<Item = Key> + '_ {
        self.host_down.iter().map(|&(_, sent)| sent)
    }

    /// Feed one local key event (key-repeat presses included).
    pub fn key(&mut self, event: KeyEvent) -> Vec<Output> {
        let key = event.key;
        if !event.pressed {
            self.physical.remove(&key);
            self.combo_keys.remove(&key);
            self.swallowed.remove(&key);
            let Some(i) = self.host_down.iter().position(|&(k, _)| k == key) else {
                return Vec::new();
            };
            let (_, sent) = self.host_down.remove(i);
            return if self.host_down.iter().any(|&(_, s)| s == sent) {
                // Another key held here is the same one to the Host.
                Vec::new()
            } else {
                vec![Output::Host(KeyEvent::up(sent))]
            };
        }

        let repeat = !self.physical.insert(key);
        if self.combo_keys.contains(&key) || (repeat && self.swallowed.contains(&key)) {
            return Vec::new();
        }
        if !repeat
            && key.modifier().is_none()
            && self.prefix_held()
            && let Some(action) = self.bindings.action_for(key)
        {
            self.combo_keys.insert(key);
            let mut out = self.release_host_keys();
            out.extend(self.run_action(action));
            return out;
        }
        // A key held since before the setting changed stays what it was.
        let held = self.host_down.iter().find(|(k, _)| *k == key);
        let sent = held.map_or_else(|| self.sent_as(key), |&(_, sent)| sent);
        if !self.grabbed && sent.modifier() == Some(Modifier::Super) {
            return Vec::new();
        }
        if held.is_none() {
            let down_already = self.host_down.iter().any(|&(_, s)| s == sent);
            self.host_down.push((key, sent));
            if down_already {
                return Vec::new();
            }
        }
        vec![Output::Host(KeyEvent::down(sent))]
    }

    /// Run an action (from a key combo, a gesture or a menu).
    pub fn run_action(&mut self, action: Action) -> Vec<Output> {
        match action {
            Action::ToggleGrab => {
                let mut out = self.set_grabbed(!self.grabbed);
                out.push(Output::Action(Action::ToggleGrab));
                out
            }
            Action::SendCtrlAltDel => {
                self.send_chord(&[Key::LeftCtrl, Key::LeftAlt, Key::Delete])
            }
            other => vec![Output::Action(other)],
        }
    }

    /// Press `keys` on the Host in order and release them in reverse, after a key-up for every key it still
    /// holds down.
    pub fn send_chord(&mut self, keys: &[Key]) -> Vec<Output> {
        let mut out = self.release_host_keys();
        out.extend(keys.iter().map(|&k| Output::Host(KeyEvent::down(k))));
        out.extend(keys.iter().rev().map(|&k| Output::Host(KeyEvent::up(k))));
        out
    }

    /// `key` went down where the prefix and `key` send `chord` ([`send_chord`](Self::send_chord)). None when the
    /// prefix is not held, when an action is bound to `key`, or for a key-repeat: feed the press to
    /// [`key`](Self::key) then. Its release always goes there, and never reaches the Host.
    pub fn key_for_chord(&mut self, key: Key, chord: &[Key]) -> Option<Vec<Output>> {
        if self.physical.contains(&key)
            || !self.prefix_held()
            || self.bindings.action_for(key).is_some()
        {
            return None;
        }
        self.physical.insert(key);
        self.combo_keys.insert(key);
        Some(self.send_chord(chord))
    }

    /// Turn input grab on or off (fullscreen-only grab, a menu entry). Turning it off sends a key-up for
    /// every key the Host holds down.
    pub fn set_grabbed(&mut self, grabbed: bool) -> Vec<Output> {
        if self.grabbed == grabbed {
            return Vec::new();
        }
        self.grabbed = grabbed;
        if grabbed {
            Vec::new()
        } else {
            self.release_host_keys()
        }
    }

    /// The stream window lost keyboard focus: the Host gets a key-up for every key it holds down, and the
    /// engine forgets what was physically held (those releases go to another window). The grab state is
    /// left alone; call [`set_grabbed`](Self::set_grabbed) if the platform dropped the grab too.
    pub fn focus_lost(&mut self) -> Vec<Output> {
        self.physical.clear();
        self.combo_keys.clear();
        self.swallowed.clear();
        self.release_host_keys()
    }

    /// A key-up for every key the Host holds down, last pressed first. Keys still physically held stay
    /// released on the Host: their key-repeat presses are swallowed until they are physically released.
    pub fn release_host_keys(&mut self) -> Vec<Output> {
        let released = std::mem::take(&mut self.host_down);
        let mut ups: Vec<Output> = Vec::new();
        for (k, sent) in released.into_iter().rev() {
            if self.physical.contains(&k) {
                self.swallowed.insert(k);
            }
            let up = Output::Host(KeyEvent::up(sent));
            if !ups.contains(&up) {
                ups.push(up);
            }
        }
        ups
    }

    /// Every prefix modifier is held, and no modifier outside the prefix.
    fn prefix_held(&self) -> bool {
        let held: BTreeSet<Modifier> = self.physical.iter().filter_map(|k| k.modifier()).collect();
        &held == self.bindings.prefix()
    }
}
