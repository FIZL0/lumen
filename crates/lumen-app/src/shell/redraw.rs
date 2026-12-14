//! Redraws asked for while a frame is drawn.
//!
//! winit 0.30 on iOS drops a `request_redraw` made while it delivers `RedrawRequested` or `AboutToWait`:
//! its queue of windows to redraw is thrown away at the end of that phase. With `ControlFlow::Wait` nothing
//! wakes the app after that, so a tapped button's action ran (Pair, Connect, Cancel) but the screen kept the
//! old frame, with the button still lit, until the next touch (B10).
//!
//! So a redraw asked for in that phase is kept here, and the shell asks for it again once the phase is over,
//! through an event (`UserEvent::Redraw`) that winit delivers in its event phase on every platform.

use std::cell::Cell;

/// Whether a frame (or `about_to_wait`) is running, and whether a redraw was asked for meanwhile.
#[derive(Debug, Default)]
pub struct RedrawLater {
    in_frame: Cell<bool>,
    wanted: Cell<bool>,
}

impl RedrawLater {
    /// A frame (`RedrawRequested`) or `about_to_wait` starts: redraws asked for from now on wait for [`end`].
    ///
    /// [`end`]: RedrawLater::end
    pub fn begin(&self) {
        self.in_frame.set(true);
    }

    /// A redraw is wanted. True: ask the window for it now. False: it is kept until [`end`].
    ///
    /// [`end`]: RedrawLater::end
    pub fn ask(&self) -> bool {
        if self.in_frame.get() {
            self.wanted.set(true);
            false
        } else {
            true
        }
    }

    /// The frame is over: true when a redraw was asked for during it (once; the flag is cleared).
    pub fn end(&self) -> bool {
        self.in_frame.set(false);
        self.wanted.replace(false)
    }
}
