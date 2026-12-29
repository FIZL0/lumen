//! Where the stream's picture goes in the window: 1:1, integer-scaled or fitted, letterboxed and
//! optionally rotated.

/// How the picture is turned on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Rotation {
    #[default]
    None,
    /// A quarter turn clockwise (the picture's left edge ends up at the top).
    Cw90,
    /// A half turn.
    Half,
    /// A quarter turn counter-clockwise.
    Ccw90,
}

impl Rotation {
    /// The rotation for portrait: a quarter turn clockwise when the `stream` picture is landscape and
    /// the `window` portrait, or the other way round; none when both have the same orientation.
    pub fn to_fit(stream: (u32, u32), window: (u32, u32)) -> Rotation {
        let landscape = |(w, h): (u32, u32)| w > h;
        let portrait = |(w, h): (u32, u32)| h > w;
        if (landscape(stream) && portrait(window)) || (portrait(stream) && landscape(window)) {
            Rotation::Cw90
        } else {
            Rotation::None
        }
    }

    /// True when width and height swap on screen.
    pub fn is_quarter(self) -> bool {
        matches!(self, Rotation::Cw90 | Rotation::Ccw90)
    }

    pub(crate) fn index(self) -> u32 {
        match self {
            Rotation::None => 0,
            Rotation::Cw90 => 1,
            Rotation::Half => 2,
            Rotation::Ccw90 => 3,
        }
    }
}

/// How the picture is scaled when it does not match the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScalingMode {
    /// Fit the window keeping the aspect ratio, smoothed (bilinear).
    #[default]
    Linear,
    /// Fit the window keeping the aspect ratio, with sharp (nearest-neighbour) pixels.
    Nearest,
    /// The largest whole-number scale that fits, nearest-neighbour; a picture larger than the window
    /// shrinks to fit, smoothed.
    Integer,
}

/// The sampling filter for the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Filter {
    Nearest,
    Linear,
}

/// The part of the picture drawn in a [`Placement`]'s rectangle, as fractions of the picture's width and
/// height as it shows on screen (after rotation): all of it unless the picture is zoomed in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Crop {
    /// The whole picture.
    pub const FULL: Crop = Crop {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };
}

impl Default for Crop {
    fn default() -> Self {
        Crop::FULL
    }
}

/// The part of a window that nothing lies over, in pixels: its columns from the left and its rows from the top,
/// each as (first, end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClearPart {
    pub columns: (u32, u32),
    pub rows: (u32, u32),
}

impl ClearPart {
    /// Its width and height.
    pub fn size(self) -> (u32, u32) {
        let length = |(first, end): (u32, u32)| end.saturating_sub(first);
        (length(self.columns), length(self.rows))
    }
}

/// The picture's rectangle in the window, in pixels, and how to sample it. The rest of the window is
/// black (letterbox or pillarbox). Zoomed in ([`Zoom`]), the rectangle is the part of the window the picture
/// covers and [`Placement::crop`] the part of the picture shown there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    pub filter: Filter,
    /// The part of the picture drawn in the rectangle; [`Crop::FULL`] unless zoomed in.
    pub crop: Crop,
    /// The window's clear part when something lies over the rest ([`Placement::compute_clear`]): a picture zoomed
    /// in or slid stops at its edges. `None`: the whole window is clear.
    pub clear: Option<ClearPart>,
}

/// The most a picture can be zoomed in, over its fit.
pub const MAX_ZOOM: f64 = 8.0;

/// Picture zoom: how far the picture is zoomed in over its fit in the window, and which part of it is
/// shown. [`Zoom::FIT`] (the default) is the plain fit. The factor stays between 1 (the fit) and
/// [`MAX_ZOOM`]; the picture is never panned off the window: along each axis, a zoomed picture larger than the
/// window's clear part ([`Placement::clear`]) always covers it, and one still smaller is centred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    factor: f64,
    /// The point of the picture (fractions of its on-screen width and height) at the window's centre.
    centre: (f64, f64),
}

impl Default for Zoom {
    fn default() -> Self {
        Zoom::FIT
    }
}

impl Zoom {
    /// No zoom: the picture fitted in the window.
    pub const FIT: Zoom = Zoom {
        factor: 1.0,
        centre: (0.5, 0.5),
    };

