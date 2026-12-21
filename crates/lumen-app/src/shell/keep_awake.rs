//! Keeps the Client's screen awake while a Stream shows: reading the Host's desktop touches nothing for minutes, and
//! the phone would lock, or the desktop's screensaver or idle lock would start.
//!
//! [`KeepAwake`] decides when: from a Stream's first picture until the Stream is left, and on a desktop not
//! while the system says lumen's window is minimized or covered (macOS and Windows; X11 only when covered; a Wayland
//! compositor sees to it itself). `hold` is the platform's part, and dropping what it returns gives the hold back:
//!
//! * Wayland: an idle inhibitor (`zwp_idle_inhibit_manager_v1`) on the window's surface.
//! * X11, and Wayland without that protocol: `org.freedesktop.ScreenSaver` on the session bus, which the desktops'
//!   idle locks answer to. X11 also has the X server's own screensaver and display power-off suspended.
//! * Windows: `SetThreadExecutionState`. macOS: an IOKit power assertion.
//! * iOS: the app's idle timer off. Android: the window's keep-screen-on flag.

use super::LumenApp;

/// When the platform's keep-awake is held; `H` gives it back when dropped.
#[derive(Debug)]
pub struct KeepAwake<H> {
    stream_shows: bool,
    window_visible: bool,
    held: Option<H>,
}

impl<H> Default for KeepAwake<H> {
    fn default() -> Self {
        Self {
            stream_shows: false,
            window_visible: true,
            held: None,
        }
    }
}

impl<H> KeepAwake<H> {
    /// A Stream's picture shows now, or no Stream does any more. `hold` is called only when it must be taken.
    pub fn stream_shows(&mut self, shows: bool, hold: impl FnOnce() -> Option<H>) {
        self.stream_shows = shows;
        self.apply(hold);
    }

    /// The window can be seen, or is minimized or fully covered.
    pub fn window_visible(&mut self, visible: bool, hold: impl FnOnce() -> Option<H>) {
        self.window_visible = visible;
        self.apply(hold);
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    fn apply(&mut self, hold: impl FnOnce() -> Option<H>) {
        if !(self.stream_shows && self.window_visible) {
            if self.held.take().is_some() {
                tracing::info!("keep awake: the screen may sleep again");
            }
        } else if self.held.is_none() {
            self.held = hold();
            if self.held.is_some() {
                tracing::info!("keep awake: the screen stays on");
            }
        }
    }
}

impl LumenApp {
    /// A Stream's first picture shows (`true`), or the Stream was left.
    pub(super) fn keep_awake_for_stream(&mut self, shows: bool) {
        let window = self.win.as_ref().map(|w| &w.window);
        self.keep_awake
            .stream_shows(shows, || platform::hold(window?));
    }

    /// Desktop: the window was minimized or covered, or can be seen again. A phone's app in the back holds nothing
    /// by itself: the system heeds only the app in front.
    pub(super) fn keep_awake_for_window(&mut self, visible: bool) {
        if super::soft_keys::PHONE {
            return;
        }
        let window = self.win.as_ref().map(|w| &w.window);
        self.keep_awake
            .window_visible(visible, || platform::hold(window?));
    }
}

pub(super) use platform::Hold;

#[cfg(target_os = "linux")]
mod platform {
    use std::sync::mpsc;

    use wayland_client::backend::{Backend, ObjectId};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::{wl_registry::WlRegistry, wl_surface::WlSurface};
    use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
    use wayland_protocols::wp::idle_inhibit::zv1::client::{
        zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1 as Manager,
        zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1 as Inhibitor,
    };
    use winit::raw_window_handle::{
        HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle,
        WaylandWindowHandle,
    };
    use winit::window::Window;
    use x11rb::protocol::screensaver::ConnectionExt;
    use x11rb::rust_connection::RustConnection;

    /// Must go before the window and the event loop do.
    #[allow(dead_code)] // Held for their Drop.
    pub enum Hold {
        Wayland(WaylandHold),
        X11(Option<RustConnection>, ScreenSaverHold),
        Bus(ScreenSaverHold),
    }

