//! The bridge between a phone's soft keyboard and the shell.
//!
//! The platform side (on iOS the Swift host's hidden text field, see `ios/Sources/KeyboardBridge.swift`)
//! pushes what the person types with [`push`]; the shell takes it with [`drain`] and turns it into key or
//! text packets for the Host. The shell asks the platform to show or hide the keyboard with
//! [`set_visible`], which calls the hook the platform registered with [`set_visibility_hook`].
//!
//! On iOS a hardware keyboard's keys come through the same text field, so it must have the focus for the whole
//! Stream, also with the soft keyboard hidden: [`want_hardware_keys`] tells the platform when. Keys that are no
//! text (Tab, the arrows, Ctrl+C) go past the field: it asks [`hardware_key`] about each key first.
//!
//! The platform also says how high its keyboard is and how it slides there ([`report_height`]: iOS's
//! `keyboardWillChangeFrame`, Android's IME window insets), so the Keyboard toolbar can sit on its top edge
//! and move with it ([`height`]).
//!
//! On iOS the C functions `lumen_soft_key_text`, `lumen_soft_key_backspace`,
//! `lumen_soft_keyboard_height`, `lumen_set_soft_keyboard_hook`, `lumen_set_hardware_keys_hook`,
//! `lumen_hardware_key`, `lumen_takes_command` and `lumen_hardware_keys_lost` (declared in `ios/Sources/lumen.h`) wrap these.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use winit::keyboard::KeyCode;

use crate::hardware_keys::{self, KeyChange};

/// One thing typed on the soft keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoftKey {
    /// Committed text: one or more characters. The return key arrives as `"\n"`.
    Text(String),
    /// The delete key (delete backwards).
    Backspace,
    /// A hardware keyboard's key that is no text, pressed or released ([`hardware_key`]).
    Key { code: KeyCode, pressed: bool },
}

/// The platform's show/hide function: called with true to show the keyboard, false to hide it.
pub type VisibilityHook = extern "C" fn(bool);

static QUEUE: Mutex<VecDeque<SoftKey>> = Mutex::new(VecDeque::new());
static HOOK: Mutex<Option<VisibilityHook>> = Mutex::new(None);
static HARDWARE_KEYS: Mutex<HardwareKeys> = Mutex::new(HardwareKeys {
    hook: None,
    wanted: false,
    held: hardware_keys::HardwareKeys::NONE,
});
static VISIBILITY: Mutex<Vec<bool>> = Mutex::new(Vec::new());
#[allow(clippy::type_complexity)]
static WAKER: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);
static HEIGHT: Mutex<HeightSlide> = Mutex::new(HeightSlide::HIDDEN);

/// The platform's function for [`want_hardware_keys`], what it was last told, and the keys held since.
struct HardwareKeys {
    hook: Option<VisibilityHook>,
    wanted: bool,
    held: hardware_keys::HardwareKeys,
}

/// How a slide of the soft keyboard speeds up and slows down: the two control points of a cubic Bezier from
/// (0, 0) to (1, 1), as CSS writes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Curve(pub f32, pub f32, pub f32, pub f32);

impl Curve {
    pub const LINEAR: Self = Self(0.0, 0.0, 1.0, 1.0);
    /// Android's keyboard coming up (its linear-out-slow-in) and going away (fast-out-linear-in).
    pub const ANDROID_SHOW: Self = Self(0.0, 0.0, 0.2, 1.0);
    pub const ANDROID_HIDE: Self = Self(0.4, 0.0, 1.0, 1.0);

    /// `UIView.AnimationCurve`'s raw value from the keyboard notification. The keyboard's own curve is a
    /// private one (7) with no published shape; a steep ease-out stands in for it.
    pub fn from_ios(raw: i32) -> Self {
        match raw {
            0 => Self(0.42, 0.0, 0.58, 1.0),
            1 => Self(0.42, 0.0, 1.0, 1.0),
            2 => Self(0.0, 0.0, 0.58, 1.0),
            3 => Self::LINEAR,
            _ => Self(0.23, 1.0, 0.32, 1.0),
        }
    }

    /// How far the slide is (0 to 1) once this share (0 to 1) of its time is over.
    pub fn at(self, share: f32) -> f32 {
        let Self(x1, y1, x2, y2) = self;
        let bezier = |a: f32, b: f32, t: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        if share <= 0.0 {
            return 0.0;
        }
        if share >= 1.0 {
            return 1.0;
        }
        // x only grows with t, so halving finds the t of this share.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..20 {
            let mid = (low + high) / 2.0;
            if bezier(x1, x2, mid) < share {
                low = mid;
            } else {
                high = mid;
            }
        }
        bezier(y1, y2, (low + high) / 2.0)
    }
}

/// The soft keyboard's height, in points from the bottom of the window, sliding to where the platform said.
#[derive(Debug, Clone, Copy)]
pub struct HeightSlide {
    from: f32,
    to: f32,
    /// When the slide began, how long it takes and its curve; None when it is where it goes.
    slide: Option<(Instant, Duration, Curve)>,
    /// A new height came since [`take_height_changed`] last looked.
    changed: bool,
}

