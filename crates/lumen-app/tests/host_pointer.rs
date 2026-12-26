//! Trackpad mode against a Host whose desktop has another size than the Stream: where lumen thinks the Host's
//! pointer is must be where the Host has it, so the zoomed or slid picture shows it. The Host here places its
//! pointer as Sunshine does: a relative move goes by desktop pixels, an absolute position is on the Stream, and one
//! in the black bars around the desktop is held to the desktop.

use lumen_app::more_settings::TouchChoice;
use lumen_app::shell::touch::TouchTrackpad;
use lumen_decode::{ChromaFormat, ColorSpace, CpuFrame, CpuLayout, CpuPlane, FrameFormat};
use lumen_input::GestureMap;
use lumen_proto::input::{self as proto_input, InputPacket};
use lumen_render::{Placement, Rotation, ScalingMode};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

const SCALE: f64 = 3.0;

struct Host {
    desktop: (f64, f64),
    stream: (f64, f64),
    /// The pointer, in desktop pixels.
    pointer: (f64, f64),
    mouse_packets: usize,
}

impl Host {
    fn new(desktop: (u32, u32), stream: (u32, u32), pointer: (f64, f64)) -> Self {
        Host {
            desktop: (f64::from(desktop.0), f64::from(desktop.1)),
            stream: (f64::from(stream.0), f64::from(stream.1)),
            pointer,
            mouse_packets: 0,
        }
    }

    /// Stream pixels per desktop pixel, and the black bar on each side (Stream pixels).
    fn fitted(&self) -> (f64, (f64, f64)) {
        let ((dw, dh), (sw, sh)) = (self.desktop, self.stream);
        let scale = (sw / dw).min(sh / dh);
        (scale, ((sw - dw * scale) / 2.0, (sh - dh * scale) / 2.0))
    }

    /// A picture of the Stream: a plain desktop of this luma, its bars black but for a little noise, and the
    /// pointer.
    fn frame(&self, desktop: u8) -> CpuFrame {
        let (w, h) = (self.stream.0 as usize, self.stream.1 as usize);
        let (_, bar) = self.fitted();
        let (bx, by) = (bar.0.round() as usize, bar.1.round() as usize);
        let at = self.in_stream();
        let (px, py) = ((at.0 * w as f64) as usize, (at.1 * h as f64) as usize);
        let mut luma = vec![0u8; w * h];
        for (i, v) in luma.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            let on = (bx..w - bx).contains(&x) && (by..h - by).contains(&y);
            let pointer = (px..px + 20).contains(&x) && (py..py + 30).contains(&y);
            *v = match (on, pointer) {
                (true, true) => 235,
                (true, false) => desktop,
                _ => 16 + (i % 3) as u8,
            };
        }
        let chroma = CpuPlane {
            data: vec![128; w * h / 2],
            stride: w,
            width: w as u32 / 2,
            height: h as u32 / 2,
        };
        CpuFrame {
            format: FrameFormat {
                width: w as u32,
                height: h as u32,
                chroma: ChromaFormat::Yuv420,
                bit_depth: 8,
                color_space: ColorSpace::Bt709,
                full_range: false,
            },
            layout: CpuLayout::Nv12,
            planes: vec![
                CpuPlane { data: luma, stride: w, width: w as u32, height: h as u32 },
                chroma,
            ],
            pts: None,
        }
    }

    fn take(&mut self, packets: &[InputPacket]) {
        let relative = proto_input::mouse_motion_packets(1, 1)[0].bytes[..8].to_vec();
        let absolute = proto_input::mouse_position_packet(1, 1, 9, 9).bytes[..8].to_vec();
        for p in packets {
            let field = |i: usize| f64::from(i16::from_be_bytes([p.bytes[i], p.bytes[i + 1]]));
            let to = if p.bytes[..8] == relative[..] {
                (self.pointer.0 + field(8), self.pointer.1 + field(10))
            } else if p.bytes[..8] == absolute[..] {
                let (scale, bar) = self.fitted();
                let axis = |at: f64, of: f64, stream: f64, bar: f64| {
                    ((at / of).clamp(0.0, 1.0) * stream - bar) / scale
                };
                (
                    axis(field(8), field(14), self.stream.0, bar.0),
                    axis(field(10), field(16), self.stream.1, bar.1),
                )
            } else {
                continue;
            };
            self.mouse_packets += 1;
            self.pointer = (
                to.0.clamp(0.0, self.desktop.0 - 1.0),
                to.1.clamp(0.0, self.desktop.1 - 1.0),
            );
        }
    }

    /// Where the pointer is in the Stream's picture, as fractions of it.
    fn in_stream(&self) -> (f64, f64) {
        let (scale, bar) = self.fitted();
        (
            (self.pointer.0 * scale + bar.0) / self.stream.0,
            (self.pointer.1 * scale + bar.1) / self.stream.1,
        )
    }
}

