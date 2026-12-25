//! X11: the relative mouse moves during Input grab, read on an X connection of lumen's own.
//!
//! On X11 winit confines the pointer with a core pointer grab (`owner_events` on) and reads raw motion
//! (`DeviceEvent::MouseMotion`) through an XInput2 selection on the root window. The X server then sends that
//! client every raw motion event twice, once through the grab and once through the root selection, with the
//! same time and values, and winit passes both on: the Host would get every move doubled (B34). winit hands
//! out no event time, so lumen cannot tell a copy from a real second move of the same size.
//!
//! A client that does not hold the grab gets each raw event once. So while the pointer is grabbed, lumen opens
//! a second connection, selects raw motion on the root there, and reads it on a thread of its own; the shell
//! then ignores winit's `MouseMotion`. On other platforms, or when the connection cannot be made,
//! [`RawMotion::start`] gives `None` and winit's motion is used as before.

/// What carries whole pixels of motion over to the shell (an event-loop proxy).
pub type MotionSink = Box<dyn Fn(i32, i32) + Send + 'static>;

/// The x and y delta of one XInput2 raw event, each rounded to whole pixels as the shell rounds winit's:
/// `mask` says which valuators the event has, and `values` holds theirs, in order. Valuator 0 is x and 1 is y
/// (as winit reads them); the rest are scroll axes and the like.
#[cfg(any(target_os = "linux", test))]
pub fn raw_delta(mask: &[u8], values: &[f64]) -> (i32, i32) {
    let mut delta = (0, 0);
    let mut next = values.iter();
    for bit in 0..mask.len() * 8 {
        if mask[bit / 8] & (1 << (bit % 8)) == 0 {
            continue;
        }
        let Some(&v) = next.next() else {
            break;
        };
        match bit {
            0 => delta.0 = v.round() as i32,
            1 => delta.1 = v.round() as i32,
            _ => break,
        }
    }
    delta
}

#[cfg(target_os = "linux")]
pub use linux::RawMotion;

#[cfg(not(target_os = "linux"))]
pub use other::RawMotion;

#[cfg(not(target_os = "linux"))]
mod other {
    use super::MotionSink;

    /// Elsewhere winit's own relative motion comes once: nothing to replace.
    pub struct RawMotion;

    impl RawMotion {
        pub fn start(_window: &winit::window::Window, _sink: MotionSink) -> Option<Self> {
            None
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::{c_int, c_void};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread::JoinHandle;

    use x11_dl::xinput2;
    use x11_dl::xlib;

    use super::{MotionSink, raw_delta};

    /// How long the reader waits for X events before it looks at its stop flag again: also the longest
    /// that ending Input grab waits for the thread.
    const POLL_MS: c_int = 10;

    /// The reader thread; dropping it stops the thread and closes its connection.
    pub struct RawMotion {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    /// The reader's own connection, used by its thread alone.
    struct Conn {
        xlib: xlib::Xlib,
        display: *mut xlib::Display,
        opcode: c_int,
    }

    // SAFETY: the display is opened for the reader alone and only its thread uses it after `start`.
    unsafe impl Send for Conn {}

    impl RawMotion {
        /// Starts reading raw motion when the window is an X11 one; `None` elsewhere or when it fails
        /// (logged), and then winit's motion stays in use.
        pub fn start(window: &winit::window::Window, sink: MotionSink) -> Option<Self> {
            use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
            match window.display_handle().map(|h| h.as_raw()) {
                Ok(RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_)) => {}
                _ => return None,
            }
            let conn = match Conn::open() {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!(
                        "X11 raw mouse motion: {e}; using winit's (moves may come twice)"
                    );
                    return None;
                }
            };
            let stop = Arc::new(AtomicBool::new(false));
            let flag = stop.clone();
            let thread = std::thread::Builder::new()
                .name("x11-raw-motion".into())
                .spawn(move || conn.run(&flag, sink))
                .map_err(|e| tracing::warn!("X11 raw mouse motion: no thread: {e}"))
                .ok()?;
            Some(Self {
                stop,
                thread: Some(thread),
            })
        }
    }