    pub fn hold(window: &Window) -> Option<Hold> {
        let display = window.display_handle().ok()?.as_raw();
        let surface = window.window_handle().ok()?.as_raw();
        Some(match (display, surface) {
            (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w)) => {
                // SAFETY: both handles come from the live window, and the hold is dropped before it.
                match unsafe { WaylandHold::new(d, w) } {
                    Ok(hold) => Hold::Wayland(hold),
                    Err(e) => {
                        tracing::info!("keep awake: no Wayland idle inhibitor ({e})");
                        Hold::Bus(ScreenSaverHold::new())
                    }
                }
            }
            _ => {
                let suspended = suspend_x11_screensaver()
                    .inspect_err(|e| tracing::warn!("keep awake: X11 screensaver: {e}"));
                Hold::X11(suspended.ok(), ScreenSaverHold::new())
            }
        })
    }

    /// Suspends the X server's screensaver and display power-off for as long as the connection lives.
    fn suspend_x11_screensaver() -> Result<RustConnection, Box<dyn std::error::Error>> {
        // $DISPLAY, as winit does.
        let (conn, _) = x11rb::connect(None)?;
        conn.screensaver_query_version(1, 1)?.reply()?;
        conn.screensaver_suspend(1)?.check()?;
        Ok(conn)
    }

    #[zbus::proxy(
        interface = "org.freedesktop.ScreenSaver",
        default_service = "org.freedesktop.ScreenSaver",
        default_path = "/org/freedesktop/ScreenSaver",
        gen_async = false,
        blocking_name = "ScreenSaver"
    )]
    trait ScreenSaver {
        fn inhibit(&self, application: &str, reason: &str) -> zbus::Result<u32>;
        fn un_inhibit(&self, cookie: u32) -> zbus::Result<()>;
    }

    /// The desktop's own idle lock, held off over the session bus. On a thread of its own, as the bus may be slow
    /// to answer; it ends when this is dropped.
    pub struct ScreenSaverHold(#[allow(dead_code)] mpsc::Sender<()>);

    impl ScreenSaverHold {
        fn new() -> Self {
            let (keep, dropped) = mpsc::channel::<()>();
            let held = move || -> zbus::Result<()> {
                let bus = zbus::blocking::Connection::session()?;
                let screensaver = ScreenSaver::new(&bus)?;
                let cookie = screensaver.inhibit("lumen", "A Stream shows")?;
                let _ = dropped.recv();
                screensaver.un_inhibit(cookie)
            };
            let thread = std::thread::Builder::new().name("lumen-awake".into());
            let started = thread.spawn(move || {
                if let Err(e) = held() {
                    tracing::info!("keep awake: org.freedesktop.ScreenSaver: {e}");
                }
            });
            if let Err(e) = started {
                tracing::warn!("keep awake: {e}");
            }
            Self(keep)
        }
    }

    struct State;

    impl Dispatch<WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: <WlRegistry as Proxy>::Event,
            _: &GlobalListContents,
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
    delegate_noop!(State: Manager);
    delegate_noop!(State: Inhibitor);

    /// An idle inhibitor on the window's surface, over winit's own connection (only there does the surface exist).
    pub struct WaylandHold {
        conn: Connection,
        _queue: EventQueue<State>,
        manager: Manager,
        inhibitor: Inhibitor,
    }

    impl WaylandHold {
        /// # Safety
        ///
        /// Both handles must be live and stay so until this is dropped.
        unsafe fn new(
            display: WaylandDisplayHandle,
            window: WaylandWindowHandle,
        ) -> Result<Self, Box<dyn std::error::Error>> {
            // SAFETY: the caller keeps the display alive.
            let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
            let conn = Connection::from_backend(backend);
            let (globals, queue) = registry_queue_init::<State>(&conn)?;
            let qh = queue.handle();
            let manager = globals.bind::<Manager, _, _>(&qh, 1..=1, ())?;
            // SAFETY: the pointer is the window's live wl_surface.
            let id = unsafe {
                ObjectId::from_ptr(WlSurface::interface(), window.surface.as_ptr().cast())
            }?;
            let surface = WlSurface::from_id(&conn, id)?;
            let inhibitor = manager.create_inhibitor(&surface, &qh, ());
            conn.flush()?;
            Ok(Self {
                conn,
                _queue: queue,
                manager,
                inhibitor,
            })
        }
    }

    impl Drop for WaylandHold {
        fn drop(&mut self) {
            self.inhibitor.destroy();
            self.manager.destroy();
            let _ = self.conn.flush();
        }
    }
}

