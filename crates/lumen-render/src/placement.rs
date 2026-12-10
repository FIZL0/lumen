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

/// The picture's rectangle in the window, in pixels, and how to sample it. The rest of the window is
/// black (letterbox or pillarbox).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rotation: Rotation,
    pub filter: Filter,
}

impl Placement {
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
        };
        if sw == 0 || sh == 0 || ww == 0 || wh == 0 {
            return Placement {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
                rotation,
                filter: Filter::Nearest,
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

    #[test]
    fn empty_sizes_give_empty_rect() {
        let p = Placement::compute((0, 0), (100, 100), ScalingMode::Linear, Rotation::None);
        assert_eq!((p.width, p.height), (0, 0));
    }
}
