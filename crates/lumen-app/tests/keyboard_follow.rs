//! The phone Stream screen while the Soft keyboard is up: moving the pointer in Trackpad mode keeps it in the area
//! above the Keyboard toolbar, at the fit and zoomed in, and puts the Host's pointer where lumen draws it; a zoom or
//! pan made meanwhile is kept when the keyboard hides.

use lumen_app::more_settings::TouchChoice;
use lumen_app::shell::touch::{TouchResult, TouchTrackpad};
use lumen_input::GestureMap;
use lumen_proto::input as proto_input;
use lumen_render::{Placement, Rotation, ScalingMode, Slide, Zoom};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

const SCALE: f64 = 3.0;

/// A phone held one way: its window in pixels, the pixels left above the Keyboard toolbar, its Soft keyboard's
/// height in points, and the Stream's size.
#[derive(Clone, Copy, Debug)]
struct Phone {
    window: (u32, u32),
    area: u32,
    keyboard: f32,
    stream: (u32, u32),
}

/// A Stream turned upright, as Portrait mode asks for it: it fills the window.
const UPRIGHT: Phone = Phone {
    window: (1179, 2556),
    area: 1416,
    keyboard: 336.0,
    stream: (1180, 2556),
};
const SIDEWAYS: Phone = Phone {
    window: (2556, 1179),
    area: 420,
    keyboard: 209.0,
    stream: (1920, 1080),
};
/// A wide Host desktop across the upright window: lower than the area.
const SMALL: Phone = Phone {
    stream: (1920, 1080),
    ..UPRIGHT
};

impl Phone {
    fn fit(self) -> Placement {
        Placement::compute(self.stream, self.window, ScalingMode::Linear, Rotation::None)
    }

    fn handler(self) -> TouchTrackpad {
        let mut h = TouchTrackpad::for_choice(TouchChoice::Trackpad, GestureMap::default(), SCALE);
        h.set_stream_size(Some(self.stream));
        h.set_picture(Some(self.fit()), self.window);
        h
    }

    fn keyboard_up(self, h: &mut TouchTrackpad) {
        h.set_keyboard(self.keyboard, self.keyboard, self.area);
    }

    /// Hides the keyboard in steps; the picture moves at most `step` pixels in each.
    fn keyboard_hides(self, h: &mut TouchTrackpad, step: f64) {
        let mut last = self.rect(h);
        for left in (0..50).rev() {
            let area = self.window.1 - (self.window.1 - self.area) * left / 50;
            h.set_keyboard(self.keyboard * left as f32 / 50.0, 0.0, area);
            let now = self.rect(h);
            assert!(
                (now.0 - last.0).abs() <= step && (now.1 - last.1).abs() <= step,
                "{self:?}: jumped from {last:?} to {now:?}"
            );
            last = now;
        }
        assert_eq!(h.slide(), Slide::NONE);
    }

    /// The picture as large as it is drawn, in window pixels (x, y, width, height).
    fn rect(self, h: &TouchTrackpad) -> (f64, f64, f64, f64) {
        h.slide().rect(h.zoom(), &self.fit(), self.window)
    }

    /// Where the pointer is drawn, in window pixels.
    fn pointer(self, h: &TouchTrackpad) -> (f64, f64) {
        let (x, y, w, hh) = self.rect(h);
        let at = h.cursor().expect("the pointer moved");
        (x + at.0 * w, y + at.1 * hh)
    }

    fn assert_pointer_in_area(self, h: &TouchTrackpad, what: &str) {
        let (x, y) = self.pointer(h);
        assert!(
            (-1e-6..=f64::from(self.window.0) + 1e-6).contains(&x)
                && (-1e-6..=f64::from(self.area) + 1e-6).contains(&y),
            "{self:?} {what}: the pointer at {x:.1},{y:.1} is outside the area"
        );
    }

    /// The picture leaves no gap in the top `height` pixels that it could cover.
    fn assert_covers(self, h: &TouchTrackpad, height: u32, what: &str) {
        let (_, y, _, hh) = self.rect(h);
        let height = f64::from(height);
        if hh > height {
            assert!(y <= 1e-6 && y + hh >= height - 1e-6, "{what}: {y} to {}", y + hh);
        }
    }
}

fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
    Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    }
}

/// Two fingers, spread along x by `from` pixels each way about `at`, go to `to` pixels each way and move by `by`.
fn pinch(h: &mut TouchTrackpad, t: u64, at: (f64, f64), from: f64, to: f64, by: (f64, f64)) {
    let mut last = [(0.0, 0.0); 2];
    for step in 0..=20u32 {
        let part = f64::from(step) / 20.0;
        let half = from + (to - from) * part;
        let (x, y) = (at.0 + by.0 * part, at.1 + by.1 * part);
        last = [(x - half, y), (x + half, y)];
        let phase = if step == 0 { TouchPhase::Started } else { TouchPhase::Moved };
        for (id, p) in (1..).zip(last) {
            let r = h.touch_at(&touch(id, phase, p.0, p.1), t + 10 * u64::from(step));
            assert!(r.packets.is_empty(), "a pinch sends the Host nothing");
        }
    }
    for (id, p) in (1..).zip(last) {
        h.touch_at(&touch(id, TouchPhase::Ended, p.0, p.1), t + 210);
    }
}

fn zoom_to_2x(h: &mut TouchTrackpad, phone: Phone) {
    let middle = (f64::from(phone.window.0) / 2.0, f64::from(phone.window.1) / 2.0);
    pinch(h, 0, middle, 100.0, 200.0, (0.0, 0.0));
    assert!((h.zoom().factor() - 2.0).abs() < 1e-6, "{:?}", h.zoom());
}

/// The absolute pointer position in the one packet of `r`, as fractions of the Stream.
fn sent_position(r: &TouchResult) -> (f64, f64) {
    assert_eq!(r.packets.len(), 1, "{:?}", r.packets);
    let bytes = &r.packets[0].bytes;
    assert_eq!(bytes.len(), 18, "not an absolute pointer position: {bytes:?}");
    let field = |i: usize| i16::from_be_bytes([bytes[i], bytes[i + 1]]);
    let (x, y) = (field(8), field(10));
    // The packet carries the reference size less one.
    let (w, h) = (field(14) + 1, field(16) + 1);
    assert_eq!(*bytes, proto_input::mouse_position_packet(x, y, w, h).bytes);
    (f64::from(x) / f64::from(w), f64::from(y) / f64::from(h))
}

/// Swipes one finger by `step` pixels a time, `count` swipes of 5 steps, checking the pointer after each step.
fn swipe(h: &mut TouchTrackpad, phone: Phone, t: u64, step: (f64, f64), count: u64, what: &str) {
    let start = (f64::from(phone.window.0) / 2.0, 200.0);
    for n in 0..count {
        let t = t + n * 1000;
        h.touch_at(&touch(7, TouchPhase::Started, start.0, start.1), t);
        let mut at = start;
        for i in 1..=5 {
            at = (at.0 + step.0, at.1 + step.1);
            let before = h.cursor();
            let r = h.touch_at(&touch(7, TouchPhase::Moved, at.0, at.1), t + 10 * i);
            if r.packets.is_empty() {
                assert_eq!(h.cursor(), before, "{what}: moved, but the Host was not told");
                continue;
            }
            phone.assert_pointer_in_area(h, what);
            phone.assert_covers(h, phone.area, what);
            let (sent, drawn) = (sent_position(&r), h.cursor().unwrap());
            assert!(
                (sent.0 - drawn.0).abs() < 0.002 && (sent.1 - drawn.1).abs() < 0.002,
                "{phone:?} {what}: sent {sent:?}, drawn at {drawn:?}"
            );
        }
        h.touch_at(&touch(7, TouchPhase::Ended, at.0, at.1), t + 60);
    }
}

