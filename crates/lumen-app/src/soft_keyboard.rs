//! The bridge between a phone's soft keyboard and the shell.
//!
//! The platform side (on iOS the Swift host's hidden text field, see `ios/Sources/KeyboardBridge.swift`)
//! pushes what the person types with [`push`]; the shell takes it with [`drain`] and turns it into key or
//! text packets for the Host. The shell asks the platform to show or hide the keyboard with
//! [`set_visible`], which calls the hook the platform registered with [`set_visibility_hook`].
//!
//! On iOS the C functions `lumen_soft_key_text`, `lumen_soft_key_backspace` and
//! `lumen_set_soft_keyboard_hook` (declared in `ios/Sources/lumen.h`) wrap these.

use std::collections::VecDeque;
use std::sync::Mutex;

/// One thing typed on the soft keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoftKey {
    /// Committed text: one or more characters. The return key arrives as `"\n"`.
    Text(String),
    /// The delete key (delete backwards).
    Backspace,
}

/// The platform's show/hide function: called with true to show the keyboard, false to hide it.
pub type VisibilityHook = extern "C" fn(bool);

static QUEUE: Mutex<VecDeque<SoftKey>> = Mutex::new(VecDeque::new());
static HOOK: Mutex<Option<VisibilityHook>> = Mutex::new(None);
static VISIBILITY: Mutex<Vec<bool>> = Mutex::new(Vec::new());
#[allow(clippy::type_complexity)]
static WAKER: Mutex<Option<Box<dyn Fn() + Send>>> = Mutex::new(None);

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

/// The Swift host saw its keyboard shown (true) or hidden (false): `keyboardDidShow` / `keyboardWillHide`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_soft_keyboard_visible(shown: bool) {
    report_visible(shown);
}

/// The Swift host's show/hide function (null removes it).
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
pub extern "C" fn lumen_set_soft_keyboard_hook(hook: Option<VisibilityHook>) {
    set_visibility_hook(hook);
}
