//! B148a: a picture zoomed in, or slid above the Soft keyboard, stops at the window's clear rows, not under the bars
//! that lie over the rest of an upright Android window.
//!
//! The numbers are the emulator hst34's: a 1080x2400 window, clear between the status bar and the docked toolbar.

use lumen_render::{ClearPart, Placement, Rotation, ScalingMode, Slide, Zoom};

const WINDOW: (u32, u32) = (1080, 2400);
const TOP: u32 = 128;
const TOOLBAR: u32 = 2158;
const CLEAR: ClearPart = ClearPart { columns: (0, WINDOW.0), rows: (TOP, TOOLBAR) };
/// The first row the Keyboard toolbar covers with the Soft keyboard up.
const AREA: u32 = 1300;

/// A desktop of the clear rows' size, one as tall as the screen, and a wide one.
const STREAMS: [(u32, u32); 3] = [(1080, 2030), (1080, 2400), (1920, 1080)];

fn fit(stream: (u32, u32)) -> Placement {
    Placement::compute_clear(stream, WINDOW, CLEAR, ScalingMode::Linear, Rotation::None)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn zoomed_in_both_edges_can_be_brought_into_the_clear_rows() {
    for stream in STREAMS {
        let fit = fit(stream);
        let zoom = Zoom::new(5.0, (0.5, 0.5));
        let down = zoom.pan(&fit, WINDOW, (0.0, 100_000.0));
        let (_, y, _, _) = down.rect(&fit, WINDOW);
        assert!(close(y, f64::from(TOP)), "{stream:?}: the top row is at {y}");
        let up = down.pan(&fit, WINDOW, (0.0, -100_000.0));
        let (_, y, _, h) = up.rect(&fit, WINDOW);
        assert!(close(y + h, f64::from(TOOLBAR)), "{stream:?}: the bottom is at {}", y + h);
        // Nothing is stored up past an edge.
        let (_, back, _, _) = up.pan(&fit, WINDOW, (0.0, 10.0)).rect(&fit, WINDOW);
        assert!(close(back, y + 10.0), "{stream:?}: {back}");
    }
}

#[test]
fn zooming_in_and_out_never_makes_the_picture_jump() {
    for stream in STREAMS {
        let fit = fit(stream);
        for centre in [(0.5, 0.0), (0.5, 0.5), (0.5, 1.0)] {
            let mut last = Zoom::FIT.rect(&fit, WINDOW);
            for step in 1..=7000 {
                let now = Zoom::new(1.0 + f64::from(step) / 1000.0, centre).rect(&fit, WINDOW);
                assert!((now.1 - last.1).abs() < 5.0, "{stream:?}: from {last:?} to {now:?}");
                last = now;
            }
        }
    }
}

#[test]
fn above_the_soft_keyboard_both_edges_can_be_brought_into_view() {
    for stream in STREAMS {
        let fit = fit(stream);
        for zoom in [Zoom::FIT, Zoom::new(5.0, (0.5, 0.5))] {
            let at = |v| {
                let slide = Slide { area: AREA, centre: (0.5, v), share: 1.0 };
                let (_, y, _, h) = slide.rect(zoom, &fit, WINDOW);
                (y, y + h, h)
            };
            let ((top, _, h), (_, bottom, _)) = (at(0.0), at(1.0));
            if h > f64::from(AREA - TOP) {
                assert!(close(top, f64::from(TOP)), "{stream:?}: the top row is at {top}");
                assert!(close(bottom, f64::from(AREA)), "{stream:?}: the bottom is at {bottom}");
            } else {
                assert!(top >= f64::from(TOP) && bottom <= f64::from(AREA), "{stream:?}: {top} to {bottom}");
            }
        }
    }
}

#[test]
fn with_the_whole_window_clear_the_edges_stop_at_the_windows() {
    let fit = Placement::compute((1080, 2400), WINDOW, ScalingMode::Linear, Rotation::None);
    let down = Zoom::new(2.0, (0.5, 0.5)).pan(&fit, WINDOW, (0.0, 100_000.0));
    assert!(close(down.rect(&fit, WINDOW).1, 0.0));
    let up = down.pan(&fit, WINDOW, (0.0, -100_000.0));
    let (_, y, _, h) = up.rect(&fit, WINDOW);
    assert!(close(y + h, 2400.0));
}
