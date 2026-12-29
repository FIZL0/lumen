//! Android only: what GameActivity's C API knows and winit 0.30 does not hand over: whether the soft keyboard
//! is up, and the window insets (status bar, navigation bar, camera cutout). Also the window's keep-screen-on and
//! fullscreen (no status bar) flags.
//!
//! The C calls take GameActivity's native struct, which the Java activity keeps in its static `nativeHandle`.
//! `AndroidApp::activity_as_ptr` is the Java object (a JNI reference), not that struct: passing it in read a
//! field at a wild address and crashed the app on its first frame.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use jni::JavaVM;
use jni::objects::JObject;
use winit::platform::android::activity::AndroidApp;

/// GameActivity's `ARect`: edges in physical pixels; as insets, how far each side is covered.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
struct ARect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

// GameCommonInsetsType (GameActivity.h), a `uint8_t` enum.
const INSETS_DISPLAY_CUTOUT: u8 = 1;
const INSETS_IME: u8 = 2;
const INSETS_SYSTEM_BARS: u8 = 6;

// `WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON`.
const FLAG_KEEP_SCREEN_ON: u32 = 0x80;
// `WindowManager.LayoutParams.FLAG_FULLSCREEN`: no status bar; a swipe down from the top shows it for a moment.
const FLAG_FULLSCREEN: u32 = 0x400;

unsafe extern "C" {
    // GameActivity's C API, built into the app by android-activity (GameActivity.h). Both read state the
    // activity's UI thread keeps up to date from the window insets (which the back key's hide changes too).
    fn GameActivity_isSoftwareKeyboardVisible(activity: *mut c_void) -> bool;
    fn GameActivity_getWindowInsets(activity: *mut c_void, kind: u8, insets: *mut ARect);
    fn GameActivity_getUIMode(activity: *mut c_void) -> i32;
    fn GameActivity_getTextInput(activity: *const c_void) -> *mut c_void;
    // `Window.setFlags(values, mask)` on the activity's UI thread.
    fn GameActivity_setWindowFlags(activity: *mut c_void, values: u32, mask: u32);
}

static APP: OnceLock<AndroidApp> = OnceLock::new();

/// Keeps the app's handle for the calls below; `android_main` gives it once, before the event loop runs.
pub fn set_app(app: &AndroidApp) {
    let _ = APP.set(app.clone());
}

/// The running activity's native GameActivity struct, or None when there is none (between activities) or JNI
/// fails.
fn native_activity() -> Option<*mut c_void> {
    let app = APP.get()?;
    // ndk-context's context is the Application, not the activity: the activity is android-activity's own
    // global reference.
    let activity = app.activity_as_ptr();
    if activity.is_null() {
        return None;
    }
    let vm_ptr = ndk_context::android_context().vm();
    // SAFETY: android-activity sets ndk-context's VM pointer before `android_main` runs and keeps it valid for
    // the process.
    let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }.ok()?;
    let mut env = vm.attach_current_thread_permanently().ok()?;
    // SAFETY: a global reference android-activity owns and keeps while `app` lives; a `JObject` going out of
    // scope leaves it be.
    let activity = unsafe { JObject::from_raw(activity.cast()) };
    // The class's own static field: its getter `getGameActivityNativeHandle()` (GameActivity 4.4.0) returns
    // the handle only once the native side is destroyed, and 0 while it is live.
    let handle = env.with_local_frame(4, |env| {
        let class = env.get_object_class(&activity)?;
        env.get_static_field(&class, "nativeHandle", "J")?.j()
    });
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    handle
        .ok()
        .filter(|&h| h != 0)
        .map(|h| h as usize as *mut c_void)
}

/// Whether GameActivity sees the soft keyboard in the window insets now.
pub fn keyboard_visible() -> Option<bool> {
    let activity = native_activity()?;
    // SAFETY: a non-zero handle is the live activity's GameActivity struct (GameActivity.java's own
    // nativeHandle; onDestroy sets it to 0 after `terminateNativeCode`). That call frees the struct only once
    // android-activity's glue has seen `android_main`'s thread finish, and this runs on that thread, so the
    // struct cannot be freed under it.
    Some(unsafe { GameActivity_isSoftwareKeyboardVisible(activity) })
}

