//! System-key grab: while input grab is on, Super, Alt+Tab, Ctrl+Esc and the other keys the local system
//! keeps for itself reach the Host instead.
//!
//! [`SystemKeyGrab`] is the platform-neutral state machine; a [`GrabBackend`] does the platform's part:
//!
//! * Wayland ([`wayland`]): the compositor's keyboard-shortcuts-inhibit protocol on the window's surface.
//!   Relative mouse motion uses pointer constraints and relative-pointer, which winit's
//!   `set_cursor_grab(Locked)` already asks for, so the shell keeps doing that part.
//! * X11 ([`x11`]): `XGrabKeyboard` on the window. winit already turns on detectable auto-repeat
//!   (`XkbSetDetectableAutoRepeat`) when it opens an X11 window, so key-repeat reaches lumen-input's combo
//!   engine as presses with no release between them.
//! * Windows (`windows`): a low-level keyboard hook that takes every key while the window is in front and
//!   hands it over through [`GrabBackend::take_captured`].
//! * macOS (`macos`): a `CGEventTap` that does the same; it needs the Accessibility permission, and the first
//!   grab shows the system's prompt for it.
//! * Android and iOS: nothing to grab ([`NoGrab`]).
//!
//! The grab is held only while it is wanted and the window has focus. Releasing it (input grab turned off,
//! or focus lost) gives a key-up for every key pressed while it was wanted, so the Host never keeps a key
//! stuck down.

use std::collections::BTreeSet;
use std::sync::Arc;

use winit::keyboard::KeyCode;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
pub mod wayland;
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
pub mod x11;

/// Wakes the event loop when a backend captured keys outside winit (the Windows hook, the macOS tap):
/// the shell then calls [`SystemKeyGrab::take_captured`].
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// A key event a backend took before the window system could act on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapturedKey {
    pub code: KeyCode,
    pub pressed: bool,
}

/// Why the system keys could not be grabbed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GrabError {
    /// The system asks the person for a permission first (macOS Accessibility).
    #[error("permission needed: {0}")]
    NeedsPermission(String),
    /// This platform or desktop cannot grab system keys.
    #[error("not supported: {0}")]
    Unsupported(String),
    /// The grab was refused this time (another app holds the keyboard, the window is not shown yet).
    #[error("{0}")]
    Failed(String),
}

/// The platform's part of the system-key grab.
pub trait GrabBackend {
    /// A short name for log lines ("wayland", "x11", "windows", "macos", "none").
    fn name(&self) -> &'static str;
    /// Start taking the system keys for the window. Called only while not grabbed.
    fn grab(&mut self) -> Result<(), GrabError>;
    /// Give the system keys back. Called only while grabbed.
    fn release(&mut self);
    /// Key events taken outside the window system since the last call (Windows and macOS).
    fn take_captured(&mut self) -> Vec<CapturedKey> {
        Vec::new()
    }
}

impl<B: GrabBackend + ?Sized> GrabBackend for Box<B> {
    fn name(&self) -> &'static str {
        (**self).name()
    }
    fn grab(&mut self) -> Result<(), GrabError> {
        (**self).grab()
    }
    fn release(&mut self) {
        (**self).release()
    }
    fn take_captured(&mut self) -> Vec<CapturedKey> {
        (**self).take_captured()
    }
}

/// Where the system-key grab stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrabStatus {
    /// Input grab is off.
    Off,
    /// The system keys go to the window.
    Active,
    /// Input grab is on but the window has no focus; the grab comes back with focus.
    Suspended,
    /// Input grab is on but the backend refused; the system keeps its keys.
    Failed(GrabError),
}

/// The system-key grab's state machine: holds the backend's grab exactly while input grab is wanted and
/// the window has focus, and remembers the keys pressed meanwhile so that a release can lift them all.
pub struct SystemKeyGrab<B: GrabBackend> {
    backend: B,
    wanted: bool,
    focused: bool,
    active: bool,
    error: Option<GrabError>,
    /// Keys pressed while the grab was wanted and not released since.
    held: BTreeSet<KeyCode>,
}

impl<B: GrabBackend> SystemKeyGrab<B> {
    /// A new grab, off, for a window that has focus.
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            wanted: false,
            focused: true,
            active: false,
            error: None,
            held: BTreeSet::new(),
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// True while the backend holds the system keys.
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn is_wanted(&self) -> bool {
        self.wanted
    }

    pub fn status(&self) -> GrabStatus {
        match (self.wanted, self.active, &self.error) {
            (false, _, _) => GrabStatus::Off,
            (true, true, _) => GrabStatus::Active,
            (true, false, Some(e)) if self.focused => GrabStatus::Failed(e.clone()),
            (true, false, _) => GrabStatus::Suspended,
        }
    }

    /// Turn input grab on or off. Returns the key-ups to send: every key still held, when the grab goes.
    pub fn set_wanted(&mut self, wanted: bool) -> Vec<KeyCode> {
        self.wanted = wanted;
        self.apply()
    }

    /// The window gained or lost keyboard focus. Returns the key-ups to send when focus went.
    pub fn focus_changed(&mut self, focused: bool) -> Vec<KeyCode> {
        self.focused = focused;
        self.apply()
    }

