//! The phone Stream screen's soft keyboard, between the platform and [`MobileKeys`].
//!
//! * Showing and hiding it: `Window::set_ime_allowed` on Android (winit shows the GameActivity's soft
//!   input), and on iOS the Swift host's hidden text field ([`crate::soft_keyboard::set_visible`]), as
//!   winit's own iOS IME is a no-op for lumen's view.
//! * What is typed: on iOS the Swift host queues it in [`crate::soft_keyboard`]. On Android winit 0.30 hands
//!   no `Ime` events over (it logs the GameActivity's text event as unknown), so the shell reads the
//!   activity's text state itself ([`take_typed`]) and empties it again once nothing is being composed.
//!   `WindowEvent::Ime` commits, where a platform sends them, go through the same path.
//! * Keys the soft keyboard sends as key events (Backspace and Enter on most Android keyboards) arrive as
//!   `KeyboardInput`; with a modifier latched in the row, [`SoftKeys::latched_key`] sends them as one chord.

use lumen_input::Key;
use lumen_proto::input::InputPacket;
use winit::event::TouchPhase;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::KeyCode;
use winit::window::Window;

use crate::keymap::HostKeyboard;
use crate::mobile_keys::MobileKeys;
use crate::soft_keyboard::SoftKey;

/// Whether this build draws the keyboard toolbar (phones only; a computer has a keyboard).
pub const PHONE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// The Stream screen's soft keyboard state.
#[derive(Debug, Default)]
pub struct SoftKeys {
    pub keys: MobileKeys,
    /// Key presses already sent as a whole chord with a latched modifier, whose releases are dropped.
    swallowed: Vec<KeyCode>,
    /// Where the keyboard toolbar was last drawn, in points.
    pub toolbar: Option<egui::Rect>,
    /// Touches that began on the toolbar: all their events are the toolbar's, not the Host's.
    touches: Vec<u64>,
}

impl SoftKeys {
    /// Whether a touch event belongs to the toolbar: the touch began on it (`at` in points). egui alone
    /// cannot say for a touch's first event, as it judges by where the pointer was in the last frame.
    pub fn touch_on_toolbar(&mut self, id: u64, phase: TouchPhase, at: egui::Pos2) -> bool {
        let known = self.touches.iter().position(|&t| t == id);
        match phase {
            TouchPhase::Started => {
                let on = self.toolbar.is_some_and(|r| r.contains(at));
                if on && known.is_none() {
                    self.touches.push(id);
                }
                on
            }
            TouchPhase::Moved => known.is_some(),
            TouchPhase::Ended | TouchPhase::Cancelled => match known {
                Some(i) => {
                    self.touches.swap_remove(i);
                    true
                }
                None => false,
            },
        }
    }

    /// Text the soft keyboard typed, or its delete key.
    pub fn typed(&mut self, typed: SoftKey, kb: &mut HostKeyboard) -> Vec<InputPacket> {
        match typed {
            SoftKey::Text(t) => self.keys.commit_text(&t, kb),
            SoftKey::Backspace => self.keys.key(Key::Backspace, kb),
        }
    }

    /// A key event while a modifier in the row may be latched. Returns the packets to send when this key was
    /// taken here (a press with a latch is sent as a whole chord, and its release dropped), or None when the
    /// shell's own key handling should have it.
    pub fn latched_key(
        &mut self,
        code: KeyCode,
        key: Option<Key>,
        pressed: bool,
        kb: &mut HostKeyboard,
    ) -> Option<Vec<InputPacket>> {
        if !pressed {
            let i = self.swallowed.iter().position(|&c| c == code)?;
            self.swallowed.swap_remove(i);
            return Some(Vec::new());
        }
        let key = key?;
        if !self.keys.soft_keyboard_shown() || !self.keys.has_latched() {
            return None;
        }
        self.swallowed.push(code);
        Some(self.keys.key(key, kb))
    }

    /// The Stream screen lost focus: drop the latches and forget swallowed keys.
    pub fn focus_lost(&mut self) {
        self.keys.clear_latched();
        self.swallowed.clear();
        self.touches.clear();
    }
}

/// Asks the platform to show or hide the soft keyboard.
pub fn show(window: &Window, shown: bool) {
    if cfg!(target_os = "ios") {
        if !crate::soft_keyboard::set_visible(shown) {
            tracing::warn!("soft keyboard: the iOS host registered no show/hide hook");
        }
    } else if PHONE {
        window.set_ime_allowed(shown);
    }
}

/// Once a window is open: tell Android's keyboards what kind of text lumen takes (plain text, no
/// suggestions or full-screen editor, so text arrives as typed, not word by word where a keyboard allows).
pub fn setup(event_loop: &ActiveEventLoop) {
    #[cfg(target_os = "android")]
    {
        use winit::platform::android::ActiveEventLoopExtAndroid;
        use winit::platform::android::activity::input::{ImeOptions, InputType, TextInputAction};
        event_loop.android_app().set_ime_editor_info(
            InputType::TYPE_CLASS_TEXT | InputType::TYPE_TEXT_FLAG_NO_SUGGESTIONS,
            TextInputAction::None,
            // android-activity 0.6 spells it IMG_.
            ImeOptions::IMG_FLAG_NO_EXTRACT_UI | ImeOptions::IME_FLAG_NO_FULLSCREEN,
        );
    }
    #[cfg(not(target_os = "android"))]
    let _ = event_loop;
}

