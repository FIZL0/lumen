//! The phone Stream screen while the Soft keyboard is up: the Host's picture slides, at the same size, into the
//! window above the Keyboard toolbar, with the Host's pointer in the middle as far as the picture's edges allow;
//! touches land where it is drawn, the Host is sent nothing for it, and hiding the keyboard brings the earlier
//! view back.

use lumen_app::more_settings::TouchChoice;
use lumen_app::shell::touch::{StreamView, TouchResult, TouchTrackpad};
use lumen_input::GestureMap;
use lumen_proto::input as proto_input;
use lumen_render::{Placement, Rotation, ScalingMode, Slide};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

const SCALE: f64 = 3.0;
/// The Keyboard toolbar's height, in points.
const TOOLBAR: f32 = 44.0;

/// A phone held one way: its window in pixels, its Soft keyboard's height in points and the Stream's size.
#[derive(Clone, Copy, Debug)]
struct Phone {
    window: (u32, u32),
    keyboard: f32,
    stream: (u32, u32),
}

/// A Stream turned upright, as Portrait mode asks for it: it fills the window.
const UPRIGHT: Phone = Phone {
    window: (1179, 2556),
    keyboard: 336.0,
    stream: (1180, 2556),
};
const SIDEWAYS: Phone = Phone {
    window: (2556, 1179),
    keyboard: 209.0,
    stream: (1920, 1080),
};

impl Phone {
    fn fit(self) -> Placement {
        Placement::compute(self.stream, self.window, ScalingMode::Linear, Rotation::None)
    }

    /// The pixels above the Keyboard toolbar on a Soft keyboard `height` points high.
    fn area(self, height: f32) -> u32 {
        self.window.1 - ((height + TOOLBAR) * SCALE as f32) as u32
    }

    fn handler(self, choice: TouchChoice) -> TouchTrackpad {
        let mut h = TouchTrackpad::for_choice(choice, GestureMap::default(), SCALE);
        h.set_stream_size(Some(self.stream));
        h.set_picture(Some(self.fit()), self.window);
        h
    }

    fn keyboard_at(self, h: &mut TouchTrackpad, height: f32, goes_to: f32) {
        h.set_keyboard(height, goes_to, self.area(height));
    }

    fn keyboard_up(self, h: &mut TouchTrackpad) {
        self.keyboard_at(h, self.keyboard, self.keyboard);
    }

    fn placement(self, h: &TouchTrackpad) -> Placement {
        h.slide().apply(h.zoom(), self.fit(), self.window)
    }

    /// The picture as large as it is drawn, in window pixels (x, y, width, height).
    fn rect(self, h: &TouchTrackpad) -> (f64, f64, f64, f64) {
        h.slide().rect(h.zoom(), &self.fit(), self.window)
    }

