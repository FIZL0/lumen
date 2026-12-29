//! B148a: on an upright Android phone, zoomed in or with the Soft keyboard up, the Host's pointer in Trackpad mode
//! stays in the part of the window the bars leave clear, and takes the picture along until its edge is there too.

use lumen_app::more_settings::TouchChoice;
use lumen_app::shell::touch::TouchTrackpad;
use lumen_input::GestureMap;
use lumen_render::{Placement, Rotation, ScalingMode};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

/// The emulator hst34's window, its rows between the status bar and the docked Keyboard toolbar, and the first row
/// the toolbar covers with the Soft keyboard up.
const WINDOW: (u32, u32) = (1080, 2400);
const TOP: u32 = 128;
const TOOLBAR: u32 = 2158;
const AREA: u32 = 1300;
const STREAM: (u32, u32) = (1080, 2030);

fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
    Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    }
}

fn fit() -> Placement {
    Placement::compute_clear(STREAM, WINDOW, TOP..TOOLBAR, ScalingMode::Linear, Rotation::None)
}

fn handler() -> TouchTrackpad {
    let mut h = TouchTrackpad::for_choice(TouchChoice::Trackpad, GestureMap::default(), 2.625);
    h.set_stream_size(Some(STREAM));
    h.set_picture(Some(fit()), WINDOW);
    h
}

/// Two fingers spreading about the window's middle: about 3x.
fn pinch_out(h: &mut TouchTrackpad) {
    let fingers = |apart: f64| [(1, 540.0 - apart / 2.0), (2, 540.0 + apart / 2.0)];
    for (id, x) in fingers(300.0) {
        h.touch_at(&touch(id, TouchPhase::Started, x, 1200.0), 0);
    }
    for step in 1..=10 {
        for (id, x) in fingers(300.0 + 60.0 * f64::from(step)) {
            h.touch_at(&touch(id, TouchPhase::Moved, x, 1200.0), 10 * step as u64);
        }
    }
    for (id, x) in fingers(900.0) {
        h.touch_at(&touch(id, TouchPhase::Ended, x, 1200.0), 110);
    }
    assert!(h.zoom().factor() > 2.0, "{:?}", h.zoom());
}

/// One finger swiping `dy` pixels again and again; the pointer stays between the rows `TOP` and `bottom`.
fn swipe_all_the_way(h: &mut TouchTrackpad, dy: f64, bottom: u32) {
    for i in 0..60 {
        let start = 1000 + 1000 * i;
        h.touch_at(&touch(7, TouchPhase::Started, 540.0, 1000.0), start);
        for step in 1..=10 {
            let y = 1000.0 + dy * step as f64 / 10.0;
            h.touch_at(&touch(7, TouchPhase::Moved, 540.0, y), start + 10 * step);
            if let Some((_, v)) = h.cursor() {
                let (_, y, _, height) = rect(h);
                let at = y + v * height;
                assert!(
                    (f64::from(TOP) - 0.5..=f64::from(bottom) + 0.5).contains(&at),
                    "the pointer at {at} is under a bar"
                );
            }
        }
        h.touch_at(&touch(7, TouchPhase::Ended, 540.0, 1000.0 + dy), start + 110);
    }
}

fn rect(h: &TouchTrackpad) -> (f64, f64, f64, f64) {
    h.slide().rect(h.zoom(), &fit(), WINDOW)
}

fn assert_reaches_both_edges(h: &mut TouchTrackpad, bottom: u32) {
    swipe_all_the_way(h, -500.0, bottom);
    let (_, y, _, _) = rect(h);
    assert!((y - f64::from(TOP)).abs() < 0.5, "the desktop's top row is at {y}");
    swipe_all_the_way(h, 500.0, bottom);
    let (_, y, _, height) = rect(h);
    assert!((y + height - f64::from(bottom)).abs() < 0.5, "its bottom is at {}", y + height);
}

#[test]
fn zoomed_in_the_pointer_brings_the_top_row_and_the_taskbar_into_view() {
    let mut h = handler();
    pinch_out(&mut h);
    assert_reaches_both_edges(&mut h, TOOLBAR);
}

#[test]
fn with_the_soft_keyboard_up_the_pointer_brings_both_edges_into_view() {
    for zoomed in [false, true] {
        let mut h = handler();
        if zoomed {
            pinch_out(&mut h);
        }
        h.set_keyboard(300.0, 300.0, AREA);
        assert_reaches_both_edges(&mut h, AREA);
    }
}