/// A phone showing the Stream, and its Host.
struct Rig {
    window: (u32, u32),
    area: u32,
    fit: Placement,
    pad: TouchTrackpad,
    host: Host,
    time: u64,
}

impl Rig {
    fn new(window: (u32, u32), area: u32, host: Host) -> Self {
        let stream = (host.stream.0 as u32, host.stream.1 as u32);
        let fit = Placement::compute(stream, window, ScalingMode::Linear, Rotation::None);
        let mut pad = TouchTrackpad::for_choice(TouchChoice::Trackpad, GestureMap::default(), SCALE);
        pad.set_picture(Some(fit), window);
        pad.set_stream_size(Some(stream));
        Rig { window, area, fit, pad, host, time: 0 }
    }

    fn sideways(desktop: (u32, u32)) -> Self {
        // The iPhone of F81a1: Follow window asks for a Stream as large as the window.
        let host = Host::new(desktop, (2622, 1206), (100.0, 900.0));
        Rig::new((2622, 1206), 534, host)
    }

    /// The Stream shows: its first picture came.
    fn shows(&mut self, desktop: u8) {
        self.pad.see_frame(&self.host.frame(desktop));
        let packets: Vec<_> = self.pad.place_pointer().into_iter().collect();
        self.host.take(&packets);
    }

    fn touch(&mut self, id: u64, phase: TouchPhase, x: f64, y: f64) {
        self.time += 10;
        let touch = Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: PhysicalPosition::new(x, y),
            force: None,
            id,
        };
        let r = self.pad.touch_at(&touch, self.time);
        self.host.take(&r.packets);
    }

    /// `count` swipes of one finger, each 5 steps of `step` pixels.
    fn swipe(&mut self, step: (f64, f64), count: u32) {
        let (x, y) = (f64::from(self.window.0) / 2.0, 300.0);
        for _ in 0..count {
            self.time += 1000;
            self.touch(7, TouchPhase::Started, x, y);
            for i in 1..=5 {
                self.touch(7, TouchPhase::Moved, x + step.0 * f64::from(i), y + step.1 * f64::from(i));
            }
            self.touch(7, TouchPhase::Ended, x + step.0 * 5.0, y + step.1 * 5.0);
        }
    }

    /// Swipes until the Host's pointer is about there (desktop pixels).
    fn put_pointer(&mut self, to: (f64, f64)) {
        for _ in 0..200 {
            let (scale, _) = self.host.fitted();
            let at = self.host.pointer;
            let left = ((to.0 - at.0) * scale, (to.1 - at.1) * scale);
            if left.0.abs() < 12.0 && left.1.abs() < 12.0 {
                return;
            }
            self.swipe((left.0.clamp(-60.0, 60.0) / 5.0, left.1.clamp(-60.0, 60.0) / 5.0), 1);
        }
        panic!("the pointer is at {:?}, not {to:?}", self.host.pointer);
    }

    fn zoom_to_2x(&mut self) {
        let (x, y) = (f64::from(self.window.0) / 2.0, f64::from(self.window.1) / 2.0);
        self.time += 1000;
        for i in 0..=10 {
            let phase = if i == 0 { TouchPhase::Started } else { TouchPhase::Moved };
            let half = 100.0 + 10.0 * f64::from(i);
            self.touch(1, phase, x - half, y);
            self.touch(2, phase, x + half, y);
        }
        self.touch(1, TouchPhase::Ended, x - 200.0, y);
        self.touch(2, TouchPhase::Ended, x + 200.0, y);
        assert!((self.pad.zoom().factor() - 2.0).abs() < 1e-6);
    }

    /// The Soft keyboard shows (or hides) in steps, and the Host is told nothing.
    fn keyboard(&mut self, shows: bool) {
        for i in 1..=20u32 {
            let part = if shows { i } else { 20 - i };
            let area = self.window.1 - (self.window.1 - self.area) * part / 20;
            let goes_to = if shows { 209.0 } else { 0.0 };
            self.pad.set_keyboard(209.0 * part as f32 / 20.0, goes_to, area);
        }
    }

    /// The phone turned: the Stream starts again at another size, and `first` changes its first picture (of a
    /// desktop of luma `desktop`).
    fn turn(&mut self, window: (u32, u32), stream: (u32, u32), desktop: u8, first: impl Fn(&mut CpuFrame)) {
        self.window = window;
        self.area = window.1 * 534 / 1206;
        // The window turns first, with the old picture in it.
        let old = (self.host.stream.0 as u32, self.host.stream.1 as u32);
        let fit = |stream| Placement::compute(stream, window, ScalingMode::Linear, Rotation::None);
        self.pad.set_picture(Some(fit(old)), window);
        self.host.stream = (f64::from(stream.0), f64::from(stream.1));
        let mut frame = self.host.frame(desktop);
        first(&mut frame);
        self.pad.see_frame(&frame);
        self.fit = fit(stream);
        self.pad.set_picture(Some(self.fit), window);
        self.pad.set_stream_size(Some(stream));
        let packets: Vec<_> = self.pad.place_pointer().into_iter().collect();
        self.host.take(&packets);
    }

    fn assert_guess_is_right(&self, what: &str) {
        let (at, guess) = (self.host.in_stream(), self.pad.cursor().expect("a known pointer"));
        assert!(
            (at.0 - guess.0).abs() < 0.003 && (at.1 - guess.1).abs() < 0.003,
            "{what}: the Host's pointer is at {at:?}, lumen thinks {guess:?}"
        );
    }

    /// The Host's own pointer is drawn in the part of the window above the Keyboard toolbar.
    fn assert_pointer_in_area(&self, what: &str) {
        let (x, y, w, h) = self.pad.slide().rect(self.pad.zoom(), &self.fit, self.window);
        let at = self.host.in_stream();
        let (px, py) = (x + at.0 * w, y + at.1 * h);
        assert!(
            (-3.0..=f64::from(self.window.0) + 3.0).contains(&px)
                && (-3.0..=f64::from(self.area) + 3.0).contains(&py),
            "{what}: the Host's pointer is drawn at {px:.0},{py:.0}, out of view"
        );
    }
}