    /// Where the point `at` (fractions of the picture) is drawn.
    fn drawn(self, h: &TouchTrackpad, at: (f64, f64)) -> (f64, f64) {
        let (x, y, w, hh) = self.rect(h);
        (x + at.0 * w, y + at.1 * hh)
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

fn feed(h: &mut TouchTrackpad, events: &[(u64, Touch)]) -> TouchResult {
    let mut all = TouchResult::default();
    for (t, ev) in events {
        let r = h.touch_at(ev, *t);
        all.packets.extend(r.packets);
        all.zoomed |= r.zoomed;
    }
    all
}

/// Two fingers about the middle of the window spread to twice their distance: zooms to 2x.
fn pinch_to_2x(h: &mut TouchTrackpad, phone: Phone) {
    let (cx, cy) = (
        f64::from(phone.window.0) / 2.0,
        f64::from(phone.window.1) / 2.0,
    );
    let mut events = Vec::new();
    for step in 0..=10 {
        let half = 100.0 + 10.0 * step as f64;
        let phase = if step == 0 {
            TouchPhase::Started
        } else {
            TouchPhase::Moved
        };
        events.push((10 * step, touch(1, phase, cx - half, cy)));
        events.push((10 * step, touch(2, phase, cx + half, cy)));
    }
    events.push((110, touch(1, TouchPhase::Ended, cx - 200.0, cy)));
    events.push((110, touch(2, TouchPhase::Ended, cx + 200.0, cy)));
    feed(h, &events);
    assert!((h.zoom().factor() - 2.0).abs() < 1e-6, "{:?}", h.zoom());
}

/// Swipes one finger down until the pointer is `low` of the way down the picture.
fn pointer_down_to(h: &mut TouchTrackpad, phone: Phone, low: f64) {
    let (x, top) = (f64::from(phone.window.0) / 2.0, 200.0);
    let mut t = 1000;
    for _ in 0..500 {
        let mut events = vec![(t, touch(7, TouchPhase::Started, x, top))];
        for step in 1..=5 {
            events.push((t + 10 * step, touch(7, TouchPhase::Moved, x, top + 20.0 * step as f64)));
        }
        events.push((t + 60, touch(7, TouchPhase::Ended, x, top + 100.0)));
        feed(h, &events);
        if h.cursor().is_some_and(|c| c.1 >= low) {
            return;
        }
        t += 1000;
    }
    panic!("the pointer never got to {low}: {:?}", h.cursor());
}

/// The picture covers the area, or is centred in it when it is smaller.
fn assert_held(phone: Phone, h: &TouchTrackpad, area: f64, what: &str) {
    let (_, y, _, hh) = phone.rect(h);
    if hh <= area {
        assert!((y + hh / 2.0 - area / 2.0).abs() <= 1.0, "{what}: not centred at {y}");
    } else {
        assert!(y <= 1e-6 && y + hh >= area - 1e-6, "{what}: a gap, {y} to {}", y + hh);
    }
}

#[test]
fn a_low_pointer_is_drawn_in_the_middle_of_the_area_above_the_toolbar() {
    for phone in [UPRIGHT, SIDEWAYS] {
        for zoomed in [false, true] {
            for low in [0.6, 0.98] {
                let what = format!("{phone:?} zoomed {zoomed} pointer {low}");
                let mut h = phone.handler(TouchChoice::Trackpad);
                if zoomed {
                    pinch_to_2x(&mut h, phone);
                }
                pointer_down_to(&mut h, phone, low);
                let cursor = h.cursor().unwrap();
                let before = phone.rect(&h);
                phone.keyboard_up(&mut h);
                let area = f64::from(phone.area(phone.keyboard));
                let (_, y) = phone.drawn(&h, cursor);
                assert!(y >= 0.0 && y <= area, "{what}: {y} is outside 0 to {area}");
                assert_held(phone, &h, area, &what);
                let after = phone.rect(&h);
                assert_eq!((before.2, before.3), (after.2, after.3), "{what}: resized");
                // In the middle, but where the picture's lower edge is on the toolbar already.
                let at_edge = (after.1 + after.3 - area).abs() < 1e-6;
                assert!((y - area / 2.0).abs() <= 1.0 || at_edge, "{what}: at {y} of {area}");
                if low == 0.6 {
                    assert!(!at_edge, "{what}: the edges allow the middle here");
                }
                assert_eq!(h.cursor(), Some(cursor), "{what}");
            }
        }
    }
}

#[test]
fn zoomed_in_a_pointer_at_the_side_goes_to_the_middle_too() {
    let phone = SIDEWAYS;
    let mut h = phone.handler(TouchChoice::Direct);
    pinch_to_2x(&mut h, phone);
    let tap = (1700.0, 900.0);
    feed(
        &mut h,
        &[
            (2000, touch(3, TouchPhase::Started, tap.0, tap.1)),
            (2050, touch(3, TouchPhase::Ended, tap.0, tap.1)),
        ],
    );
    let cursor = h.cursor().expect("Direct touch put the pointer there");
    let at = phone.drawn(&h, cursor);
    assert!((at.0 - tap.0).abs() < 1.5 && (at.1 - tap.1).abs() < 1.5, "{at:?}");
    phone.keyboard_up(&mut h);
    let at = phone.drawn(&h, cursor);
    assert!((at.0 - 1278.0).abs() < 1.0, "{at:?}");
    assert!((at.1 - f64::from(phone.area(phone.keyboard)) / 2.0).abs() < 1.0, "{at:?}");
}

#[test]
fn a_picture_smaller_than_the_area_is_centred_in_it() {
    // A wide Host desktop across the upright window: 663 pixels high.
    let phone = Phone {
        stream: (1920, 1080),
        ..UPRIGHT
    };
    let mut h = phone.handler(TouchChoice::Trackpad);
    phone.keyboard_up(&mut h);
    let p = phone.placement(&h);
    let area = phone.area(phone.keyboard);
    assert_eq!((p.x, p.width, p.height), (0, 1179, 663));
    assert!((p.y + p.height / 2).abs_diff(area / 2) <= 1, "{p:?} in {area}");
}

#[test]
fn with_no_known_pointer_the_middle_of_what_was_shown_goes_to_the_middle() {
    for phone in [UPRIGHT, SIDEWAYS] {
        let mut h = phone.handler(TouchChoice::Trackpad);
        assert_eq!(h.cursor(), None);
        phone.keyboard_up(&mut h);
        let (_, y) = phone.drawn(&h, (0.5, 0.5));
        let area = f64::from(phone.area(phone.keyboard));
        assert!((y - area / 2.0).abs() < 1.0, "{phone:?}: {y} of {area}");
    }
}

#[test]
fn a_direct_touch_lands_where_the_slid_picture_is_drawn() {
    for phone in [UPRIGHT, SIDEWAYS] {
        for zoomed in [false, true] {
            let mut h = phone.handler(TouchChoice::Direct);
            if zoomed {
                pinch_to_2x(&mut h, phone);
            }
            phone.keyboard_up(&mut h);
            let (x, y, w, hh) = phone.rect(&h);
            // The finger on this point of the picture.
            let at = (
                (f64::from(phone.window.0) * 0.6 - x) / w,
                (f64::from(phone.area(phone.keyboard)) * 0.7 - y) / hh,
            );
            let finger = phone.drawn(&h, at);
            let out = feed(
                &mut h,
                &[(5000, touch(3, TouchPhase::Started, finger.0, finger.1))],
            );
            let got = &out.packets[0].bytes;
            let field = |i: usize| f64::from(i16::from_be_bytes([got[i], got[i + 1]]));
            // x, y, unused, then the size they are on.
            let (px, py) = (field(8), field(10));
            assert!((px - at.0 * w).abs() <= 2.0, "{phone:?} {zoomed}: {px}, want {}", at.0 * w);
            assert!((py - at.1 * hh).abs() <= 2.0, "{phone:?} {zoomed}: {py}, want {}", at.1 * hh);
            let ((mx, my), (mw, mh)) = StreamView::from(phone.placement(&h)).map(finger);
            let clamp = |v: f64| v as i16;
            assert_eq!(
                got,
                &proto_input::mouse_position_packet(clamp(mx), clamp(my), clamp(mw), clamp(mh))
                    .bytes
            );
        }
    }
}

#[test]
fn the_picture_slides_with_the_keyboard_and_hiding_brings_the_view_back() {
    for phone in [UPRIGHT, SIDEWAYS] {
        for zoomed in [false, true] {
            let mut h = phone.handler(TouchChoice::Trackpad);
            if zoomed {
                pinch_to_2x(&mut h, phone);
            }
            pointer_down_to(&mut h, phone, 0.9);
            let before = phone.placement(&h);
            let zoom = h.zoom();
            let mut last = phone.rect(&h).1;
            let start = last;
            let full = phone.keyboard;
            for step in 1..=50 {
                phone.keyboard_at(&mut h, full * step as f32 / 50.0, full);
                let y = phone.rect(&h).1;
                assert!(y <= last + 1e-6 && last - y < 80.0, "{phone:?} {zoomed}: {last} to {y}");
                last = y;
            }
            assert!(start - last > 100.0, "{phone:?} {zoomed}: {start} to {last}");
            // Halfway down it turns round and goes up again: no jump.
            for step in (25..50).rev() {
                phone.keyboard_at(&mut h, full * step as f32 / 50.0, 0.0);
            }
            let half = phone.rect(&h).1;
            assert!(half > last && half < start, "{phone:?} {zoomed}: {half}");
            phone.keyboard_at(&mut h, full / 2.0, full);
            assert!((phone.rect(&h).1 - half).abs() < 1e-6);
            for step in (0..25).rev() {
                phone.keyboard_at(&mut h, full * step as f32 / 50.0, 0.0);
            }
            assert_eq!(h.slide(), Slide::NONE);
            assert_eq!(h.zoom(), zoom);
            assert_eq!(phone.placement(&h), before);
        }
    }
}

#[test]
fn height_0_changes_nothing() {
    for phone in [UPRIGHT, SIDEWAYS] {
        let mut h = phone.handler(TouchChoice::Trackpad);
        pointer_down_to(&mut h, phone, 0.9);
        let before = phone.placement(&h);
        phone.keyboard_at(&mut h, 0.0, 0.0);
        assert_eq!(phone.placement(&h), before);
        assert_eq!(before, phone.fit());
    }
}

#[test]
fn a_rotation_works_the_area_out_again() {
    let wide = SIDEWAYS;
    let tall = Phone {
        stream: wide.stream,
        ..UPRIGHT
    };
    let mut h = tall.handler(TouchChoice::Trackpad);
    pointer_down_to(&mut h, tall, 0.7);
    let cursor = h.cursor().unwrap();
    tall.keyboard_up(&mut h);
    h.set_picture(Some(wide.fit()), wide.window);
    wide.keyboard_up(&mut h);
    let area = f64::from(wide.area(wide.keyboard));
    let (_, y) = wide.drawn(&h, cursor);
    assert_held(wide, &h, area, "turned");
    let (_, top, _, height) = wide.rect(&h);
    let at_edge = (top + height - area).abs() < 1e-6;
    assert!((y - area / 2.0).abs() < 1.0 || (at_edge && y < area), "{y} of {area}");
    // And back upright.
    h.set_picture(Some(tall.fit()), tall.window);
    tall.keyboard_up(&mut h);
    assert_held(tall, &h, f64::from(tall.area(tall.keyboard)), "turned back");
}

#[test]
fn a_rotation_finds_a_pointer_that_moved_with_the_keyboard_up() {
    let wide = SIDEWAYS;
    let tall = Phone {
        stream: wide.stream,
        ..UPRIGHT
    };
    let mut h = tall.handler(TouchChoice::Trackpad);
    tall.keyboard_up(&mut h);
    pointer_down_to(&mut h, tall, 0.6);
    h.set_picture(Some(wide.fit()), wide.window);
    wide.keyboard_up(&mut h);
    let (_, y) = wide.drawn(&h, h.cursor().unwrap());
    let middle = f64::from(wide.area(wide.keyboard)) / 2.0;
    assert!((y - middle).abs() < 1.0, "{y}, want {middle}");
}

#[test]
fn a_turn_that_starts_the_stream_again_at_another_size_keeps_the_pointer() {
    // Follow window asks for a Stream of another shape once the phone is turned, with no frame in between.
    let wide = Phone { stream: (2556, 1178), ..SIDEWAYS };
    let tall = Phone { stream: (2556, 1438), ..UPRIGHT };
    let mut h = tall.handler(TouchChoice::Trackpad);
    pointer_down_to(&mut h, tall, 0.9);
    let cursor = h.cursor().unwrap();
    h.set_picture(None, (0, 0));
    h.set_stream_size(None);
    h.set_picture(Some(wide.fit()), wide.window);
    h.set_stream_size(Some(wide.stream));
    assert_eq!(h.cursor(), Some(cursor));
    wide.keyboard_up(&mut h);
    let area = f64::from(wide.area(wide.keyboard));
    let (_, y) = wide.drawn(&h, cursor);
    assert!(y >= 0.0 && y <= area, "{y} is outside 0 to {area}");
}

#[test]
fn a_picture_turned_another_way_keeps_the_pointer_at_its_place_in_the_stream() {
    let phone = Phone { stream: (1920, 1080), ..UPRIGHT };
    let turned = |by| Placement::compute(phone.stream, phone.window, ScalingMode::Linear, by);
    let mut h = phone.handler(TouchChoice::Trackpad);
    pointer_down_to(&mut h, phone, 0.9);
    let (u, v) = h.cursor().unwrap();
    let near = |h: &TouchTrackpad, want: (f64, f64)| {
        let got = h.cursor().unwrap();
        assert!((got.0 - want.0).abs() + (got.1 - want.1).abs() < 1e-9, "{got:?}, want {want:?}");
    };
    // Turned clockwise, the Stream's lower edge is the picture's left one.
    h.set_picture(Some(turned(Rotation::Cw90)), phone.window);
    near(&h, (1.0 - v, u));
    h.set_picture(Some(turned(Rotation::Ccw90)), phone.window);
    near(&h, (v, 1.0 - u));
    h.set_picture(Some(turned(Rotation::Half)), phone.window);
    near(&h, (1.0 - u, 1.0 - v));
    h.set_picture(Some(turned(Rotation::None)), phone.window);
    near(&h, (u, v));
}

#[test]
fn a_passed_through_touch_lands_where_the_slid_picture_is_drawn() {
    let phone = SIDEWAYS;
    let mut h = phone.handler(TouchChoice::Passthrough);
    phone.keyboard_up(&mut h);
    let finger = (1500.0, 300.0);
    let (x, y, w, hh) = phone.rect(&h);
    let out = feed(&mut h, &[(0, touch(3, TouchPhase::Started, finger.0, finger.1))]);
    let want = proto_input::touch_packet(&proto_input::TouchEvent {
        phase: proto_input::TouchPhase::Down,
        pointer_id: 0,
        x: ((finger.0 - x) / w) as f32,
        y: ((finger.1 - y.round()) / hh) as f32,
        pressure_or_distance: 0.0,
        contact_area_major: 0.0,
        contact_area_minor: 0.0,
        rotation: proto_input::ROTATION_UNKNOWN,
    });
    // Big enough a slide to tell the slid picture from the one in the full window.
    assert!(y < -100.0, "{y}");
    assert_eq!(out.packets.len(), 1);
    assert_eq!(out.packets[0].bytes, want.bytes);
}

#[test]
fn panning_with_the_keyboard_up_still_moves_the_picture() {
    let phone = SIDEWAYS;
    let mut h = phone.handler(TouchChoice::Trackpad);
    pinch_to_2x(&mut h, phone);
    phone.keyboard_up(&mut h);
    let before = phone.rect(&h);
    // Two fingers spread a little, then move up together in small steps.
    let mut events = vec![
        (3000, touch(1, TouchPhase::Started, 1200.0, 300.0)),
        (3000, touch(2, TouchPhase::Started, 1400.0, 300.0)),
        (3010, touch(2, TouchPhase::Moved, 1600.0, 300.0)),
        (3020, touch(2, TouchPhase::Moved, 1400.0, 300.0)),
    ];
    for step in 1..=200 {
        let y = 300.0 - 0.5 * step as f64;
        events.push((3020 + step, touch(1, TouchPhase::Moved, 1200.0, y)));
        events.push((3020 + step, touch(2, TouchPhase::Moved, 1400.0, y)));
    }
    let out = feed(&mut h, &events);
    assert!(out.zoomed && out.packets.is_empty(), "{:?}", out.packets);
    let after = phone.rect(&h);
    assert!((before.1 - after.1 - 100.0).abs() < 2.0, "{before:?} {after:?}");
}