#[test]
fn moves_keep_the_pointer_in_the_area_and_send_where_it_is_drawn() {
    for phone in [UPRIGHT, SIDEWAYS, SMALL] {
        for zoomed in [false, true] {
            let mut h = phone.handler();
            if zoomed {
                zoom_to_2x(&mut h, phone);
            }
            phone.keyboard_up(&mut h);
            let name = |way: &str| format!("zoomed {zoomed}, {way}");
            swipe(&mut h, phone, 1_000, (0.0, 20.0), 60, &name("down"));
            assert!(h.cursor().unwrap().1 > 0.999, "{phone:?}: {:?}", h.cursor());
            swipe(&mut h, phone, 100_000, (0.0, -20.0), 100, &name("up"));
            assert!(h.cursor().unwrap().1 < 0.001, "{phone:?}: {:?}", h.cursor());
            swipe(&mut h, phone, 300_000, (20.0, 0.0), 60, &name("right"));
            swipe(&mut h, phone, 400_000, (-20.0, 0.0), 100, &name("left"));
        }
    }
}

#[test]
fn following_at_the_fit_is_undone_when_the_keyboard_hides() {
    for phone in [UPRIGHT, SIDEWAYS] {
        let mut h = phone.handler();
        phone.keyboard_up(&mut h);
        let before = phone.rect(&h);
        swipe(&mut h, phone, 1_000, (0.0, 20.0), 60, "down");
        assert!(phone.rect(&h).1 < before.1 - 100.0, "{phone:?}: the picture followed");
        phone.keyboard_hides(&mut h, 60.0);
        assert_eq!(h.zoom(), Zoom::FIT);
        assert_eq!(h.slide().apply(h.zoom(), phone.fit(), phone.window), phone.fit());
    }
}

#[test]
fn a_pinch_made_with_the_keyboard_up_survives_hiding_it() {
    for phone in [UPRIGHT, SIDEWAYS] {
        let mut h = phone.handler();
        phone.keyboard_up(&mut h);
        let at = (f64::from(phone.window.0) * 0.4, f64::from(phone.area) * 0.5);
        pinch(&mut h, 0, at, 100.0, 300.0, (0.0, 0.0));
        let up = phone.rect(&h);
        assert!((h.zoom().factor() - 3.0).abs() < 1e-6, "{:?}", h.zoom());
        phone.keyboard_hides(&mut h, 60.0);
        let hidden = phone.rect(&h);
        // The same picture in the same place: nothing here is held back by the full window's edges.
        for (a, b) in [(up.0, hidden.0), (up.1, hidden.1), (up.2, hidden.2), (up.3, hidden.3)] {
            assert!((a - b).abs() < 0.01, "{phone:?}: {up:?} became {hidden:?}");
        }
    }
}

#[test]
fn a_view_kept_at_the_lower_edge_is_held_to_the_full_window() {
    for phone in [UPRIGHT, SIDEWAYS] {
        let mut h = phone.handler();
        zoom_to_2x(&mut h, phone);
        phone.keyboard_up(&mut h);
        // Pan until the picture's lower edge is on the toolbar.
        for n in 0..80 {
            let at = (f64::from(phone.window.0) * 0.5, f64::from(phone.area) - 10.0);
            let (from, to) = if n % 2 == 0 { (200.0, 300.0) } else { (300.0, 200.0) };
            pinch(&mut h, 1_000 * (n + 1), at, from, to, (0.0, -60.0));
        }
        let (_, y, _, hh) = phone.rect(&h);
        assert!((y + hh - f64::from(phone.area)).abs() < 0.01, "{phone:?}: {y} {hh}");
        phone.keyboard_hides(&mut h, 60.0);
        phone.assert_covers(&h, phone.window.1, "hidden");
        let (_, y, _, hh) = phone.rect(&h);
        assert!((y + hh - f64::from(phone.window.1)).abs() < 0.01, "{phone:?}: {y} {hh}");
    }
}

#[test]
fn zoomed_in_a_view_the_pointer_took_along_is_kept() {
    let phone = SIDEWAYS;
    let mut h = phone.handler();
    zoom_to_2x(&mut h, phone);
    phone.keyboard_up(&mut h);
    swipe(&mut h, phone, 1_000, (0.0, -20.0), 6, "up");
    let up = phone.rect(&h);
    phone.keyboard_hides(&mut h, 60.0);
    let hidden = phone.rect(&h);
    assert!((up.1 - hidden.1).abs() < 0.01, "{up:?} became {hidden:?}");
}

