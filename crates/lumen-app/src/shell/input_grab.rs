//! Input grab: the system keys and, with the Relative mouse, the pointer and raw mouse motion on X11. A locked
//! cursor hides in [`super::local_cursor`].

use std::sync::Arc;

use winit::window::CursorGrabMode;

use super::{LumenApp, Screen, UserEvent, stream_focus, x11_motion};
use crate::grab::{self, SystemKeyGrab};

impl LumenApp {
    pub(super) fn set_grab(&mut self, on: bool) {
        self.grab_mouse.set_grab(on, self.config.settings.grab_mouse);
        let lock = self.grab_mouse.locked();
        if !lock {
            self.raw_motion = None;
        }
        if let Some(w) = &self.win {
            if lock {
                // Before the grab, so the reader's selection is in place for the first move.
                if self.raw_motion.is_none() {
                    let proxy = self.proxy.clone();
                    self.raw_motion = x11_motion::RawMotion::start(
                        &w.window,
                        Box::new(move |dx, dy| {
                            let _ = proxy.send_event(UserEvent::RawMotion(dx, dy));
                        }),
                    );
                }
                let grabbed = w
                    .window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| w.window.set_cursor_grab(CursorGrabMode::Confined));
                if let Err(e) = grabbed {
                    tracing::warn!("cursor grab: {e}");
                }
            } else {
                let _ = w.window.set_cursor_grab(CursorGrabMode::None);
            }
        }
        self.set_system_grab(on);
    }

    /// Turns Input grab on or off as the Input grab setting (Off, Fullscreen or Always) wants it for a window
    /// that is (or is about to be) `fullscreen`: at the start of a Stream and after the fullscreen Key combo.
    /// Off leaves it to the Key combo, which toggles it in between either way.
    pub(super) fn apply_grab_choice(&mut self, fullscreen: bool) {
        if super::phone_layout() {
            return;
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let (on, packets) = stream_focus::gained(
            &mut s.engine,
            &mut s.keyboard,
            self.config.settings.input_grab,
            fullscreen,
        );
        self.send(packets);
        let Some(on) = on else {
            return;
        };
        if self.grab_mouse.grabbed() != on {
            self.set_grab(on);
        }
    }

    /// Takes or gives back the system keys (Super, Alt+Tab, …); giving them back lifts every key still held.
    pub(super) fn set_system_grab(&mut self, on: bool) {
        if self.system_grab.is_none() && on {
            let Some(w) = &self.win else {
                return;
            };
            let proxy = self.proxy.clone();
            let waker: grab::Waker = Arc::new(move || {
                let _ = proxy.send_event(UserEvent::GrabKeys);
            });
            self.system_grab = Some(SystemKeyGrab::new(grab::platform_backend(&w.window, waker)));
        }
        let Some(g) = &mut self.system_grab else {
            return;
        };
        let ups = g.set_wanted(on);
        if let grab::GrabStatus::Failed(e) = g.status()
            && let Screen::Stream(s) = &mut self.screen
        {
            s.status = format!("System keys stay local ({e})");
        }
        for code in ups {
            self.stream_key(code, false);
        }
    }
}