    /// A zoom of `factor` over the fit, with the picture point `centre` (fractions of its width and height)
    /// at the window's centre. The factor is clamped to 1..=[`MAX_ZOOM`]; a factor of 1 is [`Zoom::FIT`].
    pub fn new(factor: f64, centre: (f64, f64)) -> Zoom {
        let factor = if factor.is_finite() {
            factor.clamp(1.0, MAX_ZOOM)
        } else {
            1.0
        };
        // Within a hair of the fit is the fit, so pinching back in lands exactly on it.
        if factor <= 1.0 + 1e-6 {
            return Zoom::FIT;
        }
        let c = |v: f64| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.5 };
        Zoom {
            factor,
            centre: (c(centre.0), c(centre.1)),
        }
    }

    pub fn factor(self) -> f64 {
        self.factor
    }

    /// The picture point (fractions of its width and height) at the window's centre, as asked; the shown
    /// part may be held back from the picture's edges ([`Zoom::rect`]).
    pub fn centre(self) -> (f64, f64) {
        self.centre
    }

    /// True for the plain fit.
    pub fn is_fit(self) -> bool {
        self.factor <= 1.0
    }

    /// The zoomed picture's rectangle (x, y, width, height) in window pixels, for the picture `fit` placed
    /// in a `window` (width, height). It may stick out of the window; it never leaves a gap in the clear part
    /// that the picture could cover, and each of its edges can be brought into it.
    pub fn rect(self, fit: &Placement, window: (u32, u32)) -> (f64, f64, f64, f64) {
        let (fx, fy) = (f64::from(fit.x), f64::from(fit.y));
        let (fw, fh) = (f64::from(fit.width), f64::from(fit.height));
        if self.is_fit() {
            return (fx, fy, fw, fh);
        }
        let (w, h) = (fw * self.factor, fh * self.factor);
        // `lo` to `hi` is the clear part of the window along the axis.
        let axis = |start: f64, fitted: f64, size: f64, window: u32, (lo, hi): (f64, f64), centre: f64| {
            if size <= hi - lo {
                // Still smaller than the clear part: centred where the fit was, and inside that part.
                (start + (fitted - size) / 2.0).clamp(lo, hi - size)
            } else {
                (f64::from(window) / 2.0 - centre * size).clamp(hi - size, lo)
            }
        };
        (
            axis(fx, fw, w, window.0, fit.clear_columns(window), self.centre.0),
            axis(fy, fh, h, window.1, fit.clear_rows(window), self.centre.1),
            w,
            h,
        )
    }

    /// The same zoom, its centre moved to where [`Zoom::rect`] really shows it (held back from the edges).
    fn settled(self, fit: &Placement, window: (u32, u32)) -> Zoom {
        if self.is_fit() {
            return Zoom::FIT;
        }
        let (x, y, w, h) = self.rect(fit, window);
        let centre = |start: f64, size: f64, window: u32| {
            ((f64::from(window) / 2.0 - start) / size).clamp(0.0, 1.0)
        };
        Zoom::new(
            self.factor,
            (centre(x, w, window.0), centre(y, h, window.1)),
        )
    }

    /// Zooms by `ratio` (2 doubles the size) keeping the picture point under `point` (window pixels) where
    /// it is, as far as the clamps allow.
    pub fn zoom_at(
        self,
        fit: &Placement,
        window: (u32, u32),
        point: (f64, f64),
        ratio: f64,
    ) -> Zoom {
        if fit.width == 0 || fit.height == 0 || !ratio.is_finite() || ratio <= 0.0 {
            return self;
        }
        let (x, y, w, h) = self.rect(fit, window);
        // The picture point under the fingers, as fractions of the picture.
        let (u, v) = ((point.0 - x) / w, (point.1 - y) / h);
        let factor = (self.factor * ratio).clamp(1.0, MAX_ZOOM);
        let (nw, nh) = (f64::from(fit.width) * factor, f64::from(fit.height) * factor);
        let (nx, ny) = (point.0 - u * nw, point.1 - v * nh);
        let centre = (
            (f64::from(window.0) / 2.0 - nx) / nw,
            (f64::from(window.1) / 2.0 - ny) / nh,
        );
        Zoom::new(factor, centre).settled(fit, window)
    }

    /// Moves the zoomed picture by `delta` window pixels (the picture follows a finger moving by it), as far
    /// as its edges allow. The fit does not move.
    pub fn pan(self, fit: &Placement, window: (u32, u32), delta: (f64, f64)) -> Zoom {
        if self.is_fit() {
            return self;
        }
        let (_, _, w, h) = self.rect(fit, window);
        // Start from where the picture really is, so panning past an edge is not stored up.
        let from = self.settled(fit, window);
        Zoom::new(
            self.factor,
            (from.centre.0 - delta.0 / w, from.centre.1 - delta.1 / h),
        )
        .settled(fit, window)
    }

    /// The placement of the zoomed picture: the part of the window it covers, and the part of the picture
    /// shown there. The fit comes back as it is.
    pub fn apply(self, fit: Placement, window: (u32, u32)) -> Placement {
        if self.is_fit() || fit.width == 0 || fit.height == 0 {
            return fit;
        }
        fit.shown_at(self.rect(&fit, window), window)
    }
}