#[test]
fn with_no_zoom_or_pan_the_earlier_view_comes_back() {
    for phone in [UPRIGHT, SIDEWAYS] {
        let mut h = phone.handler();
        zoom_to_2x(&mut h, phone);
        let zoom = h.zoom();
        phone.keyboard_up(&mut h);
        // A short move that stays inside the area pans nothing.
        swipe(&mut h, phone, 1_000, (0.0, 4.0), 1, "a little down");
        phone.keyboard_hides(&mut h, 60.0);
        assert_eq!(h.zoom(), zoom);
    }
}

#[test]
fn a_pointer_a_pinch_left_behind_the_keyboard_comes_back_on_the_next_move() {
    let phone = UPRIGHT;
    let mut h = phone.handler();
    phone.keyboard_up(&mut h);
    swipe(&mut h, phone, 1_000, (0.0, 20.0), 6, "down");
    // Zooming in about the top of the area pushes what is lower behind the keyboard.
    pinch(&mut h, 20_000, (600.0, 100.0), 100.0, 300.0, (0.0, 0.0));
    let (_, y) = phone.pointer(&h);
    assert!(y > f64::from(phone.area), "{y}");
    swipe(&mut h, phone, 30_000, (0.0, -20.0), 1, "back");
}

#[test]
fn with_the_keyboard_hidden_moves_at_the_fit_still_say_where_the_pointer_goes() {
    let phone = SIDEWAYS;
    let mut h = phone.handler();
    phone.keyboard_up(&mut h);
    swipe(&mut h, phone, 1_000, (0.0, 20.0), 3, "down");
    phone.keyboard_hides(&mut h, 60.0);
    h.touch_at(&touch(7, TouchPhase::Started, 900.0, 300.0), 50_000);
    let r = h.touch_at(&touch(7, TouchPhase::Moved, 900.0, 360.0), 50_010);
    let (sent, drawn) = (sent_position(&r), h.cursor().unwrap());
    assert!(
        (sent.0 - drawn.0).abs() < 0.002 && (sent.1 - drawn.1).abs() < 0.002,
        "sent {sent:?}, drawn at {drawn:?}"
    );
}

#[test]
fn a_smaller_area_keeps_the_pointer_in_it() {
    // The More keys panel opens over the Soft keyboard: 150 pixels less.
    for phone in [UPRIGHT, SIDEWAYS] {
        for zoomed in [false, true] {
            for way in [20.0, -20.0] {
                let mut h = phone.handler();
                if zoomed {
                    zoom_to_2x(&mut h, phone);
                }
                phone.keyboard_up(&mut h);
                let count = if phone.area > 1000 { 7 } else { 3 };
                swipe(&mut h, phone, 1_000, (0.0, way), count, "to the edge");
                let cursor = h.cursor();
                let less = Phone { area: phone.area - 150, ..phone };
                less.keyboard_up(&mut h);
                less.assert_pointer_in_area(&h, &format!("zoomed {zoomed}, way {way}"));
                less.assert_covers(&h, less.area, "smaller");
                assert_eq!(h.cursor(), cursor, "the pointer itself stays");
            }
        }
    }
}

#[test]
fn a_move_while_the_keyboard_comes_up_ends_in_the_area() {
    for phone in [UPRIGHT, SIDEWAYS] {
        for zoomed in [false, true] {
            let mut h = phone.handler();
            if zoomed {
                zoom_to_2x(&mut h, phone);
            }
            h.touch_at(&touch(7, TouchPhase::Started, 600.0, 100.0), 1_000);
            for step in 1..=50u32 {
                let area = phone.window.1 - (phone.window.1 - phone.area) * step / 50;
                h.set_keyboard(phone.keyboard * step as f32 / 50.0, phone.keyboard, area);
                // The finger moves in the first half of the slide only.
                let y = 100.0 + 16.0 * f64::from(step.min(25));
                h.touch_at(&touch(7, TouchPhase::Moved, 600.0, y), 1_000 + 8 * u64::from(step));
            }
            phone.assert_pointer_in_area(&h, &format!("zoomed {zoomed}, came up"));
        }
    }
}
