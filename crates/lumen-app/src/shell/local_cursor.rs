//! The local cursor over a Stream. The Host draws its own pointer into the picture, so the local cursor hides there,
//! or the person sees two. It shows over black bars (the Host's, inside the Stream, where its pointer cannot go, and
//! the window's own around it), over lumen's overlays, and whenever no live Stream is under it.
//!
//! This is the only place that hides or shows the cursor. egui-winit does so too when egui's cursor icon changes, so
//! [`LocalCursor::drawn`] looks at the icon and [`LocalCursor::follow`] then asks again.

use std::time::{Duration, Instant};

use lumen_decode::CpuFrame;
use lumen_render::Placement;
use winit::event::WindowEvent;

use super::{LumenApp, Screen, Streaming};
use crate::black_bars::BlackBars;

/// How often the picture is looked at for the Host's black bars: a dark 4K picture takes a while to look through.
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// How many looks in a row must allow wider black bars before they are believed: two seconds of them.
const GROW_AFTER: u32 = 20;

/// Where the pointer is, what lumen drew over the picture, and what the window was last asked for.
#[derive(Debug, Default)]
pub struct LocalCursor {
    /// The pointer in the window, in pixels; `None` outside it.
    pointer: Option<(f64, f64)>,
    /// lumen's overlays in the last frame, in pixels.
    overlays: Vec<egui::Rect>,
    /// The Host's black bars in the Stream of `generation`, last looked for at `looked`.
    bars: BlackBars,
    generation: u64,
    looked: Option<Instant>,
    /// egui's cursor icon in the last frame.
    icon: egui::CursorIcon,
    /// The visibility last asked of the window; `None` when egui may have changed it since.
    asked: Option<bool>,
}

impl LocalCursor {
    /// Follows the pointer; other events change nothing.
    pub fn window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::CursorMoved { position, .. } => self.pointer = Some((position.x, position.y)),
            WindowEvent::CursorLeft { .. } => self.pointer = None,
            _ => {}
        }
    }

    /// A picture of the Stream of this `generation` came: looks for the Host's black bars in it, if it is time.
    pub fn see_frame(&mut self, generation: u64, frame: &CpuFrame, now: Instant) {
        if generation != self.generation {
            self.generation = generation;
            self.bars = BlackBars::default();
            self.looked = None;
        }
        if self.looked.is_none_or(|t| now.duration_since(t) >= LOOK_EVERY) {
            self.looked = Some(now);
            self.bars.see_some(frame, GROW_AFTER);
        }
    }

    /// A frame was drawn with `ctx`, and egui-winit was given its cursor `icon`.
    pub fn drawn(&mut self, ctx: &egui::Context, icon: egui::CursorIcon) {
        if icon != self.icon {
            self.icon = icon;
            self.asked = None;
        }
        let ppp = ctx.pixels_per_point();
        self.overlays = ctx.memory(|m| {
            let layers = m.areas().visible_layer_ids();
            let overlays = layers.iter().filter(|l| l.order == egui::Order::Foreground);
            overlays.filter_map(|l| m.area_rect(l.id)).map(|r| r * ppp).collect()
        });
    }

    /// Whether to show (`true`) or hide the cursor now; `None` when the window has it so already. `picture` is where
    /// the picture of a live Stream is in the window, `None` when there is none. A `locked` pointer never shows.
    pub fn follow(&mut self, locked: bool, picture: Option<&Placement>) -> Option<bool> {
        let hidden = locked || picture.is_some_and(|p| self.over_picture(p));
        let visible = !hidden;
        (self.asked.replace(visible) != Some(visible)).then_some(visible)
    }

    /// The pointer is over the Host's desktop in the picture, with none of lumen's overlays between them.
    fn over_picture(&self, p: &Placement) -> bool {
        let Some((x, y)) = self.pointer else {
            return false;
        };
        let (bar_x, bar_y) = self.bars.share();
        // The bars as the picture is turned.
        let (bar_x, bar_y) = if p.rotation.is_quarter() { (bar_y, bar_x) } else { (bar_x, bar_y) };
        // Along one axis: `start` and `size` of the picture in the window, `from` and `part` of it that shows there.
        let inside = |at: f64, start: u32, size: u32, from: f32, part: f32, bar: f64| {
            let along = (at - f64::from(start)) / f64::from(size.max(1));
            let in_picture = f64::from(from) + along * f64::from(part);
            (0.0..1.0).contains(&along) && in_picture >= bar && in_picture < 1.0 - bar
        };
        let at = egui::pos2(x as f32, y as f32);
        inside(x, p.x, p.width, p.crop.x, p.crop.width, bar_x)
            && inside(y, p.y, p.height, p.crop.y, p.crop.height, bar_y)
            && !self.overlays.iter().any(|r| r.contains(at))
    }
}

impl Streaming {
    /// The picture is the Host's desktop as it is now: not one that stands still while the Stream is set up, starts
    /// again or ends.
    fn live(&self) -> bool {
        let picture_back = self.notice.as_ref().is_none_or(|n| n.until().is_some());
        self.started && self.session.is_some() && self.restart_at.is_none() && self.leaving.is_none() && picture_back
    }
}

impl LumenApp {
    /// Hides or shows the local cursor as it should be now. Called once the window's events are handled, so
    /// whatever changed (the pointer, an overlay, Input grab, the Stream) is in.
    pub(super) fn follow_local_cursor(&mut self) {
        let Some(w) = &self.win else {
            return;
        };
        let picture = match &self.screen {
            // While `connect` is there, the Host list is still over the picture. In the Phone layout the mouse of the
            // UI lab is a finger, and phones have no cursor to hide.
            Screen::Stream(s) if s.live() && self.connect.is_none() && !super::phone_layout() => {
                w.gpu.presenter.placement(w.gpu.size())
            }
            _ => None,
        };
        if let Some(visible) = self.local_cursor.follow(self.grab_mouse.locked(), picture.as_ref()) {
            w.window.set_cursor_visible(visible);
        }
    }
}