impl Placement {
    /// The columns (first, end) of the `window` that nothing lies over, in pixels from the left: all of them unless
    /// [`Placement::compute_clear`] was told otherwise.
    pub fn clear_columns(&self, window: (u32, u32)) -> (f64, f64) {
        within(self.clear.map(|clear| clear.columns), window.0)
    }

    /// The rows (first, end) of the `window` that nothing lies over, in pixels from the top, as
    /// [`Placement::clear_columns`].
    pub fn clear_rows(&self, window: (u32, u32)) -> (f64, f64) {
        within(self.clear.map(|clear| clear.rows), window.1)
    }

    /// This picture drawn at the rectangle (x, y, width, height), which may stick out of the `window`: the part
    /// of the window it covers, and the part of the picture shown there.
    pub(crate) fn shown_at(
        self,
        (x, y, w, h): (f64, f64, f64, f64),
        window: (u32, u32),
    ) -> Placement {
        let (ww, wh) = (f64::from(window.0), f64::from(window.1));
        let x0 = x.max(0.0).round();
        let y0 = y.max(0.0).round();
        let x1 = (x + w).min(ww).round().max(x0);
        let y1 = (y + h).min(wh).round().max(y0);
        Placement {
            x: x0 as u32,
            y: y0 as u32,
            width: (x1 - x0) as u32,
            height: (y1 - y0) as u32,
            rotation: self.rotation,
            filter: self.filter,
            crop: Crop {
                x: ((x0 - x) / w) as f32,
                y: ((y0 - y) / h) as f32,
                width: ((x1 - x0) / w) as f32,
                height: ((y1 - y0) / h) as f32,
            },
            clear: self.clear,
        }
    }

    /// Places a `stream` picture (width, height) in a `window` (width, height).
    ///
    /// When the picture, after rotation, is exactly the window's size it is drawn 1:1 with nearest
    /// sampling, whatever the mode.
    pub fn compute(
        stream: (u32, u32),
        window: (u32, u32),
        mode: ScalingMode,
        rotation: Rotation,
    ) -> Placement {
        let (sw, sh) = if rotation.is_quarter() {
            (stream.1, stream.0)
        } else {
            stream
        };
        let (ww, wh) = window;
        let centred = |w: u32, h: u32, filter| Placement {
            x: (ww - w.min(ww)) / 2,
            y: (wh - h.min(wh)) / 2,
            width: w.min(ww),
            height: h.min(wh),
            rotation,
            filter,
            crop: Crop::FULL,
            clear: None,
        };
        if sw == 0 || sh == 0 || ww == 0 || wh == 0 {
            return Placement {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
                rotation,
                filter: Filter::Nearest,
                crop: Crop::FULL,
                clear: None,
            };
        }
        if (sw, sh) == (ww, wh) {
            return centred(sw, sh, Filter::Nearest);
        }
        if mode == ScalingMode::Integer {
            let k = (ww / sw).min(wh / sh);
            if k >= 1 {
                return centred(sw * k, sh * k, Filter::Nearest);
            }
        }
        // Aspect fit: compare sw/sh with ww/wh without floating point.
        let (w, h) = if u64::from(sw) * u64::from(wh) >= u64::from(sh) * u64::from(ww) {
            // Wider than the window: full width, letterbox top and bottom.
            let h = (u64::from(sh) * u64::from(ww) + u64::from(sw) / 2) / u64::from(sw);
            (ww, h.max(1) as u32)
        } else {
            let w = (u64::from(sw) * u64::from(wh) + u64::from(sh) / 2) / u64::from(sh);
            (w.max(1) as u32, wh)
        };
        let filter = match mode {
            ScalingMode::Nearest => Filter::Nearest,
            ScalingMode::Linear | ScalingMode::Integer => Filter::Linear,
        };
        centred(w, h, filter)
    }

