//! What the app does when the event loop has nothing left to do: timers, notices and the next wake-up.

use std::time::Instant;

use winit::event_loop::{ActiveEventLoop, ControlFlow};

use super::pacing::Pacer;
use super::stream_input::{TOUCH_AS_TRACKPAD, set_picture};
use super::{LumenApp, Screen, overlay, screen_time};
use crate::stats::StatusNotice;

impl LumenApp {
    pub(super) fn on_about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // iOS delivers this in its redraw phase too: a redraw asked for here would be dropped.
        self.redraw_later.begin();
        self.take_soft_keyboard(event_loop);
        let now = Instant::now();
        let fullscreen_retry = self.fullscreen_once_open(now);
        // A window that kept its new size long enough: set the Stream up again at that size.
        if let Some(size) = self.resize.poll(now)
            && matches!(self.screen, Screen::Stream(_))
        {
            self.follow_stream(size, format!("Resizing to {}x{}…", size.0, size.1));
        }
        let mut deadline = self.resize.deadline();
        if let Some(t) = fullscreen_retry {
            deadline = Some(deadline.map_or(t, |d| d.min(t)));
        }
        // A held redraw that no newer frame has replaced.
        if screen_time::retry_at().is_some_and(|t| t <= now) {
            self.draw_now(Pacer::ask);
        }
        // Still held, or held again: the screen can be later than it was thought to be.
        if let Some(t) = screen_time::retry_at() {
            deadline = Some(deadline.map_or(t, |d| d.min(t)));
        }
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s.prefix_since
        {
            let show_at = t + overlay::combo_sheet::HOLD;
            if show_at > now {
                deadline = Some(deadline.map_or(show_at, |d| d.min(show_at)));
            } else if !s.sheet_visible {
                self.redraw();
            }
        }
        // The one-time prefix hint: redraw when its time is up, so it goes.
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s.hint_until
        {
            if t > now {
                deadline = Some(deadline.map_or(t, |d| d.min(t)));
            } else {
                self.redraw();
            }
        }
        // The busy-restart, Portrait, new shape and refusal notices: redraw when their time is up, so they go.
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s
                .notice
                .as_ref()
                .and_then(StatusNotice::until)
                .or(s.portrait_notice.until())
                .or(s.shape_notice.until())
                .or(s.refused_notice.until())
        {
            if t > now {
                deadline = Some(deadline.map_or(t, |d| d.min(t)));
            } else {
                self.redraw();
            }
        }
        // A finger held still on the Stream: once it has been long enough, Trackpad mode starts a drag.
        if let Screen::Stream(s) = &mut self.screen {
            set_picture(&mut s.trackpad, self.win.as_ref());
            let placed = if s.started && (TOUCH_AS_TRACKPAD || super::phone_layout()) {
                s.trackpad.place_pointer()
            } else {
                None
            };
            let result = s.trackpad.tick(now);
            if let Some(at) = s.trackpad.deadline() {
                deadline = Some(deadline.map_or(at, |d| d.min(at)));
            }
            if result.zoomed {
                // A finger held back for a swipe from the left edge (the edge menu) went to the trackpad
                // now: its moves reached the Host and the zoom followed the pointer.
                let zoom = s.trackpad.zoom();
                if let Some(w) = &mut self.win {
                    w.gpu.presenter.zoom = zoom;
                }
                self.redraw();
            }
            self.send(placed.into_iter().chain(result.packets));
        }
        self.follow_local_cursor();
        event_loop.set_control_flow(match deadline {
            Some(d) => ControlFlow::WaitUntil(d),
            None => ControlFlow::Wait,
        });
        self.redraw_after_frame();
    }
}
