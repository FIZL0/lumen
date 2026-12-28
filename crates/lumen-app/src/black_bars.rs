//! The black bars a Host puts around its desktop when the Stream has another shape. The protocol does not tell of
//! them, so they are read from the picture: a Host centres its desktop, so the bars are black, equally wide, and on
//! two opposite sides only.
//!
//! A desktop that is black at its own edges looks the same. So the bars found are the widest the pictures so far
//! allow: they shrink at once when anything (a window, the pointer) shows in them, and grow only after
//! [`GROW_AFTER`] pictures that all allow it (the Host's desktop took another shape).
//!
//! When the Stream starts again at another size (the phone turned), the bars so far tell the desktop's shape, and so
//! how wide its bars are now. They are taken where the first picture allows them: one picture alone may be dark at its
//! edges, or all black.

use lumen_decode::CpuFrame;

/// How much lighter than black (8-bit luma) a pixel of a bar may be, for what the encoder does to it.
const BLACK_PLAY: u16 = 10;
/// A bar this narrow (pixels) is none.
const MIN_BAR: u32 = 4;
/// Every how many pixels along a bar are looked at: far fewer than the pointer is large.
const ALONG: usize = 4;
/// How many pictures in a row must allow wider bars before they are believed: a second or two.
const GROW_AFTER: u32 = 120;

/// Reads the black bars from the pictures of one Stream.
#[derive(Clone, Copy, Debug, Default)]
pub struct BlackBars {
    size: (u32, u32),
    /// The widest bars (left and right, top and bottom) the pictures so far allow; `None` before one that is not
    /// all black.
    widest: Option<(u32, u32)>,
    /// The same over the last `counted` pictures only.
    recent: Option<(u32, u32)>,
    counted: u32,
    /// The bars the desktop would have at this size if it kept the shape it had in the Stream before.
    expected: Option<(u32, u32)>,
}

impl BlackBars {
    /// The size of the pictures seen, (0, 0) before the first.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// The bars in a Stream of `size` around a desktop of the shape seen so far; `None` when none was seen.
    fn expected_at(&self, size: (u32, u32)) -> Option<(u32, u32)> {
        self.widest.or(self.expected)?;
        let (bar_x, bar_y) = self.share();
        let desktop = (
            (f64::from(self.size.0) * (1.0 - 2.0 * bar_x)).max(1.0),
            (f64::from(self.size.1) * (1.0 - 2.0 * bar_y)).max(1.0),
        );
        let (w, h) = (f64::from(size.0), f64::from(size.1));
        let scale = (w / desktop.0).min(h / desktop.1);
        let bar = |of: f64, desktop: f64| ((of - desktop * scale) / 2.0).round().max(0.0) as u32;
        Some((bar(w, desktop.0), bar(h, desktop.1)))
    }

    /// Looks at the next picture. One of another size starts over, but for the desktop's shape.
    pub fn see(&mut self, frame: &CpuFrame) {
        self.see_some(frame, GROW_AFTER);
    }

    /// [`Self::see`] for a caller that shows it only some of the pictures: wider bars are believed after `grow_after`
    /// of those.
    pub fn see_some(&mut self, frame: &CpuFrame, grow_after: u32) {
        let (w, h) = (frame.format.width, frame.format.height);
        if self.size != (w, h) {
            let expected = self.expected_at((w, h));
            *self = BlackBars { size: (w, h), expected, ..BlackBars::default() };
        }
        let whole = (w / 2, h / 2);
        let (mut x_bar, mut y_bar) = whole;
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
        if (x_bar, y_bar) == whole {
            return;
        }
        let narrower = |bars: Option<(u32, u32)>| {
            let (x, y) = bars.unwrap_or(whole);
            Some((x.min(x_bar), y.min(y_bar)))
        };
        // The first picture may only be dark where the bars seem wider than expected; narrower, the desktop took
        // another shape.
        let before = self.widest.or(self.expected.take().filter(|&(x, y)| {
            x <= x_bar + MIN_BAR && y <= y_bar + MIN_BAR
        }));
        self.widest = narrower(before);
        self.recent = narrower(self.recent);
        self.counted += 1;
        if self.counted >= grow_after {
            self.widest = self.recent.take();
            self.counted = 0;
        }
    }

    /// The bar on each side, as fractions of the Stream's width (left and right) and height (top and bottom).
    /// Black on all four sides is no Host's bars.
    pub fn share(&self) -> (f64, f64) {
        let part = |bar: u32, of: u32| f64::from(bar) / f64::from(of.max(1));
        match self.widest.or(self.expected) {
            Some((x, y)) if x > MIN_BAR && y <= MIN_BAR => (part(x, self.size.0), 0.0),
            Some((x, y)) if y > MIN_BAR && x <= MIN_BAR => (0.0, part(y, self.size.1)),
            _ => (0.0, 0.0),
        }
    }
}