const WAYS: [(f64, f64); 4] = [(20.0, 6.0), (-20.0, 6.0), (20.0, -6.0), (-20.0, -6.0)];

#[test]
fn a_desktop_of_another_size_keeps_the_guess_right() {
    // Half and twice the Stream's size, in its shape (no black bars), and F81a1's, moved short of its bars.
    for (desktop, count) in [((1311, 603), 8), ((5244, 2412), 8), ((1920, 1080), 3)] {
        for way in WAYS {
            let what = format!("{desktop:?} {way:?}");
            let mut rig = Rig::sideways(desktop);
            for _ in 0..count {
                rig.swipe(way, 1);
                rig.assert_guess_is_right(&what);
            }
            rig.zoom_to_2x();
            let sent = rig.host.mouse_packets;
            rig.keyboard(true);
            rig.assert_pointer_in_area(&what);
            rig.keyboard(false);
            assert_eq!(rig.host.mouse_packets, sent, "the keyboard moves no pointer");
            rig.assert_guess_is_right(&what);
        }
    }
}

#[test]
fn a_pointer_that_never_moved_is_where_lumen_thinks() {
    for desktop in [(2622, 1206), (1920, 1080), (1080, 1920)] {
        for zoomed in [false, true] {
            let what = format!("{desktop:?} zoomed {zoomed}");
            let mut rig = Rig::sideways(desktop);
            rig.shows(120);
            rig.assert_guess_is_right(&what);
            if zoomed {
                rig.zoom_to_2x();
            }
            assert_eq!(rig.host.mouse_packets, 1, "{what}: put in place once");
            rig.keyboard(true);
            rig.shows(120);
            rig.assert_pointer_in_area(&what);
            rig.keyboard(false);
            rig.shows(120);
            assert_eq!(rig.host.mouse_packets, 1, "{what}: the keyboard moves no pointer");
        }
    }
}

