//! The black bars a Host puts around its desktop when the Stream has another shape. The protocol does not tell of
//! them, so they are read from the picture: a Host centres its desktop, so the bars are black, equally wide, and on
//! two opposite sides only.
//!
//! A desktop that is black at its own edges looks the same. So the bars found are the widest the pictures so far
//! allow, and they shrink for good once anything (a window, the pointer) shows in them.

use lumen_decode::CpuFrame;

/// How much lighter than black (8-bit luma) a pixel of a bar may be, for what the encoder does to it.
const BLACK_PLAY: u16 = 10;
/// A bar this narrow (pixels) is none.
const MIN_BAR: u32 = 4;
/// Every how many pixels along a bar are looked at: far fewer than the pointer is large.
const ALONG: usize = 4;

/// Reads the black bars from the pictures of one Stream.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlackBars {
    size: (u32, u32),
    /// The widest bars (left and right, top and bottom) the pictures so far allow; `None` before one that is not
    /// all black.
    widest: Option<(u32, u32)>,
}

impl BlackBars {
    /// Looks at the next picture. One of another size starts over.
    pub fn see(&mut self, frame: &CpuFrame) {
        let (w, h) = (frame.format.width, frame.format.height);
        if self.size != (w, h) {
            *self = BlackBars { size: (w, h), widest: None };
        }
        let whole = (w / 2, h / 2);
        let (mut x_bar, mut y_bar) = self.widest.unwrap_or(whole);
        if x_bar <= MIN_BAR && y_bar <= MIN_BAR {
            return;
        }
        let black = if frame.format.full_range { 0 } else { 16 };
        let limit = (black + BLACK_PLAY) << frame.format.bit_depth.saturating_sub(8);
        let light = |x: u32, y: u32| frame.sample(0, x, y) > limit;
        for y in (0..h).step_by(ALONG) {
            if let Some(x) = (0..x_bar).find(|&x| light(x, y) || light(w - 1 - x, y)) {
                x_bar = x;
            }
        }
        if let Some(y) = (0..y_bar).find(|&y| {
            (0..w).step_by(ALONG).any(|x| light(x, y) || light(x, h - 1 - y))
        }) {
            y_bar = y;
        }
        if (x_bar, y_bar) != whole {
            self.widest = Some((x_bar, y_bar));
        }
    }

    /// The bar on each side, as fractions of the Stream's width (left and right) and height (top and bottom).
    /// Black on all four sides is no Host's bars.
    pub fn share(&self) -> (f64, f64) {
        let part = |bar: u32, of: u32| f64::from(bar) / f64::from(of.max(1));
        match self.widest {
            Some((x, y)) if x > MIN_BAR && y <= MIN_BAR => (part(x, self.size.0), 0.0),
            Some((x, y)) if y > MIN_BAR && x <= MIN_BAR => (0.0, part(y, self.size.1)),
            _ => (0.0, 0.0),
        }
    }
}