impl HeightSlide {
    /// No keyboard on the screen.
    pub const HIDDEN: Self = Self {
        from: 0.0,
        to: 0.0,
        slide: None,
        changed: false,
    };

    /// The keyboard goes to `height` (0: hidden, floating, or a hardware keyboard) from where it is now. False
    /// when it is on its way there already, which leaves that slide be.
    pub fn go(&mut self, height: f32, takes: Duration, curve: Curve, now: Instant) -> bool {
        let height = if height.is_finite() {
            height.max(0.0)
        } else {
            0.0
        };
        if height == self.to {
            return false;
        }
        self.from = self.at(now).0;
        self.to = height;
        self.slide = (!takes.is_zero()).then_some((now, takes, curve));
        self.changed = true;
        true
    }

    /// The height now, and whether it is still moving.
    pub fn at(&self, now: Instant) -> (f32, bool) {
        match self.slide {
            Some((start, takes, curve)) if now < start + takes => {
                let share =
                    now.saturating_duration_since(start).as_secs_f32() / takes.as_secs_f32();
                (self.from + (self.to - self.from) * curve.at(share), true)
            }
            _ => (self.to, false),
        }
    }
}

/// Where the Keyboard toolbar's bottom edge goes on a screen that ends at `screen_bottom` and whose safe area
/// ends at `safe_bottom`: the top of a soft keyboard `height` high, or the bottom of the safe area when that is
/// higher up (no keyboard, or one that has only begun to slide in).
pub fn toolbar_bottom(screen_bottom: f32, safe_bottom: f32, height: f32) -> f32 {
    (screen_bottom - height).min(safe_bottom)
}

/// The room at the bottom of the window that the Keyboard toolbar needs, in points: its row, the More keys row
/// above it, and the home indicator.
const TOOLBAR_ROOM: f32 = 44.0 + 44.0 + 25.0;

/// The height that keeps the Keyboard toolbar clear of a soft keyboard whose top is `height` points above the
/// bottom of the window and whose bottom is `gap` above it. Docked (no gap) or undocked or split close to the
/// bottom, the toolbar goes on top of it; with room for the toolbar under it, the toolbar stays at the bottom (0).
pub fn clear_height(height: f32, gap: f32) -> f32 {
    if gap < TOOLBAR_ROOM { height } else { 0.0 }
}

/// The platform says its soft keyboard goes to `height` points above the bottom of the window, over `takes`
/// with `curve`; wakes the shell when that is news.
pub fn report_height(height: f32, takes: Duration, curve: Curve) {
    let news =
        HEIGHT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .go(height, takes, curve, Instant::now());
    if news && let Some(wake) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        wake();
    }
}

/// The soft keyboard's height at `now`, in points, and whether it is still moving (draw the next frame too).
pub fn height(now: Instant) -> (f32, bool) {
    HEIGHT.lock().unwrap_or_else(|e| e.into_inner()).at(now)
}

/// The height the soft keyboard is sliding to, or where it is when it stands still, in points.
pub fn going_to() -> f32 {
    HEIGHT.lock().unwrap_or_else(|e| e.into_inner()).to
}

/// Whether a new height was reported since the last call.
pub fn take_height_changed() -> bool {
    std::mem::take(&mut HEIGHT.lock().unwrap_or_else(|e| e.into_inner()).changed)
}

/// Queue a key from the platform and wake the shell, if it registered a waker.
pub fn push(key: SoftKey) {
    if let SoftKey::Text(t) = &key
        && t.is_empty()
    {
        return;
    }
    QUEUE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push_back(key);
    if let Some(wake) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        wake();
    }
}

/// Everything typed since the last call, oldest first.
pub fn drain() -> Vec<SoftKey> {
    QUEUE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .drain(..)
        .collect()
}

/// The platform reports its soft keyboard shown (true) or hidden (false), whoever asked for it (the person
/// hid it with the system's own gesture too), and wakes the shell.
pub fn report_visible(shown: bool) {
    VISIBILITY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(shown);
    if let Some(wake) = WAKER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        wake();
    }
}