#[test]
fn black_bars_hold_the_guess_as_the_host_holds_its_pointer() {
    // Bars left and right (F81a1's Host, and an upright desktop), and above and below.
    for desktop in [(1920, 1080), (1080, 1920), (3440, 1080)] {
        for way in WAYS {
            let what = format!("{desktop:?} {way:?}");
            let mut rig = Rig::sideways(desktop);
            rig.shows(120);
            for _ in 0..30 {
                rig.swipe(way, 1);
                rig.assert_guess_is_right(&what);
            }
            // Turning back moves the pointer at once: no way back through the bar first.
            let before = rig.host.pointer;
            rig.swipe((-way.0, -way.1), 1);
            let moved = (rig.host.pointer.0 - before.0).abs();
            assert!(moved > 50.0, "{what}: moved back by {moved}");
            rig.zoom_to_2x();
            rig.keyboard(true);
            rig.swipe(way, 10);
            rig.assert_guess_is_right(&what);
            rig.assert_pointer_in_area(&what);
        }
    }
}

#[test]
fn a_dark_edge_of_the_desktop_is_no_wall() {
    // The desktop fills the Stream and is black, but for a grey window in the middle that reaches from its top to
    // its bottom: it looks like bars until the pointer goes there.
    let mut rig = Rig::sideways((2622, 1206));
    let mut frame = rig.host.frame(16);
    for (i, v) in frame.planes[0].data.iter_mut().enumerate() {
        if (600..2022).contains(&(i % 2622)) {
            *v = 120;
        }
    }
    rig.pad.see_frame(&frame);
    rig.host.take(&rig.pad.place_pointer().into_iter().collect::<Vec<_>>());
    for _ in 0..20 {
        rig.swipe((20.0, 0.0), 1);
        rig.pad.see_frame(&rig.host.frame(16));
    }
    rig.assert_guess_is_right("dark edge");
    assert!(rig.pad.cursor().unwrap().0 > 0.99, "{:?}", rig.pad.cursor());
}

#[test]
fn a_pointer_nobody_sees_still_gets_to_a_dark_edge() {
    // As above, but no picture shows the pointer (hidden, or as dark as the desktop) until it is at the edge.
    let mut rig = Rig::sideways((2622, 1206));
    let mut frame = rig.host.frame(16);
    for (i, v) in frame.planes[0].data.iter_mut().enumerate() {
        *v = if (600..2022).contains(&(i % 2622)) { 120 } else { 16 };
    }
    rig.pad.see_frame(&frame);
    rig.host.take(&rig.pad.place_pointer().into_iter().collect::<Vec<_>>());
    for _ in 0..20 {
        rig.swipe((20.0, 0.0), 1);
        rig.pad.see_frame(&frame);
    }
    assert!(rig.host.in_stream().0 > 0.99, "{:?}", rig.host.in_stream());
    // One picture that shows it puts the guess right, with no move.
    rig.pad.see_frame(&rig.host.frame(16));
    rig.assert_guess_is_right("seen at last");
}

#[test]
fn bars_that_come_while_the_stream_shows_are_found() {
    let mut rig = Rig::sideways((2622, 1206));
    rig.shows(120);
    // The Host's desktop takes another shape.
    rig.host.desktop = (1920.0, 1080.0);
    rig.host.pointer = (960.0, 540.0);
    let frame = rig.host.frame(120);
    for _ in 0..240 {
        rig.pad.see_frame(&frame);
    }
    rig.swipe((20.0, 6.0), 30);
    rig.assert_guess_is_right("another shape");
}

#[test]
fn a_stream_that_comes_back_at_another_size_puts_the_pointer_where_lumen_thinks() {
    let mut rig = Rig::sideways((1920, 1080));
    rig.shows(120);
    rig.swipe((20.0, 6.0), 8);
    // The phone turned: a Stream of another shape, so with other bars.
    let mut host = Host::new((1920, 1080), (2622, 1476), rig.host.pointer);
    host.mouse_packets = rig.host.mouse_packets;
    rig.host = host;
    rig.window = (1206, 2622);
    rig.fit = Placement::compute((2622, 1476), rig.window, ScalingMode::Linear, Rotation::None);
    rig.pad.see_frame(&rig.host.frame(120));
    rig.pad.set_picture(Some(rig.fit), rig.window);
    rig.pad.set_stream_size(Some((2622, 1476)));
    let sent = rig.host.mouse_packets;
    rig.shows(120);
    assert_eq!(rig.host.mouse_packets, sent + 1);
    rig.assert_guess_is_right("turned");
}