    /// [`Placement::compute`] in a window with something lying over all but its `clear` part: a picture that would
    /// reach under it is fitted into that part instead, and any other stays where it is. Zoomed in or slid, both stop
    /// at that part's edges ([`Placement::clear`]).
    pub fn compute_clear(
        stream: (u32, u32),
        window: (u32, u32),
        clear: ClearPart,
        mode: ScalingMode,
        rotation: Rotation,
    ) -> Placement {
        let whole = Placement::compute(stream, window, mode, rotation);
        let clear = ClearPart {
            columns: (clear.columns.0, clear.columns.1.min(window.0)),
            rows: (clear.rows.0, clear.rows.1.min(window.1)),
        };
        let part = clear.size();
        if part.0 == 0 || part.1 == 0 {
            return whole;
        }
        let inside = |start: u32, size: u32, (first, end): (u32, u32)| start >= first && start + size <= end;
        if inside(whole.x, whole.width, clear.columns) && inside(whole.y, whole.height, clear.rows) {
            return Placement { clear: Some(clear), ..whole };
        }
        let fit = Placement::compute(stream, part, mode, rotation);
        Placement {
            x: fit.x + clear.columns.0,
            y: fit.y + clear.rows.0,
            clear: Some(clear),
            ..fit
        }
    }
}

