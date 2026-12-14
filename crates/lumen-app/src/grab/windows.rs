//! Windows: a low-level keyboard hook (`WH_KEYBOARD_LL`).
//!
//! Windows acts on the Windows key, Alt+Tab, Ctrl+Esc and Alt+Esc before any window sees them, so while the
//! grab is held and lumen's window is in front, the hook takes every key event: the system never sees it,
//! and the shell gets it from [`GrabBackend::take_captured`] after the [`Waker`] wakes the event loop. A
//! key held from before the grab is released through the system ([`HookFilter`]). Ctrl+Alt+Del cannot be
//! taken (it is the secure attention sequence); the combo engine's Ctrl+Alt+Del action sends it instead.
//!
//! The hook runs on the thread that installed it (winit's), from inside its message loop.

use std::sync::Mutex;

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use winit::keyboard::PhysicalKey;
use winit::platform::scancode::PhysicalKeyExtScancode;

use super::{CapturedKey, GrabBackend, GrabError, HookFilter, HookVerdict, Waker};

/// What the hook shares with the backend. One grab at a time: lumen has one window.
struct Shared {
    hwnd: isize,
    filter: HookFilter,
    keys: Vec<CapturedKey>,
    waker: Waker,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

/// The Windows backend.
pub struct HookGrab {
    hwnd: isize,
    waker: Waker,
    hook: isize,
}

impl HookGrab {
    /// A backend for the window with this `HWND`.
    pub fn new(hwnd: isize, waker: Waker) -> Self {
        Self {
            hwnd,
            waker,
            hook: 0,
        }
    }
}

/// Take the event, or let it through. Returns true when taken.
fn take(info: &KBDLLHOOKSTRUCT, message: u32) -> bool {
    let pressed = match message {
        WM_KEYDOWN | WM_SYSKEYDOWN => true,
        WM_KEYUP | WM_SYSKEYUP => false,
        _ => return false,
    };
    // Events lumen or another app injected (SendInput) pass.
    if info.flags & LLKHF_INJECTED != 0 {
        return false;
    }
    let scancode = info.scanCode
        | if info.flags & LLKHF_EXTENDED != 0 {
            0xE000
        } else {
            0
        };
    let PhysicalKey::Code(code) = PhysicalKey::from_scancode(scancode) else {
        return false;
    };
    let waker = {
        let Ok(mut guard) = SHARED.lock() else {
            return false;
        };
        let Some(shared) = guard.as_mut() else {
            return false;
        };
        // SAFETY: plain Win32 call with no arguments.
        if pressed && unsafe { GetForegroundWindow() } as isize != shared.hwnd {
            return false;
        }
        if shared.filter.key(scancode, pressed) == HookVerdict::PassThrough {
            return false;
        }
        shared.keys.push(CapturedKey { code, pressed });
        shared.waker.clone()
    };
    waker();
    true
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && lparam != 0 {
        // SAFETY: for HC_ACTION, lparam points at the event's KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if take(info, wparam as u32) {
            return 1;
        }
    }
    // SAFETY: passing the event on, as the hook contract asks.
    unsafe { CallNextHookEx(0 as _, code, wparam, lparam) }
}

impl GrabBackend for HookGrab {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn grab(&mut self) -> Result<(), GrabError> {
        if let Ok(mut guard) = SHARED.lock() {
            *guard = Some(Shared {
                hwnd: self.hwnd,
                filter: HookFilter::default(),
                keys: Vec::new(),
                waker: self.waker.clone(),
            });
        }
        // SAFETY: installs `hook_proc` for this process's module; undone in `release`.
        let hook = unsafe {
            SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(hook_proc),
                GetModuleHandleW(std::ptr::null()),
                0,
            )
        };
        if hook as isize == 0 {
            if let Ok(mut guard) = SHARED.lock() {
                *guard = None;
            }
            return Err(GrabError::Failed(format!(
                "SetWindowsHookExW failed: {}",
                std::io::Error::last_os_error()
            )));
        }
        self.hook = hook as isize;
        Ok(())
    }

    fn release(&mut self) {
        if self.hook != 0 {
            // SAFETY: the hook `grab` installed.
            unsafe { UnhookWindowsHookEx(self.hook as _) };
            self.hook = 0;
        }
        if let Ok(mut guard) = SHARED.lock() {
            *guard = None;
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

impl Drop for HookGrab {
    fn drop(&mut self) {
        self.release();
    }
}
