//! macOS: a `CGEventTap` on the session's keyboard events.
//!
//! macOS acts on Cmd+Tab, Cmd+Space, Mission Control keys and the like before the window sees them, so
//! while the grab is held the tap takes every key event (keyDown, keyUp, and flagsChanged for the modifier
//! keys): the system never sees it, and the shell gets it from [`GrabBackend::take_captured`] after the
//! [`Waker`] wakes the event loop. The grab is held only while lumen's window has focus.
//!
//! A tap that reads the keyboard needs the Accessibility permission. The first grab asks for it with the
//! system's prompt (`AXIsProcessTrustedWithOptions`); until the person allows lumen under System Settings >
//! Privacy & Security > Accessibility, the grab fails with [`GrabError::NeedsPermission`] and the system
//! keeps its keys.
//!
//! Key codes are macOS virtual key codes, which winit's `PhysicalKey::from_scancode` reads on macOS.

use std::ffi::c_void;
use std::sync::Mutex;

use winit::keyboard::PhysicalKey;
use winit::platform::scancode::PhysicalKeyExtScancode;

use super::{CapturedKey, GrabBackend, GrabError, HookFilter, HookVerdict, Waker};

type CFTypeRef = *const c_void;
type CFMachPortRef = *mut c_void;
type CFRunLoopSourceRef = *mut c_void;
type CFRunLoopRef = *mut c_void;
type CGEventRef = *mut c_void;
type CGEventTapProxy = *mut c_void;
type TapCallback = extern "C" fn(CGEventTapProxy, u32, CGEventRef, *mut c_void) -> CGEventRef;

/// The callbacks structs CoreFoundation exports for CF-typed dictionaries (only their address is used).
#[repr(C)]
struct CFDictionaryCallBacks {
    _opaque: [usize; 6],
}

const SESSION_EVENT_TAP: u32 = 1;
const HEAD_INSERT_EVENT_TAP: u32 = 0;
const EVENT_TAP_OPTION_DEFAULT: u32 = 0;
const KEY_DOWN: u32 = 10;
const KEY_UP: u32 = 11;
const FLAGS_CHANGED: u32 = 12;
const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;
const KEYBOARD_EVENT_KEYCODE: u32 = 9;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        events_of_interest: u64,
        callback: TapCallback,
        user_info: *mut c_void,
    ) -> CFMachPortRef;
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
    fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
    fn CGEventGetFlags(event: CGEventRef) -> u64;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: CFTypeRef;
    static kCFBooleanTrue: CFTypeRef;
    static kCFTypeDictionaryKeyCallBacks: CFDictionaryCallBacks;
    static kCFTypeDictionaryValueCallBacks: CFDictionaryCallBacks;
    fn CFMachPortCreateRunLoopSource(
        allocator: CFTypeRef,
        port: CFMachPortRef,
        order: isize,
    ) -> CFRunLoopSourceRef;
    fn CFMachPortInvalidate(port: CFMachPortRef);
    fn CFRunLoopGetMain() -> CFRunLoopRef;
    fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFTypeRef);
    fn CFRunLoopRemoveSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFTypeRef);
    fn CFDictionaryCreate(
        allocator: CFTypeRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        count: isize,
        key_callbacks: *const CFDictionaryCallBacks,
        value_callbacks: *const CFDictionaryCallBacks,
    ) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: CFTypeRef;
    fn AXIsProcessTrustedWithOptions(options: CFTypeRef) -> bool;
}

