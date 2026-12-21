//! X11: `XGrabKeyboard` on the window, through winit's own Xlib display.
//!
//! With the keyboard grabbed, the window manager no longer sees Super, Alt+Tab and the like; with
//! `owner_events` on, key events still reach the window the usual way, so winit delivers them.
//! Detectable auto-repeat is already on: winit calls `XkbSetDetectableAutoRepeat` when it opens an X11
//! window, so a held key repeats as presses with no release between them (what lumen-input's combo engine
//! needs).
//!
//! Under Xwayland `XGrabKeyboard` reports success even when the Wayland compositor goes on acting on its own
//! shortcuts, so the first grab there logs one line that says so.

use std::ffi::{CStr, c_ulong, c_void};
use std::ptr::NonNull;

use x11_dl::xlib;

use super::{GrabBackend, GrabError};

/// The X11 backend.
pub struct X11Grab {
    xlib: xlib::Xlib,
    display: *mut xlib::Display,
    window: xlib::Window,
    /// What to log at the first grab that succeeds, then `None`.
    note: Option<&'static str>,
}

impl X11Grab {
    /// A backend over winit's Xlib display and the window's id.
    ///
    /// # Safety
    ///
    /// The display must stay open for as long as the backend: drop it before the event loop.
    pub unsafe fn new(display: NonNull<c_void>, window: c_ulong) -> Result<Self, String> {
        let xlib = xlib::Xlib::open().map_err(|e| e.to_string())?;
        let display = display.as_ptr().cast();
        let note = xwayland_note(|name| {
            let (mut opcode, mut event, mut error) = (0, 0, 0);
            // SAFETY: the display is live (see above), the name ends in NUL, and the results go to locals.
            let found = unsafe {
                (xlib.XQueryExtension)(display, name.as_ptr(), &mut opcode, &mut event, &mut error)
            };
            found != xlib::False
        });
        Ok(Self {
            xlib,
            display,
            window,
            note,
        })
    }
}

/// The extension Xwayland (23.1 and later) offers so that clients can tell it from a real X server.
const XWAYLAND_EXTENSION: &CStr = c"XWAYLAND";

/// What to tell the person about system keys on this X server, given whether it has an extension: under
/// Xwayland a grab that succeeds may still leave the compositor its own shortcuts.
fn xwayland_note(has_extension: impl FnOnce(&CStr) -> bool) -> Option<&'static str> {
    has_extension(XWAYLAND_EXTENSION).then_some(
        "Input grab under Xwayland: system keys (Super, Alt+Tab) may stay local, as the compositor can keep \
         its own shortcuts; a Wayland window avoids this (start lumen with WAYLAND_DISPLAY set)",
    )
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
            if let Some(note) = self.note.take() {
                tracing::warn!("{note}");
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xwayland_is_told_that_system_keys_may_stay_local() {
        let note = xwayland_note(|name| name == c"XWAYLAND").expect("a note under Xwayland");
        assert!(note.contains("may stay local"), "{note}");
        assert!(note.contains("Wayland window"), "{note}");
    }

    #[test]
    fn a_real_x_server_gets_no_note() {
        assert_eq!(xwayland_note(|_| false), None);
    }
}
