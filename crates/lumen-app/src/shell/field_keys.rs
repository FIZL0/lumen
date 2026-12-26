//! The soft keyboard for lumen's own text fields on phones (the Hosts screen's Address field, settings).
//!
//! winit's iOS view cannot bring up the keyboard (`ios/Sources/KeyboardBridge.swift`), so egui asking for
//! text input does nothing there; on Android egui-winit's `set_ime_allowed` shows it, but winit 0.30 drops
//! what is typed (the GameActivity's text events). While an egui text field has focus outside a Stream,
//! this shows the Swift host's soft keyboard (iOS) and turns what the soft keyboard types (read by
//! `soft_keys::take_typed` on both) into egui events. During a Stream, the Keyboard toolbar owns the soft
//! keyboard instead (`soft_keys`).

use crate::soft_keyboard::SoftKey;

/// Whether this platform needs it: phones. Desktop keyboards reach egui through winit.
pub const NEEDED: bool = cfg!(any(target_os = "android", target_os = "ios"));

#[derive(Default)]
pub struct FieldKeyboard {
    shown: bool,
    pending: Vec<egui::Event>,
    focused: Option<egui::Id>,
    frame_wanted: bool,
}

impl FieldKeyboard {
    /// After each frame, with the widget that has egui focus now. When that changed, one more frame is
    /// wanted ([`Self::take_frame_wanted`]): egui moves focus at the end of the frame the tap lands in, so
    /// a text field only asks for text input (`PlatformOutput::ime`, which shows the soft keyboard here and
    /// through `set_ime_allowed` on Android) in the frame after, and with no mouse moving over a phone
    /// screen nothing else would draw that frame.
    pub fn note_focus(&mut self, now: Option<egui::Id>) {
        if std::mem::replace(&mut self.focused, now) != now {
            self.frame_wanted = true;
        }
    }

    /// Whether a frame is wanted since the last call. Asked outside the frame (winit on iOS drops a redraw
    /// asked for while it is drawing).
    pub fn take_frame_wanted(&mut self) -> bool {
        std::mem::take(&mut self.frame_wanted)
    }

    /// After each frame: `wants` is true while an egui text field has focus and no Stream is up. Shows or
    /// hides the soft keyboard when that changes; returns the new state when it did.
    pub fn update(&mut self, wants: bool) -> Option<bool> {
        if wants == self.shown {
            return None;
        }
        self.shown = wants;
        // Android's keyboard is shown by egui-winit (`set_ime_allowed`).
        if cfg!(target_os = "ios") && !crate::soft_keyboard::set_visible(wants) {
            tracing::warn!("soft keyboard: the iOS host registered no show/hide hook");
        }
        Some(wants)
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// What the soft keyboard typed, kept as egui events for the next frame.
    pub fn typed(&mut self, keys: impl IntoIterator<Item = SoftKey>) {
        for key in keys {
            self.pending.extend(egui_events(&key));
        }
    }

    /// The events for the next frame's input.
    pub fn take_events(&mut self) -> Vec<egui::Event> {
        std::mem::take(&mut self.pending)
    }
}

/// One soft keyboard key as egui events: text as `Text`, a line break as Enter, Backspace as Backspace.
pub fn egui_events(key: &SoftKey) -> Vec<egui::Event> {
    let press = |key| {
        [true, false].map(|pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        })
    };
    match key {
        SoftKey::Backspace => press(egui::Key::Backspace).to_vec(),
        // Only during a Stream.
        SoftKey::Key { .. } => Vec::new(),
        SoftKey::Text(text) => {
            let mut out = Vec::new();
            let mut run = String::new();
            for c in text.chars() {
                if c == '\n' || c == '\r' {
                    if !run.is_empty() {
                        out.push(egui::Event::Text(std::mem::take(&mut run)));
                    }
                    out.extend(press(egui::Key::Enter));
                } else if !c.is_control() {
                    run.push(c);
                }
            }
            if !run.is_empty() {
                out.push(egui::Event::Text(run));
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(k: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn text_becomes_a_text_event() {
        let ev = egui_events(&SoftKey::Text("100.64.0.1:47989".into()));
        assert_eq!(ev, vec![egui::Event::Text("100.64.0.1:47989".into())]);
    }

    #[test]
    fn backspace_is_pressed_and_released() {
        let ev = egui_events(&SoftKey::Backspace);
        assert_eq!(
            ev,
            vec![
                key(egui::Key::Backspace, true),
                key(egui::Key::Backspace, false)
            ]
        );
    }

    #[test]
    fn return_is_enter_and_control_characters_are_dropped() {
        let ev = egui_events(&SoftKey::Text("ab\t\ncd".into()));
        assert_eq!(
            ev,
            vec![
                egui::Event::Text("ab".into()),
                key(egui::Key::Enter, true),
                key(egui::Key::Enter, false),
                egui::Event::Text("cd".into()),
            ]
        );
    }

    #[test]
    fn update_reports_only_changes_and_events_are_taken_once() {
        let mut f = FieldKeyboard::default();
        assert_eq!(f.update(false), None);
        assert_eq!(f.update(true), Some(true));
        assert!(f.shown());
        assert_eq!(f.update(true), None);
        f.typed([SoftKey::Text("x".into())]);
        assert_eq!(f.take_events(), vec![egui::Event::Text("x".into())]);
        assert!(f.take_events().is_empty());
        assert_eq!(f.update(false), Some(false));
    }

    #[test]
    fn a_focus_change_wants_one_more_frame() {
        let mut f = FieldKeyboard::default();
        let field = egui::Id::unique("address");
        f.note_focus(None);
        assert!(!f.take_frame_wanted());
        f.note_focus(Some(field));
        assert!(f.take_frame_wanted());
        assert!(!f.take_frame_wanted());
        f.note_focus(Some(field));
        assert!(!f.take_frame_wanted());
        f.note_focus(Some(egui::Id::unique("other")));
        f.note_focus(None);
        assert!(f.take_frame_wanted());
        f.note_focus(None);
        assert!(!f.take_frame_wanted());
    }
}
