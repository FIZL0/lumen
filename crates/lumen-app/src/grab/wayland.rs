//! Wayland: the keyboard-shortcuts-inhibit protocol (`zwp_keyboard_shortcuts_inhibit_manager_v1`).
//!
//! While an inhibitor exists for the window's surface and the seat, the compositor sends every key to the
//! window, its own shortcuts (Super, Alt+Tab) included. The compositor may ask the person first (GNOME
//! does) and may let a special combo through anyway. The objects live on an event queue of their own over
//! winit's Wayland connection, so winit's own queue is left alone.
//!
//! Relative mouse motion while grabbed comes from pointer constraints and relative-pointer, which winit's
//! `set_cursor_grab(CursorGrabMode::Locked)` asks for; the shell does that part.

use std::ffi::c_void;
use std::ptr::NonNull;

use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat::WlSeat, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1 as Manager,
    zwp_keyboard_shortcuts_inhibitor_v1::{self, ZwpKeyboardShortcutsInhibitorV1 as Inhibitor},
};

use super::{GrabBackend, GrabError};

/// What the queue's events tell.
#[derive(Debug, Default)]
struct State {
    /// The compositor says the inhibitor is in force.
    active: bool,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &WlSeat,
        _: <WlSeat as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<Manager, ()> for State {
    fn event(
        _: &mut Self,
        _: &Manager,
        _: <Manager as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<Inhibitor, ()> for State {
    fn event(
        state: &mut Self,
        _: &Inhibitor,
        event: zwp_keyboard_shortcuts_inhibitor_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Active => state.active = true,
            zwp_keyboard_shortcuts_inhibitor_v1::Event::Inactive => state.active = false,
            _ => {}
        }
    }
}

/// The Wayland backend.
pub struct WaylandGrab {
    conn: Connection,
    queue: EventQueue<State>,
    state: State,
    surface: WlSurface,
    seat: Option<WlSeat>,
    manager: Option<Manager>,
    inhibitor: Option<Inhibitor>,
}

impl WaylandGrab {
    /// A backend over winit's `wl_display` and the window's `wl_surface`.
    ///
    /// # Safety
    ///
    /// Both pointers must be live and stay live for as long as the backend: drop it before the window and
    /// the event loop.
    pub unsafe fn new(display: NonNull<c_void>, surface: NonNull<c_void>) -> Result<Self, String> {
        // SAFETY: the caller keeps the display alive for the backend's life.
        let backend = unsafe { Backend::from_foreign_display(display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<State>(&conn).map_err(|e| e.to_string())?;
        let qh = queue.handle();
        let manager = globals.bind::<Manager, _, _>(&qh, 1..=1, ()).ok();
        let seat = globals.bind::<WlSeat, _, _>(&qh, 1..=1, ()).ok();
        // SAFETY: the pointer is the window's live wl_surface.
        let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.as_ptr().cast()) }
            .map_err(|e| format!("wl_surface: {e:?}"))?;
        let surface = WlSurface::from_id(&conn, id).map_err(|e| format!("wl_surface: {e:?}"))?;
        Ok(Self {
            conn,
            queue,
            state: State::default(),
            surface,
            seat,
            manager,
            inhibitor: None,
        })
    }

    /// True when the compositor said the inhibitor is in force (it may still be asking the person).
    pub fn compositor_active(&self) -> bool {
        self.state.active
    }
}

impl GrabBackend for WaylandGrab {
    fn name(&self) -> &'static str {
        "wayland"
    }

    fn grab(&mut self) -> Result<(), GrabError> {
        let Some(manager) = &self.manager else {
            return Err(GrabError::Unsupported(
                "the compositor has no keyboard-shortcuts-inhibit".into(),
            ));
        };
        let Some(seat) = &self.seat else {
            return Err(GrabError::Failed("no Wayland seat".into()));
        };
        let qh = self.queue.handle();
        self.inhibitor = Some(manager.inhibit_shortcuts(&self.surface, seat, &qh, ()));
        self.queue
            .roundtrip(&mut self.state)
            .map_err(|e| GrabError::Failed(format!("Wayland roundtrip: {e}")))?;
        if !self.state.active {
            // GNOME asks the person first; the inhibitor turns active once they allow it.
            tracing::info!("system-key grab: the compositor has not turned shortcuts off yet");
        }
        Ok(())
    }

    fn release(&mut self) {
        if let Some(inhibitor) = self.inhibitor.take() {
            inhibitor.destroy();
        }
        self.state.active = false;
        let _ = self.conn.flush();
    }
}

impl Drop for WaylandGrab {
    fn drop(&mut self) {
        self.release();
        if let Some(manager) = self.manager.take() {
            manager.destroy();
        }
        if let Some(seat) = self.seat.take()
            && seat.version() >= 5
        {
            seat.release();
        }
        let _ = self.conn.flush();
    }
}