/// The iPhone of T156: the window and the Stream, upright and sideways.
const UPRIGHT: ((u32, u32), (u32, u32)) = ((1206, 2622), (2622, 1476));
const SIDEWAYS: ((u32, u32), (u32, u32)) = ((2622, 1206), (2622, 1206));

#[test]
fn turning_the_phone_leaves_the_hosts_pointer_where_it_is() {
    let black = |f: &mut CpuFrame| f.planes[0].data.fill(16);
    let as_it_is = |_: &mut CpuFrame| {};
    // T156's desktop (bars left and right), one with bars above and below, one with none sideways only.
    for desktop in [(1280, 1024), (3200, 900), (2622, 1206)] {
        for at in [(0.98, 0.01), (0.2, 0.7)] {
            // The first picture after the turn: as usual, all black, or a dark desktop with only the pointer on it.
            for (kind, luma) in [("light", 120), ("black", 120), ("dark", 16)] {
                let what = format!("{desktop:?} {at:?} {kind}");
                let mut rig = Rig::sideways(desktop);
                rig.shows(120);
                // T156's place, near a corner, and one further in.
                let (w, h) = rig.host.desktop;
                rig.put_pointer((w * at.0, h * at.1));
                let before = rig.host.pointer;
                for (window, stream) in [UPRIGHT, SIDEWAYS, UPRIGHT, SIDEWAYS] {
                    let sent = rig.host.mouse_packets;
                    if kind == "black" {
                        rig.turn(window, stream, luma, black);
                    } else {
                        rig.turn(window, stream, luma, as_it_is);
                    }
                    assert_eq!(rig.host.mouse_packets, sent + 1, "{what}");
                    let now = rig.host.pointer;
                    assert!(
                        (now.0 - before.0).abs() <= 2.0 && (now.1 - before.1).abs() <= 2.0,
                        "{what}: turned to {window:?}, the Host's pointer went from {before:?} to {now:?}"
                    );
                    rig.assert_guess_is_right(&what);
                }
            }
        }
    }
}

#[test]
fn a_zoomed_picture_still_shows_the_pointer_after_a_turn() {
    for desktop in [(1280, 1024), (3200, 900)] {
        for way in [WAYS[0], WAYS[3]] {
            // With the Soft keyboard up, and without, there with the pointer just short of moving the picture too.
            for (keyboard, swipes) in [(true, 9), (false, 9), (false, 5)] {
                let what = format!("{desktop:?} {way:?} keyboard {keyboard}, {swipes} swipes");
                let mut rig = Rig::sideways(desktop);
                rig.shows(120);
                rig.zoom_to_2x();
                if keyboard {
                    rig.keyboard(true);
                } else {
                    rig.area = rig.window.1;
                }
                rig.swipe(way, swipes);
                rig.assert_pointer_in_area(&what);
                for (window, stream) in [UPRIGHT, SIDEWAYS] {
                    rig.turn(window, stream, 120, |_| {});
                    if keyboard {
                        rig.pad.set_keyboard(209.0, 209.0, rig.area);
                    } else {
                        rig.area = window.1;
                    }
                    rig.assert_guess_is_right(&what);
                    rig.assert_pointer_in_area(&what);
                }
            }
        }
    }
}

#[test]
fn a_desktop_that_takes_the_streams_shape_on_a_turn_has_no_bars() {
    // Apollo makes a display of the new size: what the old bars foretell is not there.
    let mut rig = Rig::sideways((1280, 1024));
    rig.shows(120);
    rig.swipe((20.0, 6.0), 12);
    rig.host.desktop = (2622.0, 1476.0);
    rig.turn(UPRIGHT.0, UPRIGHT.1, 120, |_| {});
    rig.swipe((40.0, 0.0), 30);
    rig.assert_guess_is_right("another desktop");
    assert!(rig.host.in_stream().0 > 0.99, "{:?}", rig.host.in_stream());
}

#[test]
fn only_trackpad_mode_puts_the_pointer_somewhere_by_itself() {
    for choice in [TouchChoice::Direct, TouchChoice::Passthrough] {
        let mut rig = Rig::sideways((1920, 1080));
        rig.pad = TouchTrackpad::for_choice(choice, GestureMap::default(), SCALE);
        rig.pad.set_picture(Some(rig.fit), rig.window);
        rig.pad.set_stream_size(Some((2622, 1206)));
        rig.shows(120);
        assert_eq!(rig.host.mouse_packets, 0, "{choice:?}");
    }
}
