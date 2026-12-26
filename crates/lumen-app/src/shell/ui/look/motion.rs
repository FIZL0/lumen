//! Whether the person asked their system for less motion. The kit's spinner, skeleton sheen and switch stand still
//! then.
//!
//! * iOS and macOS: Reduce Motion. Windows: Animation effects off. Android: Remove animations.
//! * Linux: GNOME's `enable-animations` setting (GTK desktops share it), read once a launch through `gsettings`.
//!   A desktop without it keeps its motion.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long an answer is kept: the setting can change while lumen runs.
const KEEP: Duration = Duration::from_secs(5);

fn override_id() -> egui::Id {
    egui::Id::unique("lumen-reduce-motion")
}

/// Makes `ctx` answer `reduced` whatever the system says (tests, and the pictures and runs they are made of).
pub fn set_reduced(ctx: &egui::Context, reduced: bool) {
    ctx.data_mut(|d| d.insert_temp(override_id(), reduced));
}

/// True when things on the screen should not move.
pub fn reduced(ctx: &egui::Context) -> bool {
    if let Some(set) = ctx.data(|d| d.get_temp::<bool>(override_id())) {
        return set;
    }
    // Unit tests do not depend on the machine they run on.
    !cfg!(test) && system()
}

fn system() -> bool {
    static KEPT: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((when, answer)) = *kept
        && when.elapsed() < KEEP
    {
        return answer;
    }
    let answer = platform::reduced();
    *kept = Some((Instant::now(), answer));
    answer
}

#[cfg(target_os = "ios")]
mod platform {
    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        fn UIAccessibilityIsReduceMotionEnabled() -> bool;
    }

    pub fn reduced() -> bool {
        // SAFETY: a UIKit function with no arguments, called on the main thread (where winit draws).
        unsafe { UIAccessibilityIsReduceMotionEnabled() }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CStr, c_char, c_void};

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }
    // NSWorkspace lives in AppKit.
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    /// `[[NSWorkspace sharedWorkspace] accessibilityDisplayShouldReduceMotion]`
    pub fn reduced() -> bool {
        const CLASS: &CStr = c"NSWorkspace";
        const SHARED: &CStr = c"sharedWorkspace";
        const REDUCE: &CStr = c"accessibilityDisplayShouldReduceMotion";
        type GetObject = unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void;
        type GetBool = unsafe extern "C" fn(*mut c_void, *const c_void) -> i8;
        // SAFETY: both messages take no arguments; objc_msgSend is called through the type each method has
        // (BOOL is one byte on every Mac). A message to nil answers zero.
        unsafe {
            let send: unsafe extern "C" fn() = objc_msgSend;
            let get_object = std::mem::transmute::<unsafe extern "C" fn(), GetObject>(send);
            let get_bool = std::mem::transmute::<unsafe extern "C" fn(), GetBool>(send);
            let class = objc_getClass(CLASS.as_ptr());
            let workspace = get_object(class, sel_registerName(SHARED.as_ptr()));
            get_bool(workspace, sel_registerName(REDUCE.as_ptr())) != 0
        }
    }
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };

    pub fn reduced() -> bool {
        let mut animate: i32 = 1;
        // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the pointer.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0)
        };
        ok != 0 && animate == 0
    }
}

#[cfg(target_os = "android")]
mod platform {
    use jni::JavaVM;
    use jni::objects::{JObject, JValue};

    /// `Settings.Global.getFloat(resolver, "animator_duration_scale", 1) == 0`, which Remove animations sets.
    pub fn reduced() -> bool {
        read().unwrap_or(false)
    }

    fn read() -> jni::errors::Result<bool> {
        let context = ndk_context::android_context();
        // SAFETY: android-activity sets ndk-context's VM and activity pointers before `android_main` runs and
        // keeps them valid for the process.
        let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        // `activity` is a global reference android-activity owns; a `JObject` going out of scope leaves it be.
        let activity = unsafe { JObject::from_raw(context.context().cast()) };
        // The draw thread never returns to Java, so its local references are freed here.
        let scale = env.with_local_frame(8, |env| {
            let resolver = env
                .call_method(
                    &activity,
                    "getContentResolver",
                    "()Landroid/content/ContentResolver;",
                    &[],
                )?
                .l()?;
            let name = env.new_string("animator_duration_scale")?;
            env.call_static_method(
                "android/provider/Settings$Global",
                "getFloat",
                "(Landroid/content/ContentResolver;Ljava/lang/String;F)F",
                &[
                    JValue::Object(&resolver),
                    JValue::Object(&name),
                    JValue::Float(1.0),
                ],
            )?
            .f()
        });
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        Ok(scale? == 0.0)
    }
}

#[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "android", windows)))]
mod platform {
    use std::process::{Command, Stdio};
    use std::sync::Once;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Asks `gsettings` on a thread of its own, so no frame waits for it; until it answers, things move.
    pub fn reduced() -> bool {
        static ASKED: Once = Once::new();
        static REDUCED: AtomicBool = AtomicBool::new(false);
        ASKED.call_once(|| {
            std::thread::spawn(|| {
                let out = Command::new("gsettings")
                    .args(["get", "org.gnome.desktop.interface", "enable-animations"])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output();
                if let Ok(out) = out {
                    let off = String::from_utf8_lossy(&out.stdout).trim() == "false";
                    REDUCED.store(off, Ordering::Relaxed);
                }
            });
        });
        REDUCED.load(Ordering::Relaxed)
    }
}