#[cfg(windows)]
mod platform {
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    use winit::window::Window;

    /// The state belongs to the thread that set it: the event loop's, which also drops this.
    pub struct Hold;

    pub fn hold(_window: &Window) -> Option<Hold> {
        // SAFETY: a plain call with valid flags.
        let before = unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
        };
        if before == 0 {
            tracing::warn!("keep awake: SetThreadExecutionState failed");
            return None;
        }
        Some(Hold)
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            // SAFETY: as in `hold`.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CStr, c_char, c_void};

    use winit::window::Window;

    type CFStringRef = *const c_void;

    const UTF8: u32 = 0x0800_0100;
    const ASSERTION_LEVEL_ON: u32 = 255;

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(
            allocator: *const c_void,
            text: *const c_char,
            encoding: u32,
        ) -> CFStringRef;
        fn CFRelease(object: *const c_void);
    }

    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMAssertionCreateWithName(
            kind: CFStringRef,
            level: u32,
            name: CFStringRef,
            id: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }

    /// A power assertion: the display does not sleep of idleness, so no screensaver or lock follows.
    pub struct Hold(u32);

    pub fn hold(_window: &Window) -> Option<Hold> {
        let string = |s: &CStr| {
            // SAFETY: `s` is a C string that outlives the call, which copies it.
            unsafe { CFStringCreateWithCString(std::ptr::null(), s.as_ptr(), UTF8) }
        };
        let kind = string(c"PreventUserIdleDisplaySleep");
        let name = string(c"lumen: a Stream shows");
        if kind.is_null() || name.is_null() {
            return None;
        }
        let mut id = 0;
        // SAFETY: two live CFStrings, released after the call, and a writable id.
        let result = unsafe {
            let result = IOPMAssertionCreateWithName(kind, ASSERTION_LEVEL_ON, name, &mut id);
            CFRelease(kind);
            CFRelease(name);
            result
        };
        if result != 0 {
            tracing::warn!("keep awake: IOPMAssertionCreateWithName returned {result:#x}");
            return None;
        }
        Some(Hold(id))
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            // SAFETY: the id of an assertion `hold` made, released once.
            unsafe { IOPMAssertionRelease(self.0) };
        }
    }
}

#[cfg(target_os = "ios")]
mod platform {
    use objc2::MainThreadMarker;
    use objc2_ui_kit::UIApplication;
    use winit::window::Window;

    pub struct Hold(MainThreadMarker);

    pub fn hold(_window: &Window) -> Option<Hold> {
        // winit runs the app on the main thread.
        let main = MainThreadMarker::new()?;
        UIApplication::sharedApplication(main).setIdleTimerDisabled(true);
        Some(Hold(main))
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            UIApplication::sharedApplication(self.0).setIdleTimerDisabled(false);
        }
    }
}

#[cfg(target_os = "android")]
mod platform {
    use winit::window::Window;

    use crate::shell::game_activity::keep_screen_on;

    /// The flag is on the activity's window, so it outlives the native window a trip to the back takes away.
    pub struct Hold;

    pub fn hold(_window: &Window) -> Option<Hold> {
        keep_screen_on(true);
        Some(Hold)
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            keep_screen_on(false);
        }
    }
}