/// What the tap shares with the backend. One grab at a time: lumen has one window.
struct Shared {
    /// The tap's port, to turn it back on when macOS turns it off.
    port: usize,
    filter: HookFilter,
    keys: Vec<CapturedKey>,
    waker: Waker,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

/// The device-dependent flag bit of a modifier key (by virtual key code), to tell its press from its
/// release in a flagsChanged event. Caps Lock and Fn are left to the system.
fn modifier_bit(keycode: u32) -> Option<u64> {
    Some(match keycode {
        0x3B => 0x0000_0001, // left Control
        0x38 => 0x0000_0002, // left Shift
        0x3C => 0x0000_0004, // right Shift
        0x37 => 0x0000_0008, // left Command
        0x36 => 0x0000_0010, // right Command
        0x3A => 0x0000_0020, // left Option
        0x3D => 0x0000_0040, // right Option
        0x3E => 0x0000_2000, // right Control
        _ => return None,
    })
}

/// Take the event, or let it through. Returns true when taken.
fn take(kind: u32, event: CGEventRef) -> bool {
    // SAFETY: `event` is the live event the tap was handed.
    let keycode = unsafe { CGEventGetIntegerValueField(event, KEYBOARD_EVENT_KEYCODE) } as u32;
    let pressed = match kind {
        KEY_DOWN => true,
        KEY_UP => false,
        FLAGS_CHANGED => match modifier_bit(keycode) {
            // SAFETY: as above.
            Some(bit) => (unsafe { CGEventGetFlags(event) } & bit) != 0,
            None => return false,
        },
        _ => return false,
    };
    let PhysicalKey::Code(code) = PhysicalKey::from_scancode(keycode) else {
        return false;
    };
    let waker = {
        let Ok(mut guard) = SHARED.lock() else {
            return false;
        };
        let Some(shared) = guard.as_mut() else {
            return false;
        };
        if shared.filter.key(keycode, pressed) == HookVerdict::PassThrough {
            return false;
        }
        shared.keys.push(CapturedKey { code, pressed });
        shared.waker.clone()
    };
    waker();
    true
}

extern "C" fn tap_callback(
    _proxy: CGEventTapProxy,
    kind: u32,
    event: CGEventRef,
    _user: *mut c_void,
) -> CGEventRef {
    if kind == TAP_DISABLED_BY_TIMEOUT || kind == TAP_DISABLED_BY_USER_INPUT {
        if let Ok(guard) = SHARED.lock()
            && let Some(shared) = guard.as_ref()
        {
            // SAFETY: the port is live while `Shared` is set (cleared before the port goes).
            unsafe { CGEventTapEnable(shared.port as CFMachPortRef, true) };
        }
        return event;
    }
    if take(kind, event) {
        std::ptr::null_mut()
    } else {
        event
    }
}

/// True when lumen may read the keyboard; the first call shows the system's prompt.
fn trusted(prompt: bool) -> bool {
    if !prompt {
        // SAFETY: a null options dictionary just asks.
        return unsafe { AXIsProcessTrustedWithOptions(std::ptr::null()) };
    }
    // SAFETY: a one-entry CF dictionary built from CoreFoundation's own constants, released after use.
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let options = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            &raw const kCFTypeDictionaryKeyCallBacks,
            &raw const kCFTypeDictionaryValueCallBacks,
        );
        let trusted = AXIsProcessTrustedWithOptions(options);
        if !options.is_null() {
            CFRelease(options);
        }
        trusted
    }
}

/// The macOS backend.
pub struct TapGrab {
    waker: Waker,
    port: CFMachPortRef,
    source: CFRunLoopSourceRef,
    /// The permission prompt was shown this run; later grabs only ask quietly.
    prompted: bool,
}

impl TapGrab {
    pub fn new(waker: Waker) -> Self {
        Self {
            waker,
            port: std::ptr::null_mut(),
            source: std::ptr::null_mut(),
            prompted: false,
        }
    }
}

const PERMISSION_HINT: &str = "allow lumen under System Settings > Privacy & Security > Accessibility, then turn input grab on again";

impl GrabBackend for TapGrab {
    fn name(&self) -> &'static str {
        "macos"
    }

    fn grab(&mut self) -> Result<(), GrabError> {
        let prompt = !self.prompted;
        self.prompted = true;
        if !trusted(prompt) {
            return Err(GrabError::NeedsPermission(PERMISSION_HINT.into()));
        }
        let mask = (1u64 << KEY_DOWN) | (1u64 << KEY_UP) | (1u64 << FLAGS_CHANGED);
        // SAFETY: creates the tap with a callback that lives for the whole program.
        let port = unsafe {
            CGEventTapCreate(
                SESSION_EVENT_TAP,
                HEAD_INSERT_EVENT_TAP,
                EVENT_TAP_OPTION_DEFAULT,
                mask,
                tap_callback,
                std::ptr::null_mut(),
            )
        };
        if port.is_null() {
            return Err(GrabError::NeedsPermission(PERMISSION_HINT.into()));
        }
        if let Ok(mut guard) = SHARED.lock() {
            *guard = Some(Shared {
                port: port as usize,
                filter: HookFilter::default(),
                keys: Vec::new(),
                waker: self.waker.clone(),
            });
        }
        // SAFETY: the port was just created; the source joins the main run loop, which winit runs.
        unsafe {
            let source = CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0);
            CFRunLoopAddSource(CFRunLoopGetMain(), source, kCFRunLoopCommonModes);
            CGEventTapEnable(port, true);
            self.source = source;
        }
        self.port = port;
        Ok(())
    }

    fn release(&mut self) {
        if let Ok(mut guard) = SHARED.lock() {
            *guard = None;
        }
        // SAFETY: the port and source `grab` made, undone once.
        unsafe {
            if !self.port.is_null() {
                CGEventTapEnable(self.port, false);
            }
            if !self.source.is_null() {
                CFRunLoopRemoveSource(CFRunLoopGetMain(), self.source, kCFRunLoopCommonModes);
                CFRelease(self.source);
                self.source = std::ptr::null_mut();
            }
            if !self.port.is_null() {
                CFMachPortInvalidate(self.port);
                CFRelease(self.port);
                self.port = std::ptr::null_mut();
            }
        }
    }

    fn take_captured(&mut self) -> Vec<CapturedKey> {
        match SHARED.lock() {
            Ok(mut guard) => guard
                .as_mut()
                .map(|s| std::mem::take(&mut s.keys))
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }
}

impl Drop for TapGrab {
    fn drop(&mut self) {
        self.release();
    }
}
