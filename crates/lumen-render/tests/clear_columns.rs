//! B154: a picture zoomed in, or slid above the Soft keyboard, stops at the window's clear columns, not under a
//! navigation bar at the side of an Android window held sideways.
//!
//! The numbers are the emulator hst34's: a 2272x1080 window, its navigation bar 126 pixels wide.

use lumen_render::{ClearPart, Placement, Rotation, ScalingMode, Slide, Zoom};

const WINDOW: (u32, u32) = (2272, 1080);
/// The navigation bar on the right, and on the left.
const CLEAR: [ClearPart; 2] = [
    ClearPart { columns: (0, 2146), rows: (0, 964) },
    ClearPart { columns: (126, 2272), rows: (0, 964) },
];
/// A desktop of the clear part's size, one of the window's, and a narrower one.
const STREAMS: [(u32, u32); 3] = [(2146, 964), (2272, 1080), (1920, 1080)];

fn each(check: impl Fn(Placement, (f64, f64))) {
    for clear in CLEAR {
        for stream in STREAMS {
            let fit = Placement::compute_clear(stream, WINDOW, clear, ScalingMode::Linear, Rotation::None);
            check(fit, (f64::from(clear.columns.0), f64::from(clear.columns.1)));
        }
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn zoomed_in_both_sides_can_be_brought_into_the_clear_columns() {
    each(|fit, (first, end)| {
        let zoom = Zoom::new(3.0, (0.5, 0.5));
        let right = zoom.pan(&fit, WINDOW, (100_000.0, 0.0));
        let (x, ..) = right.rect(&fit, WINDOW);
        assert!(close(x, first), "{fit:?}: the left side is at {x}");
        let left = right.pan(&fit, WINDOW, (-100_000.0, 0.0));
        let (x, _, w, _) = left.rect(&fit, WINDOW);
        assert!(close(x + w, end), "{fit:?}: the right side is at {}", x + w);
    });
}

#[test]
fn above_the_soft_keyboard_both_sides_can_be_brought_into_view() {
    each(|fit, (first, end)| {
        for zoom in [Zoom::FIT, Zoom::new(3.0, (0.5, 0.5))] {
            let at = |u| {
                let slide = Slide { area: 500, centre: (u, 0.5), share: 1.0 };
                let (x, _, w, _) = slide.rect(zoom, &fit, WINDOW);
                (x, x + w)
            };
            let ((left, _), (_, right)) = (at(0.0), at(1.0));
            if zoom.is_fit() {
                assert!(left >= first && right <= end, "{fit:?}: {left} to {right}");
            } else {
                assert!(close(left, first) && close(right, end), "{fit:?}: {left} to {right}");
            }
        }
    });
}

#[test]
fn zooming_in_and_out_never_makes_the_picture_jump() {
    each(|fit, _| {
        for centre in [(0.0, 0.5), (0.5, 0.5), (1.0, 0.5)] {
            let mut last = Zoom::FIT.rect(&fit, WINDOW);
            for step in 1..=7000 {
                let now = Zoom::new(1.0 + f64::from(step) / 1000.0, centre).rect(&fit, WINDOW);
                assert!((now.0 - last.0).abs() < 5.0, "{fit:?}: from {last:?} to {now:?}");
                last = now;
            }
        }
    });
}
