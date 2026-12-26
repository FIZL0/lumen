//! The phone Stream screen's soft keyboard, between the platform and [`MobileKeys`].
//!
//! * Showing and hiding it: `Window::set_ime_allowed` on Android (winit shows the GameActivity's soft
//!   input), and on iOS the Swift host's hidden text field ([`crate::soft_keyboard::set_visible`]), as
//!   winit's own iOS IME is a no-op for lumen's view.
//! * What is typed: on iOS the Swift host queues it in [`crate::soft_keyboard`]. On Android winit 0.30 hands
//!   no `Ime` events over (it logs the GameActivity's text event as unknown), so the shell reads the
//!   activity's text state itself ([`take_typed`]) and sets it back to [`EDITOR_PLACEHOLDER`] once nothing is
//!   being composed; a shorter text there is the keyboard's delete key, which sends no key event.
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
    /// The platform said its soft keyboard is up since the toolbar last showed or hid it.
    platform_shown: bool,
    /// The platform, not the toolbar, hid the soft keyboard last: when it brings it back, the toolbar follows.
    platform_hid: bool,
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

    /// Whether typed text is for the Host now. On iOS a hardware keyboard's comes with the soft keyboard hidden
    /// too; elsewhere text then is a leftover of the soft keyboard's.
    pub fn takes_text(&self) -> bool {
        cfg!(target_os = "ios") || self.keys.soft_keyboard_shown()
    }

    /// Text the soft keyboard typed, or its delete key.
    pub fn typed(&mut self, typed: SoftKey, kb: &mut HostKeyboard) -> Vec<InputPacket> {
        match typed {
            SoftKey::Text(t) => self.keys.commit_text(&t, kb),
            SoftKey::Backspace => self.keys.key(Key::Backspace, kb),
            // The shell's own key handling has it (`LumenApp::soft_key_typed`).
            SoftKey::Key { .. } => Vec::new(),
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

    /// A tap on the toolbar's keyboard button: shows or hides the soft keyboard (returns the new state). The
    /// platform's reports start over, so a late hide of the keyboard before does not hide the new one.
    pub fn toggle(&mut self) -> bool {
        self.platform_shown = false;
        self.platform_hid = false;
        self.keys.toggle_soft_keyboard()
    }

    /// What the platform says of its soft keyboard (Android's IME insets, iOS's keyboard notifications). When
    /// it hid a keyboard it had shown (Android's back key, iOS's swipe down or hide key) while the toolbar
    /// thinks it is shown: the toolbar goes to hidden and drops its latches. When it then shows it again by itself
    /// (iOS says hidden and shown when the phone turns), so does the toolbar. Returns true when it did (redraw).
    /// A hide before the platform ever said shown is the keyboard not up yet, and changes nothing.
    pub fn platform_visibility(&mut self, shown: bool) -> bool {
        if shown {
            self.platform_shown = true;
            if std::mem::take(&mut self.platform_hid) {
                self.keys.set_soft_keyboard(true);
                return true;
            }
            return false;
        }
        if !std::mem::take(&mut self.platform_shown) || !self.keys.soft_keyboard_shown() {
            return false;
        }
        self.keys.set_soft_keyboard(false);
        self.platform_hid = true;
        self.focus_lost();
        true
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

/// What the platform said of its soft keyboard since the last call, oldest first (true: shown), for
/// [`SoftKeys::platform_visibility`]. Android: whether GameActivity sees the IME in the window insets now (the
/// back key hides it without any event winit hands over). iOS: the Swift host's keyboard notifications.
pub fn take_platform_visibility(event_loop: &ActiveEventLoop) -> Vec<bool> {
    #[allow(unused_mut)]
    let mut seen = crate::soft_keyboard::drain_visibility();
    #[cfg(target_os = "android")]
    seen.extend(android_ime_visible().or_else(super::game_activity::keyboard_visible));
    let _ = event_loop;
    seen
}

/// Passes the soft keyboard's height on to [`crate::soft_keyboard::report_height`]. Android: the IME's window
/// insets, which jump to where the keyboard goes when its slide begins, so the slide is Android's own for an app
/// without an insets animation (200 ms). iOS's Swift host reports by itself.
pub fn follow_height(window: &Window) {
    #[cfg(target_os = "android")]
    if let Some(px) = super::game_activity::keyboard_height() {
        use crate::soft_keyboard::{Curve, height, report_height};
        let points = (f64::from(px.max(0)) / window.scale_factor()) as f32;
        let curve = if points > height(std::time::Instant::now()).0 {
            Curve::ANDROID_SHOW
        } else {
            Curve::ANDROID_HIDE
        };
        report_height(points, std::time::Duration::from_millis(200), curve);
    }
    #[cfg(not(target_os = "android"))]
    let _ = window;
}

/// Whether the window's insets hold the IME now (`WindowInsets.isVisible(Type.ime())`, Android 11 and up), over
/// JNI through the activity android-activity records in ndk-context. None when it cannot be told (Android 10,
/// no window yet). Not GameActivity's own `GameActivity_isSoftwareKeyboardVisible`: it takes the native
/// GameActivity struct, which android-activity does not hand out (its `activity_as_ptr` is the Java object,
/// and passing that crashed the app at start).
#[cfg(target_os = "android")]
fn android_ime_visible() -> Option<bool> {
    use jni::JavaVM;
    use jni::objects::{JObject, JValue};
    let context = ndk_context::android_context();
    // SAFETY: android-activity sets ndk-context's VM and activity pointers before `android_main` runs and keeps
    // them valid for the process.
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { JObject::from_raw(context.context().cast()) };
    let result = (|| -> jni::errors::Result<Option<bool>> {
        let window = env
            .call_method(&activity, "getWindow", "()Landroid/view/Window;", &[])?
            .l()?;
        if window.is_null() {
            return Ok(None);
        }
        let decor = env
            .call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?
            .l()?;
        let insets = env
            .call_method(
                &decor,
                "getRootWindowInsets",
                "()Landroid/view/WindowInsets;",
                &[],
            )?
            .l()?;
        if insets.is_null() {
            return Ok(None);
        }
        let ime = env
            .call_static_method("android/view/WindowInsets$Type", "ime", "()I", &[])?
            .i()?;
        let shown = env
            .call_method(&insets, "isVisible", "(I)Z", &[JValue::Int(ime)])?
            .z()?;
        Ok(Some(shown))
    })();
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    // `activity` is a global reference android-activity owns; a `JObject` going out of scope leaves it be.
    result.ok().flatten()
}

/// The text lumen keeps in Android's editor (the GameActivity's text state), with the cursor at its end. With
/// an empty editor a keyboard's delete key changes nothing and sends no key event, so it would be lost; with
/// this text before the cursor each delete shortens it, and [`text_state_keys`] turns that into Backspace.
/// Spaces, so no keyboard finds a word in it to suggest for or compose again.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const EDITOR_PLACEHOLDER: &str = "        ";

/// What the soft keyboard did to the editor, which held [`EDITOR_PLACEHOLDER`] before: one Backspace per
/// character it deleted, then the text it typed. The part both texts share at the start and at the end was
/// left alone; what the placeholder has beyond it was deleted and what `text` has beyond it was typed.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn text_state_keys(text: &str) -> Vec<SoftKey> {
    let was: Vec<char> = EDITOR_PLACEHOLDER.chars().collect();
    let now: Vec<char> = text.chars().collect();
    let start = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
    let end = was[start..]
        .iter()
        .rev()
        .zip(now[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let deleted = was.len() - start - end;
    let mut keys = vec![SoftKey::Backspace; deleted];
    let typed: String = now[start..now.len() - end].iter().collect();
    if !typed.is_empty() {
        keys.push(SoftKey::Text(typed));
    }
    keys
}

/// What to take from the editor now: None while it holds the placeholder alone, or while the keyboard is still
/// composing (a word with suggestions, CJK input: taken once it is committed), and the editor is left as it is.
/// Else its keys ([`text_state_keys`]), and the editor goes back to the placeholder.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn editor_keys(text: &str, composing: bool) -> Option<Vec<SoftKey>> {
    if composing || text == EDITOR_PLACEHOLDER {
        return None;
    }
    Some(text_state_keys(text))
}

/// Everything typed on the soft keyboard since the last call, oldest first.
pub fn take_typed(event_loop: &ActiveEventLoop) -> Vec<SoftKey> {
    let mut typed = Vec::new();
    // Not before GameActivity has made its editor: reading it earlier crashes the app at launch.
    #[cfg(target_os = "android")]
    if super::game_activity::text_input_ready() {
        use winit::platform::android::ActiveEventLoopExtAndroid;
        use winit::platform::android::activity::input::{TextInputState, TextSpan};
        let app = event_loop.android_app();
        let state = app.text_input_state();
        // While no keyboard is up this runs every loop too, so the placeholder is in place before one shows.
        if let Some(keys) = editor_keys(&state.text, state.compose_region.is_some()) {
            let end = EDITOR_PLACEHOLDER.chars().count();
            app.set_text_input_state(TextInputState {
                text: EDITOR_PLACEHOLDER.to_owned(),
                selection: TextSpan { start: end, end },
                compose_region: None,
            });
            typed.extend(keys);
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
    fn a_platform_hide_resets_the_toolbar_and_its_latches() {
        let mut sk = SoftKeys::default();
        let mut kb = HostKeyboard::default();
        // The toolbar shows the keyboard; the platform still says hidden until it is up: no reset.
        assert!(sk.toggle());
        assert!(!sk.platform_visibility(false));
        assert!(sk.keys.soft_keyboard_shown());
        assert!(!sk.platform_visibility(true));
        sk.keys.press(ExtraKey::Ctrl, &mut kb);
        // The person hides it with Android's back key or iOS's swipe down.
        assert!(sk.platform_visibility(false));
        assert!(!sk.keys.soft_keyboard_shown());
        assert!(!sk.keys.has_latched());
        // So the next tap on the toolbar shows it again rather than doing nothing.
        assert!(sk.toggle());
        assert!(!sk.platform_visibility(false));
        assert!(sk.keys.soft_keyboard_shown());
    }

    #[test]
    fn hiding_from_the_toolbar_ignores_the_platforms_late_hide() {
        let mut sk = SoftKeys::default();
        sk.toggle();
        sk.platform_visibility(true);
        // Hidden from the toolbar, then shown again before the platform said it hid.
        assert!(!sk.toggle());
        assert!(sk.toggle());
        // The late hide of the first keyboard must not hide the new one.
        assert!(!sk.platform_visibility(false));
        assert!(sk.keys.soft_keyboard_shown());
        sk.platform_visibility(true);
        assert!(sk.platform_visibility(false));
        assert!(!sk.keys.soft_keyboard_shown());
    }

    #[test]
    fn a_keyboard_that_comes_back_by_itself_has_its_toolbar_again() {
        let mut sk = SoftKeys::default();
        sk.toggle();
        sk.platform_visibility(true);
        // iOS says hidden, then shown, when the phone turns with the keyboard up.
        assert!(sk.platform_visibility(false));
        assert!(sk.platform_visibility(true), "redraw");
        assert!(sk.keys.soft_keyboard_shown());
        // And it can be hidden again, by the system and from the toolbar.
        assert!(sk.platform_visibility(false));
        sk.platform_visibility(true);
        assert!(!sk.toggle());
        // Android still says shown while a keyboard hidden from the toolbar slides away.
        assert!(!sk.platform_visibility(true));
        assert!(!sk.keys.soft_keyboard_shown());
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

    /// The editor's text after the keyboard did something: the placeholder with `deleted` characters taken
    /// off its end and `typed` added.
    fn edited(deleted: usize, typed: &str) -> String {
        let kept = EDITOR_PLACEHOLDER.len() - deleted;
        format!("{}{typed}", &EDITOR_PLACEHOLDER[..kept])
    }

    #[test]
    fn the_editor_text_state_turns_into_typed_text_and_deletes() {
        // Nothing changed.
        assert_eq!(text_state_keys(EDITOR_PLACEHOLDER), []);
        // Typed text, ASCII and not.
        assert_eq!(
            text_state_keys(&edited(0, "10.0.2.2")),
            [SoftKey::Text("10.0.2.2".into())]
        );
        assert_eq!(
            text_state_keys(&edited(0, "é")),
            [SoftKey::Text("é".into())]
        );
        // One delete, and several before the shell looked.
        assert_eq!(text_state_keys(&edited(1, "")), [SoftKey::Backspace]);
        assert_eq!(text_state_keys(&edited(3, "")), vec![SoftKey::Backspace; 3]);
        // Every placeholder character deleted (a word delete over the spaces).
        assert_eq!(
            text_state_keys(""),
            vec![SoftKey::Backspace; EDITOR_PLACEHOLDER.len()]
        );
        // A delete then a letter (or a keyboard replacing the last character): Backspace first, then the text.
        assert_eq!(
            text_state_keys(&edited(1, "x")),
            [SoftKey::Backspace, SoftKey::Text("x".into())]
        );
        // Typed in the middle, after the keyboard moved the cursor: only the new text, no deletes.
        let middle = format!("{}x{}", &EDITOR_PLACEHOLDER[..3], &EDITOR_PLACEHOLDER[3..]);
        assert_eq!(text_state_keys(&middle), [SoftKey::Text("x".into())]);
    }

    #[test]
    fn composing_text_becomes_one_commit_once_composed() {
        // The placeholder alone: nothing to take, nothing to set back.
        assert_eq!(editor_keys(EDITOR_PLACEHOLDER, false), None);
        // While the keyboard composes a word (and deletes in it), the editor is left alone.
        assert_eq!(editor_keys(&edited(0, "hel"), true), None);
        assert_eq!(editor_keys(&edited(0, "he"), true), None);
        // Committed: the whole word as one text.
        assert_eq!(
            editor_keys(&edited(0, "hello"), false),
            Some(vec![SoftKey::Text("hello".into())])
        );
        // A delete with no composition is taken at once.
        assert_eq!(
            editor_keys(&edited(1, ""), false),
            Some(vec![SoftKey::Backspace])
        );
        // A word composed and then deleted again before it was committed leaves the placeholder: nothing.
        assert_eq!(editor_keys(&edited(0, ""), false), None);
    }

    #[test]
    fn typed_text_and_backspace_go_through_the_latches() {
        let mut sk = SoftKeys::default();
        let mut kb = HostKeyboard::default();
        assert_eq!(
            sk.typed(SoftKey::Text("é".into()), &mut kb),
            lumen_proto::input::text_packets("é")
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