/// The `uiMode` of the activity's Java `Configuration`, which holds the night mode. Not `AndroidApp::config`: that is read
/// from the asset manager as the change is announced, and still had the mode before it (Android 14).
pub fn ui_mode() -> Option<i32> {
    let activity = native_activity()?;
    // SAFETY: as in `keyboard_visible`; the call only reads what the UI thread stored of the configuration.
    Some(unsafe { GameActivity_getUIMode(activity) })
}

/// Keeps the screen on while the activity's window shows, or lets it time out again. Not through
/// `AndroidApp::set_window_flags`: android-activity 0.6 hands its flags to add and to remove to a C call that takes
/// values and a mask (the header names them wrongly), so adding a flag changes nothing.
pub fn keep_screen_on(on: bool) {
    set_window_flag(FLAG_KEEP_SCREEN_ON, on);
}

/// Hides the status bar while the activity's window shows, or shows it again.
pub fn hide_status_bar(hidden: bool) {
    set_window_flag(FLAG_FULLSCREEN, hidden);
}

/// Sets or clears one of the window's flags.
fn set_window_flag(flag: u32, on: bool) {
    let Some(activity) = native_activity() else {
        tracing::warn!("window flag {flag:#x}: no activity");
        return;
    };
    let values = if on { flag } else { 0 };
    // SAFETY: as in `keyboard_visible`; the call only queues the change for the activity's UI thread.
    unsafe { GameActivity_setWindowFlags(activity, values, flag) };
}

/// How much of the window's bottom the docked soft keyboard covers, in physical pixels: 0 when it is hidden,
/// floating, or a hardware keyboard types. During a slide this is already where the keyboard goes.
pub fn keyboard_height() -> Option<i32> {
    let activity = native_activity()?;
    let mut r = ARect::default();
    // SAFETY: as in `keyboard_visible`; the kind is a valid GameCommonInsetsType and `r` a writable ARect.
    unsafe { GameActivity_getWindowInsets(activity, INSETS_IME, &mut r) };
    Some(r.bottom)
}

/// Whether GameActivity's editor (its `GameTextInput`) exists yet, so that `AndroidApp::text_input_state` may
/// be called. GameActivity starts `android_main`'s thread from inside its native `onCreate` and creates the
/// editor only after that returns; reading the editor state before then dereferences a null `GameTextInput`
/// and crashes the app at launch (SIGSEGV at address 0x30, its mutex). The Java side publishes
/// `nativeHandle` only after the whole native start, editor included, so a non-zero handle whose editor is
/// set means the state can be read. Once true it stays true: the editor lives as long as the activity, and
/// lumen's process ends with the activity.
pub fn text_input_ready() -> bool {
    static READY: AtomicBool = AtomicBool::new(false);
    if READY.load(Ordering::Relaxed) {
        return true;
    }
    let Some(activity) = native_activity() else {
        return false;
    };
    // SAFETY: as in `keyboard_visible`; the call only reads a field of the struct.
    let ready = !unsafe { GameActivity_getTextInput(activity) }.is_null();
    READY.store(ready, Ordering::Relaxed);
    ready
}

/// The insets the system bars and a camera cutout take from each side, in physical pixels: (`left`, `top`,
/// `right`, `bottom`), the larger of the two on each side.
pub fn safe_insets() -> Option<(i32, i32, i32, i32)> {
    let activity = native_activity()?;
    let get = |kind| {
        let mut r = ARect::default();
        // SAFETY: as in `keyboard_visible`; `kind` is a valid GameCommonInsetsType and `r` a writable ARect.
        unsafe { GameActivity_getWindowInsets(activity, kind, &mut r) };
        r
    };
    let bars = get(INSETS_SYSTEM_BARS);
    let cutout = get(INSETS_DISPLAY_CUTOUT);
    Some((
        bars.left.max(cutout.left),
        bars.top.max(cutout.top),
        bars.right.max(cutout.right),
        bars.bottom.max(cutout.bottom),
    ))
}