/// The platform's reports since the last call, oldest first.
pub fn drain_visibility() -> Vec<bool> {
    std::mem::take(&mut *VISIBILITY.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The shell's wake-up call for [`push`] (for example an event-loop proxy send), so typed keys are handled
/// without waiting for the next frame.
pub fn set_waker(wake: impl Fn() + Send + 'static) {
    *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(wake));
}

/// Register (or with `None` remove) the platform's show/hide function.
pub fn set_visibility_hook(hook: Option<VisibilityHook>) {
    *HOOK.lock().unwrap_or_else(|e| e.into_inner()) = hook;
}

/// Ask the platform to show or hide the soft keyboard. False when no platform hook is registered (desktop,
/// or a phone host that has none yet).
pub fn set_visible(show: bool) -> bool {
    let hook = *HOOK.lock().unwrap_or_else(|e| e.into_inner());
    match hook {
        Some(hook) => {
            hook(show);
            true
        }
        None => false,
    }
}

/// Register (or with `None` remove) the platform's function for [`want_hardware_keys`].
pub fn set_hardware_keys_hook(hook: Option<VisibilityHook>) {
    HARDWARE_KEYS.lock().unwrap_or_else(|e| e.into_inner()).hook = hook;
}

/// Whether the hardware keyboard's Command key is Ctrl to the Host (the Command key sends setting). A change lets
/// go of every key held.
pub fn set_command_sends_ctrl(on: bool) {
    let mut changes = Vec::new();
    HARDWARE_KEYS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .held
        .set_command_sends_ctrl(on, &mut changes);
    push_changes(changes);
}

/// Whether Command and the keys pressed with it are the Host's now: a Stream is up and Command is Ctrl to it. The
/// platform must then keep its own Command shortcuts (Paste) off the text field.
pub fn takes_command() -> bool {
    let keys = HARDWARE_KEYS.lock().unwrap_or_else(|e| e.into_inner());
    keys.wanted && keys.held.command_sends_ctrl()
}

/// Whether what a hardware keyboard types is wanted now (a Stream is up), also with the soft keyboard hidden.
/// Tells the platform when that changed, so it can be called every turn of the event loop.
pub fn want_hardware_keys(wanted: bool) {
    let mut changes = Vec::new();
    let hook = {
        let mut keys = HARDWARE_KEYS.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::replace(&mut keys.wanted, wanted) == wanted {
            return;
        }
        keys.held.release_all(&mut changes);
        keys.hook
    };
    push_changes(changes);
    if let Some(hook) = hook {
        hook(wanted);
    }
}

/// A hardware keyboard's key went down or up (`usage`: its number on the USB HID keyboard page). True when it
/// goes to the Host as a key press: the platform must not turn it into text as well. Always false with no Stream.
pub fn hardware_key(usage: u16, pressed: bool) -> bool {
    let Some(code) = hardware_keys::from_hid(usage) else {
        return false;
    };
    let mut changes = Vec::new();
    let taken = {
        let mut keys = HARDWARE_KEYS.lock().unwrap_or_else(|e| e.into_inner());
        if !keys.wanted {
            return false;
        }
        if pressed {
            keys.held.press(code, &mut changes)
        } else {
            keys.held.release(code, &mut changes)
        }
    };
    push_changes(changes);
    taken
}

/// The platform may not hear of the hardware keyboard's releases any more (the focus went, or another app is in
/// front): lets go of every key held.
pub fn hardware_keys_lost() {
    let mut changes = Vec::new();
    HARDWARE_KEYS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .held
        .release_all(&mut changes);
    push_changes(changes);
}

fn push_changes(changes: Vec<KeyChange>) {
    for (code, pressed) in changes {
        push(SoftKey::Key { code, pressed });
    }
}

/// Typed text from the Swift host: `len` bytes of UTF-8 at `text`. Invalid UTF-8 is replaced, not dropped.
///
/// # Safety
/// `text` must point to `len` readable bytes (or be null, which is ignored).
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lumen_soft_key_text(text: *const u8, len: usize) {
    if text.is_null() || len == 0 {
        return;
    }
    // SAFETY: the caller promises `len` readable bytes at `text`.
    let bytes = unsafe { std::slice::from_raw_parts(text, len) };
    push(SoftKey::Text(String::from_utf8_lossy(bytes).into_owned()));
}

/// The delete key from the Swift host.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_soft_key_backspace() {
    push(SoftKey::Backspace);
}

/// A hardware keyboard's key from the Swift host: [`hardware_key`] with `UIKey.keyCode`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_hardware_key(usage: u16, pressed: bool) -> bool {
    hardware_key(usage, pressed)
}

/// Whether the hidden field must leave Command shortcuts to the Host: [`takes_command`].
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_takes_command() -> bool {
    takes_command()
}

/// The Swift host's hidden field lost the focus, or lumen is no longer in front: [`hardware_keys_lost`].
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_hardware_keys_lost() {
    hardware_keys_lost();
}

/// The Swift host saw its keyboard shown (true) or hidden (false): `keyboardDidShow` / `keyboardDidHide`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_soft_keyboard_visible(shown: bool) {
    report_visible(shown);
}

/// The Swift host's keyboard goes to `height` points above the bottom of the window (0: hidden or floating),
/// its bottom `gap` points above it (0: docked), over `seconds`, with this `UIView.AnimationCurve`:
/// `keyboardWillChangeFrame`, and an iPad's undocked keyboard being dragged.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_soft_keyboard_height(height: f32, gap: f32, seconds: f32, curve: i32) {
    let takes = Duration::try_from_secs_f32(seconds).unwrap_or_default();
    report_height(clear_height(height, gap), takes, Curve::from_ios(curve));
}

/// The Swift host's show/hide function (null removes it).
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_set_soft_keyboard_hook(hook: Option<VisibilityHook>) {
    set_visibility_hook(hook);
}

/// The Swift host's function for a hardware keyboard's keys (null removes it).
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_set_hardware_keys_hook(hook: Option<VisibilityHook>) {
    set_hardware_keys_hook(hook);
}