    impl Drop for RawMotion {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    impl Conn {
        /// Opens the display winit uses (`DISPLAY`) and selects raw motion of the master pointers on its root.
        fn open() -> Result<Self, String> {
            let xlib = xlib::Xlib::open().map_err(|e| e.to_string())?;
            let xi = xinput2::XInput2::open().map_err(|e| e.to_string())?;
            // SAFETY: plain Xlib calls on a display this function opened; it is closed on every error path.
            unsafe {
                let display = (xlib.XOpenDisplay)(std::ptr::null());
                if display.is_null() {
                    return Err("the X display could not be opened".into());
                }
                let fail = |why: &str| {
                    (xlib.XCloseDisplay)(display);
                    Err(why.to_string())
                };
                let (mut opcode, mut event, mut error) = (0, 0, 0);
                let name = c"XInputExtension";
                if (xlib.XQueryExtension)(
                    display,
                    name.as_ptr(),
                    &mut opcode,
                    &mut event,
                    &mut error,
                ) == 0
                {
                    return fail("the X server has no XInput extension");
                }
                // Asking for 2.1 or later matters: an XI 2.0 client gets no raw events while any client
                // holds a grab of the pointer.
                let (mut major, mut minor) = (2, 3);
                if (xi.XIQueryVersion)(display, &mut major, &mut minor) != xlib::Success as c_int
                    || (major, minor) < (2, 1)
                {
                    return fail("the X server has no XInput 2.1");
                }
                let mut mask = [0u8; 3];
                xinput2::XISetMask(&mut mask, xinput2::XI_RawMotion);
                let mut select = xinput2::XIEventMask {
                    deviceid: xinput2::XIAllMasterDevices,
                    mask_len: mask.len() as c_int,
                    mask: mask.as_mut_ptr(),
                };
                let root = (xlib.XDefaultRootWindow)(display);
                (xi.XISelectEvents)(display, root, &mut select, 1);
                // The selection must be in place before the grab starts, so no move is lost.
                (xlib.XSync)(display, xlib::False);
                Ok(Self {
                    xlib,
                    display,
                    opcode,
                })
            }
        }

        /// Reads raw motion until `stop` is set, giving the sum of each batch of moves to `sink`.
        fn run(self, stop: &AtomicBool, sink: MotionSink) {
            // SAFETY: the display is this thread's alone (see `Send for Conn`), closed once at the end.
            unsafe {
                let fd = (self.xlib.XConnectionNumber)(self.display);
                while !stop.load(Ordering::Relaxed) {
                    let (mut dx, mut dy) = (0, 0);
                    while (self.xlib.XPending)(self.display) > 0 {
                        let mut event = xlib::XEvent { pad: [0; 24] };
                        (self.xlib.XNextEvent)(self.display, &mut event);
                        let (x, y) = self.raw_motion(&mut event);
                        dx += x;
                        dy += y;
                    }
                    if (dx, dy) != (0, 0) {
                        sink(dx, dy);
                    }
                    let mut pfd = libc::pollfd {
                        fd,
                        events: libc::POLLIN,
                        revents: 0,
                    };
                    libc::poll(&mut pfd, 1, POLL_MS);
                }
                (self.xlib.XCloseDisplay)(self.display);
            }
        }

        /// The delta of `event` when it is an XInput2 raw motion event, else nothing.
        ///
        /// # Safety
        ///
        /// `event` was just read from this connection.
        unsafe fn raw_motion(&self, event: &mut xlib::XEvent) -> (i32, i32) {
            // SAFETY: the caller's; the cookie's data is read only between XGetEventData and XFreeEventData.
            unsafe {
                if event.get_type() != xlib::GenericEvent {
                    return (0, 0);
                }
                let cookie: *mut xlib::XGenericEventCookie = &mut event.generic_event_cookie;
                if (*cookie).extension != self.opcode
                    || (self.xlib.XGetEventData)(self.display, cookie) == 0
                {
                    return (0, 0);
                }
                let mut delta = (0, 0);
                if (*cookie).evtype == xinput2::XI_RawMotion {
                    let raw = &*((*cookie).data as *const c_void as *const xinput2::XIRawEvent);
                    let mask_len = raw.valuators.mask_len.max(0) as usize;
                    let mask = std::slice::from_raw_parts(raw.valuators.mask, mask_len);
                    let count = mask.iter().map(|b| b.count_ones() as usize).sum();
                    let values = std::slice::from_raw_parts(raw.raw_values, count);
                    delta = raw_delta(mask, values);
                }
                (self.xlib.XFreeEventData)(self.display, cookie);
                delta
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_delta_reads_x_and_y() {
        assert_eq!(raw_delta(&[0b11], &[10.0, -30.0]), (10, -30));
    }

    #[test]
    fn raw_delta_with_only_y() {
        assert_eq!(raw_delta(&[0b10], &[-10.0]), (0, -10));
    }

    #[test]
    fn raw_delta_rounds_as_winit_motion_was() {
        assert_eq!(raw_delta(&[0b11], &[0.4, -1.6]), (0, -2));
    }

    #[test]
    fn raw_delta_skips_scroll_axes() {
        // x, then a scroll valuator (bit 3): the scroll value is not taken for y.
        assert_eq!(raw_delta(&[0b1001], &[4.0, 120.0]), (4, 0));
        assert_eq!(raw_delta(&[0b1000], &[120.0]), (0, 0));
    }

    #[test]
    fn raw_delta_with_fewer_values_than_bits() {
        assert_eq!(raw_delta(&[0b11], &[5.0]), (5, 0));
        assert_eq!(raw_delta(&[], &[]), (0, 0));
    }
}