    /// Note a key event the window got (from winit or from [`take_captured`](Self::take_captured)).
    pub fn key(&mut self, code: KeyCode, pressed: bool) {
        if !pressed {
            self.held.remove(&code);
        } else if self.wanted {
            self.held.insert(code);
        }
    }

    /// Key events the backend took outside the window system, noted as held or released.
    pub fn take_captured(&mut self) -> Vec<CapturedKey> {
        let keys = self.backend.take_captured();
        for k in &keys {
            self.key(k.code, k.pressed);
        }
        keys
    }

    /// Keys pressed while the grab was wanted and not released since.
    pub fn held(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.held.iter().copied()
    }

    fn apply(&mut self) -> Vec<KeyCode> {
        let should = self.wanted && self.focused;
        if should {
            if !self.active {
                match self.backend.grab() {
                    Ok(()) => {
                        self.active = true;
                        self.error = None;
                    }
                    Err(e) => {
                        tracing::warn!("system-key grab ({}): {e}", self.backend.name());
                        self.error = Some(e);
                    }
                }
            }
            return Vec::new();
        }
        if self.active {
            self.backend.release();
            self.active = false;
        }
        self.error = None;
        std::mem::take(&mut self.held).into_iter().collect()
    }
}

impl<B: GrabBackend> Drop for SystemKeyGrab<B> {
    fn drop(&mut self) {
        if self.active {
            self.backend.release();
        }
    }
}

/// The backend for platforms with nothing to grab (Android, iOS, an unknown Linux window system).
#[derive(Debug, Clone)]
pub struct NoGrab {
    pub reason: &'static str,
}

impl GrabBackend for NoGrab {
    fn name(&self) -> &'static str {
        "none"
    }
    fn grab(&mut self) -> Result<(), GrabError> {
        Err(GrabError::Unsupported(self.reason.to_string()))
    }
    fn release(&mut self) {}
}

/// What a keyboard hook (Windows) or event tap (macOS) does with one key event while the grab is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookVerdict {
    /// Take it: the system never sees it, and the shell gets it through [`GrabBackend::take_captured`].
    Capture,
    /// Let it through to the system (and from there to winit).
    PassThrough,
}

/// The hook's rule: every press is taken, and a release only when its press was taken. A key held from
/// before the grab started is released through the system, which saw it go down.
#[derive(Debug, Default, Clone)]
pub struct HookFilter {
    taken: BTreeSet<u32>,
}

impl HookFilter {
    /// The verdict for a key event, by the platform's key code.
    pub fn key(&mut self, code: u32, pressed: bool) -> HookVerdict {
        if pressed {
            self.taken.insert(code);
            HookVerdict::Capture
        } else if self.taken.remove(&code) {
            HookVerdict::Capture
        } else {
            HookVerdict::PassThrough
        }
    }

    /// Forget the taken presses (the grab ended).
    pub fn clear(&mut self) {
        self.taken.clear();
    }
}

/// The backend for this window on this platform. The window must outlive the backend: drop the
/// [`SystemKeyGrab`] before the window and the event loop go (`ApplicationHandler::exiting`).
pub fn platform_backend(window: &winit::window::Window, waker: Waker) -> Box<dyn GrabBackend> {
    #[cfg(target_os = "linux")]
    {
        use winit::raw_window_handle::{
            HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
        };
        let _ = waker;
        let display = window.display_handle().map(|h| h.as_raw());
        let handle = window.window_handle().map(|h| h.as_raw());
        match (display, handle) {
            (Ok(RawDisplayHandle::Wayland(d)), Ok(RawWindowHandle::Wayland(w))) => {
                // SAFETY: both pointers come from the live winit window, which outlives the backend.
                match unsafe { wayland::WaylandGrab::new(d.display, w.surface) } {
                    Ok(g) => Box::new(g),
                    Err(e) => {
                        tracing::warn!("system-key grab: Wayland setup failed: {e}");
                        Box::new(NoGrab {
                            reason: "the Wayland setup failed",
                        })
                    }
                }
            }
            (Ok(RawDisplayHandle::Xlib(d)), Ok(RawWindowHandle::Xlib(w))) => match d.display {
                // SAFETY: the display comes from the live winit window, which outlives the backend.
                Some(display) => match unsafe { x11::X11Grab::new(display, w.window) } {
                    Ok(g) => Box::new(g),
                    Err(e) => {
                        tracing::warn!("system-key grab: X11 setup failed: {e}");
                        Box::new(NoGrab {
                            reason: "Xlib could not be loaded",
                        })
                    }
                },
                None => Box::new(NoGrab {
                    reason: "the X11 window has no Xlib display",
                }),
            },
            _ => Box::new(NoGrab {
                reason: "neither Wayland nor X11",
            }),
        }
    }
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        match window.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(w)) => Box::new(windows::HookGrab::new(w.hwnd.get(), waker)),
            _ => Box::new(NoGrab {
                reason: "no Win32 window handle",
            }),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = window;
        Box::new(macos::TapGrab::new(waker))
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = (window, waker);
        Box::new(NoGrab {
            reason: "phones have no system keys to grab",
        })
    }
}
