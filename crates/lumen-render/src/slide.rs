//! Picture slide: the picture moved, never resized, into the part of the window left above a phone's soft
//! keyboard.

use crate::placement::{Placement, Zoom};

/// How the picture is slid from its place in the full window ([`Zoom::rect`]) into the top `area` pixels of
/// the window, below what lies over the window's top and beside what lies over its sides ([`Placement::clear`]).
/// It keeps its size: larger than that part it always covers it, and smaller it is centred there.
/// [`Slide::NONE`] (the default) leaves it where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    /// The height of the visible area, in pixels from the top of the window; it is as wide as the window's clear
    /// columns.
    pub area: u32,
    /// The point of the picture (fractions of its on-screen width and height) to show in the middle of the
    /// area, as far as the picture's edges allow.
    pub centre: (f64, f64),
    /// How much of the way the picture has gone: 0 is its place in the full window, 1 its place in the area.
    pub share: f64,
}

impl Default for Slide {
    fn default() -> Self {
        Slide::NONE
    }
}

impl Slide {
    /// The picture stays at its place in the full window.
    pub const NONE: Slide = Slide {
        area: 0,
        centre: (0.5, 0.5),
        share: 0.0,
    };

    pub fn is_none(self) -> bool {
        self.share <= 0.0
    }

    /// The rows (first, end) of the `window` the picture, placed by its `fit`, is slid into: the area below what lies
    /// over the window's top.
    pub fn rows(self, fit: &Placement, window: (u32, u32)) -> (f64, f64) {
        let end = f64::from(self.area.clamp(1, window.1.max(1)));
        let (top, _) = fit.clear_rows(window);
        (if top < end { top } else { 0.0 }, end)
    }

    /// The picture's rectangle (x, y, width, height) in window pixels, zoomed by `zoom` over its `fit` in
    /// `window` and slid.
    pub fn rect(self, zoom: Zoom, fit: &Placement, window: (u32, u32)) -> (f64, f64, f64, f64) {
        let (x, y, w, h) = zoom.rect(fit, window);
        if self.is_none() {
            return (x, y, w, h);
        }
        let (across, rows) = (fit.clear_columns(window), self.rows(fit, window));
        let held = |size: f64, (lo, hi): (f64, f64), centre: f64| {
            ((lo + hi) / 2.0 - centre * size).clamp(hi - size, lo)
        };
        // The area is as wide as the clear columns: a picture that fits across them is in place already.
        let to_x = if w <= across.1 - across.0 { x } else { held(w, across, self.centre.0) };
        let to_y = if h <= rows.1 - rows.0 {
            (rows.0 + rows.1 - h) / 2.0
        } else {
            held(h, rows, self.centre.1)
        };
        let share = self.share.min(1.0);
        (
            x + (to_x - x) * share,
            y + (to_y - y) * share,
            w,
            h,
        )
    }

    /// The same slide with the picture of this `fit`, zoomed to `size` pixels, placed so that its point `at`
    /// (fractions of it) is at `point` (window pixels) once wholly slid, as far as its edges allow.
    pub fn anchored(
        self,
        fit: &Placement,
        size: (f64, f64),
        window: (u32, u32),
        at: (f64, f64),
        point: (f64, f64),
    ) -> Slide {
        let (across, rows) = (fit.clear_columns(window), self.rows(fit, window));
        let axis = |size: f64, (lo, hi): (f64, f64), at: f64, point: f64| {
            if size <= hi - lo {
                return 0.5;
            }
            // Held to where the edges stop the picture, so a move past one is not stored up.
            let edge = (hi - lo) / 2.0 / size;
            (((lo + hi) / 2.0 - point) / size + at).clamp(edge, 1.0 - edge)
        };
        Slide {
            centre: (
                axis(size.0, across, at.0, point.0),
                axis(size.1, rows, at.1, point.1),
            ),
            ..self
        }
    }

    /// The placement of the zoomed and slid picture: the part of the window it covers, and the part of the
    /// picture shown there.
    pub fn apply(self, zoom: Zoom, fit: Placement, window: (u32, u32)) -> Placement {
        if self.is_none() || fit.width == 0 || fit.height == 0 {
            return zoom.apply(fit, window);
        }
        let (mut x, mut y, w, h) = self.rect(zoom, &fit, window);
        if zoom.is_fit() {
            // On whole pixels, so a picture drawn 1:1 stays sharp.
            (x, y) = (x.round(), y.round());
        }
        fit.shown_at((x, y, w, h), window)
    }
}