/// The `clear` pixels (first, end) along an axis of a window `size` pixels long; all of them for `None`.
fn within(clear: Option<(u32, u32)>, size: u32) -> (f64, f64) {
    let (first, end) = clear.unwrap_or((0, size));
    let end = end.min(size);
    (f64::from(first.min(end)), f64::from(end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_is_one_to_one_nearest() {
        for mode in [
            ScalingMode::Linear,
            ScalingMode::Nearest,
            ScalingMode::Integer,
        ] {
            let p = Placement::compute((1920, 1080), (1920, 1080), mode, Rotation::None);
            assert_eq!(
                (p.x, p.y, p.width, p.height, p.filter),
                (0, 0, 1920, 1080, Filter::Nearest)
            );
        }
    }

    #[test]
    fn letterbox_wide_stream() {
        let p = Placement::compute(
            (1920, 1080),
            (1920, 1200),
            ScalingMode::Linear,
            Rotation::None,
        );
        assert_eq!(
            (p.x, p.y, p.width, p.height, p.filter),
            (0, 60, 1920, 1080, Filter::Linear)
        );
    }

    #[test]
    fn pillarbox_narrow_stream() {
        let p = Placement::compute(
            (1600, 1200),
            (1920, 1080),
            ScalingMode::Linear,
            Rotation::None,
        );
        assert_eq!((p.x, p.y, p.width, p.height), (240, 0, 1440, 1080));
    }

    #[test]
    fn integer_scaling_picks_largest_whole_factor() {
        let p = Placement::compute(
            (1280, 720),
            (2880, 1800),
            ScalingMode::Integer,
            Rotation::None,
        );
        assert_eq!(
            (p.x, p.y, p.width, p.height, p.filter),
            (160, 180, 2560, 1440, Filter::Nearest)
        );
        // Bigger than the window: shrink to fit, smoothed.
        let p = Placement::compute(
            (3840, 2160),
            (1920, 1200),
            ScalingMode::Integer,
            Rotation::None,
        );
        assert_eq!((p.width, p.height, p.filter), (1920, 1080, Filter::Linear));
    }

    #[test]
    fn nearest_mode_fits_with_nearest_filter() {
        let p = Placement::compute(
            (1280, 720),
            (1920, 1200),
            ScalingMode::Nearest,
            Rotation::None,
        );
        assert_eq!((p.width, p.height, p.filter), (1920, 1080, Filter::Nearest));
    }

    #[test]
    fn quarter_rotation_swaps_axes() {
        let p = Placement::compute(
            (1920, 1080),
            (1080, 1920),
            ScalingMode::Linear,
            Rotation::Cw90,
        );
        assert_eq!(
            (p.x, p.y, p.width, p.height, p.filter),
            (0, 0, 1080, 1920, Filter::Nearest)
        );
        let p = Placement::compute(
            (1920, 1080),
            (1920, 1080),
            ScalingMode::Linear,
            Rotation::Ccw90,
        );
        assert_eq!((p.width, p.height), (608, 1080));
    }

    #[test]
    fn to_fit_turns_only_on_orientation_mismatch() {
        assert_eq!(Rotation::to_fit((1920, 1080), (1080, 1920)), Rotation::Cw90);
        assert_eq!(Rotation::to_fit((1080, 1920), (1920, 1080)), Rotation::Cw90);
        assert_eq!(Rotation::to_fit((1920, 1080), (2560, 1440)), Rotation::None);
        assert_eq!(Rotation::to_fit((1000, 1000), (1080, 1920)), Rotation::None);
    }

    /// A 1920x1080 picture fitted in a phone window held upright (1179x2556).
    fn phone_fit() -> (Placement, (u32, u32)) {
        let window = (1179, 2556);
        let fit = Placement::compute(
            (1920, 1080),
            window,
            ScalingMode::Linear,
            Rotation::None,
        );
        assert_eq!((fit.x, fit.y, fit.width, fit.height), (0, 946, 1179, 663));
        (fit, window)
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_picture_that_would_be_covered_goes_into_the_clear_rows() {
        let window = (1080, 2400);
        let fit = |stream, rows: std::ops::Range<u32>| {
            let clear = ClearPart { columns: (0, 1080), rows: (rows.start, rows.end) };
            Placement::compute_clear(stream, window, clear, ScalingMode::Linear, Rotation::None)
        };
        let at = |p: Placement| (p.x, p.y, p.width, p.height);
        // As tall as the window: scaled into the rows, its shape kept.
        assert_eq!(at(fit((1080, 2400), 128..2400)), (29, 128, 1022, 2272));
        // As large as the rows: 1:1 there.
        let p = fit((1080, 2160), 128..2288);
        assert_eq!((at(p), p.filter), ((0, 128, 1080, 2160), Filter::Nearest));
        // Clear already: left in the middle of the window.
        assert_eq!(at(fit((1920, 1080), 128..2160)), (0, 896, 1080, 608));
        // Nothing is clear: the whole window.
        assert_eq!(at(fit((1080, 2400), 300..300)), (0, 0, 1080, 2400));
    }

    #[test]
    fn a_picture_fitted_off_the_middle_zooms_without_a_jump() {
        let window = (1080, 2400);
        let fit = Placement::compute_clear(
            (1080, 2032),
            window,
            ClearPart { columns: (0, 1080), rows: (128, 2160) },
            ScalingMode::Linear,
            Rotation::None,
        );
        let top = |factor| Zoom::new(factor, (0.5, 0.0)).rect(&fit, window).1;
        assert!((top(1.0001) - 128.0).abs() < 1.0);
        // Larger than the clear rows, its top row stays at the first of them.
        assert!(close(top(1.5), 128.0) && close(top(MAX_ZOOM), 128.0));
    }

    #[test]
    fn zoom_clamps_between_fit_and_max() {
        assert_eq!(Zoom::new(0.3, (0.1, 0.1)), Zoom::FIT);
        assert_eq!(Zoom::new(f64::NAN, (0.5, 0.5)), Zoom::FIT);
        assert_eq!(Zoom::new(100.0, (0.5, 0.5)).factor(), MAX_ZOOM);
        let (fit, window) = phone_fit();
        let centre = (589.5, 1278.0);
        let z = Zoom::FIT.zoom_at(&fit, window, centre, 50.0);
        assert_eq!(z.factor(), MAX_ZOOM);
        // Pinching in past the fit lands exactly on the fit.
        let back = z.zoom_at(&fit, window, centre, 0.01);
        assert_eq!(back, Zoom::FIT);
        assert_eq!(back.apply(fit, window), fit);
    }

    #[test]
    fn fit_is_the_default_and_draws_the_whole_picture() {
        let (fit, window) = phone_fit();
        assert_eq!(Zoom::default(), Zoom::FIT);
        assert_eq!(fit.crop, Crop::FULL);
        assert_eq!(Zoom::FIT.apply(fit, window), fit);
        // The fit does not pan.
        assert_eq!(Zoom::FIT.pan(&fit, window, (300.0, 0.0)), Zoom::FIT);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_fingers() {
        let (fit, window) = phone_fit();
        let point = (800.0, 1200.0);
        let z = Zoom::FIT.zoom_at(&fit, window, point, 2.0);
        let (x0, y0, w0, h0) = Zoom::FIT.rect(&fit, window);
        let (x1, y1, w1, h1) = z.rect(&fit, window);
        let before = ((point.0 - x0) / w0, (point.1 - y0) / h0);
        let after = ((point.0 - x1) / w1, (point.1 - y1) / h1);
        // Across, the picture now overflows the window: the point stays under the fingers.
        assert!(close(before.0, after.0), "{before:?} {after:?}");
        assert!(close(w1, 2358.0) && close(h1, 1326.0));
        // Up and down it is still shorter than the window: centred where the fit was.
        assert!(close(y1, 946.0 - 663.0 / 2.0), "{y1}");
        // Zoomed far enough to fill the height too, the point stays on both axes.
        let z = Zoom::FIT.zoom_at(&fit, window, point, 6.0);
        let (x2, y2, w2, h2) = z.rect(&fit, window);
        let after = ((point.0 - x2) / w2, (point.1 - y2) / h2);
        assert!(close(before.0, after.0) && close(before.1, after.1), "{before:?} {after:?}");
    }

    #[test]
    fn pan_stays_inside_the_picture() {
        let (fit, window) = phone_fit();
        let z = Zoom::new(3.0, (0.5, 0.5));
        // Far right and down: the picture's left and top edge stop at the window's.
        let z = z.pan(&fit, window, (10_000.0, 10_000.0));
        let (x, y, w, h) = z.rect(&fit, window);
        assert!(close(x, 0.0), "{x}");
        // 3 x 663 = 1989 is still shorter than the window: centred up and down, whatever the pan.
        assert!(close(h, 1989.0) && close(y, 946.0 - 663.0), "{y}");
        // Back the other way: the right edge stops at the window's right edge, at once (nothing stored up).
        let z = z.pan(&fit, window, (-100_000.0, 0.0));
        let (x, _, w2, _) = z.rect(&fit, window);
        assert!(close(x + w2, 1179.0), "{x}");
        assert!(close(w, w2));
        let z = z.pan(&fit, window, (100.0, 0.0));
        let (x2, _, _, _) = z.rect(&fit, window);
        assert!(close(x2, x + 100.0), "{x2}");
        // Taller zoom: up and down are held in too.
        let z = Zoom::new(5.0, (0.5, 0.5)).pan(&fit, window, (0.0, -100_000.0));
        let (_, y, _, h) = z.rect(&fit, window);
        assert!(close(y + h, 2556.0), "{y} {h}");
    }

    #[test]
    fn zoomed_placement_crops_to_the_window() {
        let (fit, window) = phone_fit();
        let p = Zoom::new(3.0, (0.5, 0.5)).apply(fit, window);
        // 3537 wide: covers the whole width; 1989 high, centred.
        assert_eq!((p.x, p.width), (0, 1179));
        assert_eq!((p.y, p.height), (283, 1989));
        assert!((p.crop.x - 1.0 / 3.0).abs() < 1e-4, "{:?}", p.crop);
        assert!((p.crop.width - 1.0 / 3.0).abs() < 1e-4, "{:?}", p.crop);
        assert_eq!((p.crop.y, p.crop.height), (0.0, 1.0));
        assert_eq!((p.rotation, p.filter), (fit.rotation, fit.filter));
    }

    #[test]
    fn a_window_resize_reclamps_the_pan() {
        let (fit, window) = phone_fit();
        let z = Zoom::new(3.0, (0.0, 0.5));
        let (x, ..) = z.rect(&fit, window);
        assert!(close(x, 0.0));
        // Turned sideways: the same zoom in a landscape window still leaves no gap.
        let window = (2556, 1179);
        let fit = Placement::compute((1920, 1080), window, ScalingMode::Linear, Rotation::None);
        let (x, y, w, h) = z.rect(&fit, window);
        assert!(close(x, 0.0) && w > 2556.0);
        assert!(y <= 0.0 && y + h >= 1179.0);
    }

    #[test]
    fn empty_sizes_give_empty_rect() {
        let p = Placement::compute((0, 0), (100, 100), ScalingMode::Linear, Rotation::None);
        assert_eq!((p.width, p.height), (0, 0));
    }
}
