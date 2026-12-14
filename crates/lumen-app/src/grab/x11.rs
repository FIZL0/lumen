//! X11: `XGrabKeyboard` on the window, through winit's own Xlib display.
//!
//! With the keyboard grabbed, the window manager no longer sees Super, Alt+Tab and the like; with
//! `owner_events` on, key events still reach the window the usual way, so winit delivers them.
//! Detectable auto-repeat is already on: winit calls `XkbSetDetectableAutoRepeat` when it opens an X11
//! window, so a held key repeats as presses with no release between them (what lumen-input's combo engine
//! needs).

use std::ffi::{c_ulong, c_void};
use std::ptr::NonNull;

use x11_dl::xlib;

use super::{GrabBackend, GrabError};

/// The X11 backend.
pub struct X11Grab {
    xlib: xlib::Xlib,
    display: *mut xlib::Display,
    window: xlib::Window,
}

impl X11Grab {
    /// A backend over winit's Xlib display and the window's id.
    ///
    /// # Safety
    ///
    /// The display must stay open for as long as the backend: drop it before the event loop.
    pub unsafe fn new(display: NonNull<c_void>, window: c_ulong) -> Result<Self, String> {
        let xlib = xlib::Xlib::open().map_err(|e| e.to_string())?;
        Ok(Self {
            xlib,
            display: display.as_ptr().cast(),
            window,
        })
    }
}

/// What an `XGrabKeyboard` result means.
fn grab_failure(code: i32) -> String {
    match code {
        xlib::AlreadyGrabbed => "another app holds the keyboard".into(),
        xlib::GrabNotViewable => "the window is not shown yet".into(),
        xlib::GrabFrozen => "the keyboard is frozen by another grab".into(),
        xlib::GrabInvalidTime => "the grab time was out of date".into(),
        other => format!("XGrabKeyboard returned {other}"),
    }
}

impl GrabBackend for X11Grab {
    fn name(&self) -> &'static str {
        "x11"
    }

    fn grab(&mut self) -> Result<(), GrabError> {
        // SAFETY: the display is winit's live connection (see `new`); the window is ours.
        let code = unsafe {
            let code = (self.xlib.XGrabKeyboard)(
                self.display,
                self.window,
                xlib::True,
                xlib::GrabModeAsync,
                xlib::GrabModeAsync,
                xlib::CurrentTime,
            );
            (self.xlib.XFlush)(self.display);
            code
        };
        if code == xlib::GrabSuccess {
            Ok(())
        } else {
            Err(GrabError::Failed(grab_failure(code)))
        }
    }

    fn release(&mut self) {
        // SAFETY: as in `grab`.
        unsafe {
            (self.xlib.XUngrabKeyboard)(self.display, xlib::CurrentTime);
            (self.xlib.XFlush)(self.display);
        }
    }
}