/// Everything typed on the soft keyboard since the last call, oldest first.
pub fn take_typed(event_loop: &ActiveEventLoop) -> Vec<SoftKey> {
    let mut typed = Vec::new();
    #[cfg(target_os = "android")]
    {
        use winit::platform::android::ActiveEventLoopExtAndroid;
        use winit::platform::android::activity::input::{TextInputState, TextSpan};
        let app = event_loop.android_app();
        let state = app.text_input_state();
        // Text still being composed (a word with suggestions, CJK input) is taken once it is committed.
        if !state.text.is_empty() && state.compose_region.is_none() {
            app.set_text_input_state(TextInputState {
                text: String::new(),
                selection: TextSpan { start: 0, end: 0 },
                compose_region: None,
            });
            typed.push(SoftKey::Text(state.text));
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = event_loop;
    typed.extend(crate::soft_keyboard::drain());
    typed
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_proto::input::{Key as HostKey, Modifiers, key_packet};

    use crate::mobile_keys::ExtraKey;

    #[test]
    fn a_latched_key_event_is_one_chord_and_its_release_is_dropped() {
        let mut sk = SoftKeys::default();
        let mut kb = HostKeyboard::default();
        // No soft keyboard, or nothing latched: the shell's own handling.
        assert!(
            sk.latched_key(KeyCode::Backspace, Some(Key::Backspace), true, &mut kb)
                .is_none()
        );
        sk.keys.toggle_soft_keyboard();
        assert!(
            sk.latched_key(KeyCode::Backspace, Some(Key::Backspace), true, &mut kb)
                .is_none()
        );
        sk.keys.press(ExtraKey::Ctrl, &mut kb);
        let got = sk.latched_key(KeyCode::Backspace, Some(Key::Backspace), true, &mut kb);
        assert_eq!(
            got.unwrap(),
            [
                key_packet(HostKey::LeftCtrl, true, Modifiers::CTRL),
                key_packet(HostKey::Backspace, true, Modifiers::CTRL),
                key_packet(HostKey::Backspace, false, Modifiers::CTRL),
                key_packet(HostKey::LeftCtrl, false, Modifiers::NONE),
            ]
        );
        assert_eq!(
            sk.latched_key(KeyCode::Backspace, Some(Key::Backspace), false, &mut kb),
            Some(Vec::new())
        );
        // The next release is the shell's again.
        assert!(
            sk.latched_key(KeyCode::Backspace, Some(Key::Backspace), false, &mut kb)
                .is_none()
        );
    }

    #[test]
    fn a_touch_that_begins_on_the_toolbar_stays_the_toolbars() {
        let mut sk = SoftKeys::default();
        let on = egui::pos2(350.0, 20.0);
        let off = egui::pos2(100.0, 400.0);
        // Not drawn yet: nothing is the toolbar's.
        assert!(!sk.touch_on_toolbar(1, TouchPhase::Started, on));
        sk.touch_on_toolbar(1, TouchPhase::Ended, on);
        sk.toolbar = Some(egui::Rect::from_min_max(
            egui::pos2(330.0, 8.0),
            egui::pos2(382.0, 52.0),
        ));
        assert!(sk.touch_on_toolbar(2, TouchPhase::Started, on));
        // A second finger elsewhere is the Host's, even while the first is down.
        assert!(!sk.touch_on_toolbar(3, TouchPhase::Started, off));
        assert!(sk.touch_on_toolbar(2, TouchPhase::Moved, off));
        assert!(!sk.touch_on_toolbar(3, TouchPhase::Moved, on));
        assert!(sk.touch_on_toolbar(2, TouchPhase::Ended, off));
        assert!(!sk.touch_on_toolbar(3, TouchPhase::Ended, on));
        // Done with: its id may come back for a touch elsewhere.
        assert!(!sk.touch_on_toolbar(2, TouchPhase::Started, off));
        assert!(!sk.touch_on_toolbar(2, TouchPhase::Cancelled, off));
    }

    #[test]
    fn typed_text_and_backspace_go_through_the_latches() {
        let mut sk = SoftKeys::default();
        let mut kb = HostKeyboard::default();
        assert_eq!(
            sk.typed(SoftKey::Text("hé".into()), &mut kb),
            lumen_proto::input::text_packets("hé")
        );
        sk.keys.press(ExtraKey::Alt, &mut kb);
        assert_eq!(
            sk.typed(SoftKey::Backspace, &mut kb),
            [
                key_packet(HostKey::LeftAlt, true, Modifiers::ALT),
                key_packet(HostKey::Backspace, true, Modifiers::ALT),
                key_packet(HostKey::Backspace, false, Modifiers::ALT),
                key_packet(HostKey::LeftAlt, false, Modifiers::NONE),
            ]
        );
    }
}
