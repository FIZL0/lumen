//! Pinch to zoom on the phone Stream screen: two fingers pinching zoom and pan the picture and send the
//! Host nothing, while taps and two-finger scrolls still reach it; Direct touch lands on the zoomed picture;
//! the Fit picture action goes back to the fit. Ends with a headless render of a 1920x1080 Stream in an
//! upright iPhone 15 Pro window (1179x2556) zoomed 3x.

use lumen_app::more_settings::TouchChoice;
use lumen_app::shell::touch::{StreamView, TouchResult, TouchTrackpad};
use lumen_input::GestureMap;
use lumen_proto::input::{self as proto_input, MouseButton};
use lumen_render::{Placement, Rotation, ScalingMode, Zoom};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

/// An upright iPhone 15 Pro window, 3 pixels per point.
const WINDOW: (u32, u32) = (1179, 2556);
const SCALE: f64 = 3.0;
const STREAM: (u32, u32) = (1920, 1080);

fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
    Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    }
}

/// A wide Host desktop fitted across the upright window: 1179x663 at y 946.
fn fit() -> Placement {
    Placement::compute(STREAM, WINDOW, ScalingMode::Linear, Rotation::None)
}

fn handler(choice: TouchChoice) -> TouchTrackpad {
    let mut h = TouchTrackpad::for_choice(choice, GestureMap::default(), SCALE);
    h.set_picture(Some(fit()), WINDOW);
    h
}

/// Feeds the updates (time ms, touch), gathering what they ask for.
fn feed(h: &mut TouchTrackpad, events: &[(u64, Touch)]) -> TouchResult {
    let mut all = TouchResult::default();
    for (t, ev) in events {
        let r = h.touch_at(ev, *t);
        all.packets.extend(r.packets);
        all.actions.extend(r.actions);
        all.zoomed |= r.zoomed;
    }
    all
}

/// Two fingers about the window's centre spreading from `from` to `to` pixels apart, in 10 steps, then
/// lifting: a pinch out (`to > from`) or in.
fn pinch(start_ms: u64, from: f64, to: f64) -> Vec<(u64, Touch)> {
    let (cx, cy) = (589.5, 1278.0);
    let mut events = vec![
        (start_ms, touch(1, TouchPhase::Started, cx - from / 2.0, cy)),
        (start_ms, touch(2, TouchPhase::Started, cx + from / 2.0, cy)),
    ];
    for step in 1..=10 {
        let spread = from + (to - from) * step as f64 / 10.0;
        let t = start_ms + 10 * step;
        events.push((t, touch(1, TouchPhase::Moved, cx - spread / 2.0, cy)));
        events.push((t, touch(2, TouchPhase::Moved, cx + spread / 2.0, cy)));
    }
    let t = start_ms + 120;
    events.push((t, touch(1, TouchPhase::Ended, cx - to / 2.0, cy)));
    events.push((t, touch(2, TouchPhase::Ended, cx + to / 2.0, cy)));
    events
}

#[test]
fn pinching_out_zooms_in_and_sends_the_host_nothing() {
    for choice in [TouchChoice::Trackpad, TouchChoice::Direct] {
        let mut h = handler(choice);
        let out = feed(&mut h, &pinch(0, 200.0, 600.0));
        assert!(
            beyond_pointer(choice, &out).is_empty(),
            "{choice:?}: {:?}",
            out.packets
        );
        assert!(out.actions.is_empty(), "{choice:?}");
        // 200 -> 600 pixels apart: three times the size.
        assert!(
            (h.zoom().factor() - 3.0).abs() < 1e-6,
            "{choice:?}: {:?}",
            h.zoom()
        );
        // Pinching back in past the fit lands on the fit.
        let out = feed(&mut h, &pinch(1000, 600.0, 100.0));
        assert!(out.zoomed, "{choice:?}");
        assert!(
            beyond_pointer(choice, &out).is_empty(),
            "{choice:?}: {:?}",
            out.packets
        );
        assert_eq!(h.zoom(), Zoom::FIT, "{choice:?}");
    }
}

/// The packets a pinch sent the Host, but for the pointer moving to the first finger as it lands in Direct
/// touch (before a second finger can come): no click and no scroll may be among them.
fn beyond_pointer(choice: TouchChoice, out: &TouchResult) -> Vec<proto_input::InputPacket> {
    let position = proto_input::mouse_position_packet(0, 0, 1, 1);
    out.packets
        .iter()
        .filter(|p| choice == TouchChoice::Trackpad || p.bytes[..8] != position.bytes[..8])
        .cloned()
        .collect()
}

#[test]
fn moving_the_pinching_fingers_pans_the_picture() {
    let mut h = handler(TouchChoice::Trackpad);
    let mut events = pinch(0, 200.0, 600.0);
    // Keep the fingers down after the pinch and drag them 300 pixels right.
    events.truncate(events.len() - 2);
    for step in 1..=10 {
        let dx = 30.0 * step as f64;
        let t = 200 + 10 * step;
        events.push((t, touch(1, TouchPhase::Moved, 289.5 + dx, 1278.0)));
        events.push((t, touch(2, TouchPhase::Moved, 889.5 + dx, 1278.0)));
    }
    let before = Zoom::new(3.0, (0.5, 0.5)).rect(&fit(), WINDOW);
    let out = feed(&mut h, &events);
    assert!(out.packets.is_empty(), "{:?}", out.packets);
    let after = h.zoom().rect(&fit(), WINDOW);
    assert!(
        (after.0 - before.0 - 300.0).abs() < 1e-6,
        "{before:?} {after:?}"
    );
    // Up and down the 3x picture is still shorter than the window: it stays centred.
    assert!((after.1 - before.1).abs() < 1e-6);
}

#[test]
fn two_fingers_side_by_side_still_scroll_the_host() {
    let mut h = handler(TouchChoice::Trackpad);
    let mut events = vec![
        (0, touch(1, TouchPhase::Started, 400.0, 1000.0)),
        (0, touch(2, TouchPhase::Started, 700.0, 1000.0)),
    ];
    for step in 1..=20 {
        let y = 1000.0 + 15.0 * step as f64;
        let t = 10 * step;
        events.push((t, touch(1, TouchPhase::Moved, 400.0, y)));
        events.push((t, touch(2, TouchPhase::Moved, 700.0, y)));
    }
    let out = feed(&mut h, &events);
    assert!(!out.zoomed);
    assert_eq!(h.zoom(), Zoom::FIT);
    // Fingers moving down scroll up: positive wheel amounts.
    let scroll = proto_input::scroll_packet(1);
    let up: i32 = out
        .packets
        .iter()
        .filter(|p| p.bytes[..8] == scroll.bytes[..8])
        .map(|p| i32::from(i16::from_be_bytes([p.bytes[8], p.bytes[9]])))
        .sum();
    assert!(up > 0, "{:?}", out.packets);
}

#[test]
fn taps_still_click_after_a_pinch() {
    let mut h = handler(TouchChoice::Trackpad);
    feed(&mut h, &pinch(0, 200.0, 600.0));
    let out = feed(
        &mut h,
        &[
            (1000, touch(5, TouchPhase::Started, 600.0, 1200.0)),
            (1080, touch(5, TouchPhase::Ended, 600.0, 1200.0)),
        ],
    );
    assert_eq!(
        out.packets,
        vec![
            proto_input::mouse_button_packet(MouseButton::Left, true),
            proto_input::mouse_button_packet(MouseButton::Left, false),
        ]
    );
    // A two-finger tap still right-clicks.
    let out = feed(
        &mut h,
        &[
            (2000, touch(6, TouchPhase::Started, 500.0, 1200.0)),
            (2000, touch(7, TouchPhase::Started, 700.0, 1200.0)),
            (2080, touch(6, TouchPhase::Ended, 500.0, 1200.0)),
            (2080, touch(7, TouchPhase::Ended, 700.0, 1200.0)),
        ],
    );
    assert_eq!(
        out.packets,
        vec![
            proto_input::mouse_button_packet(MouseButton::Right, true),
            proto_input::mouse_button_packet(MouseButton::Right, false),
        ]
    );
}

#[test]
fn direct_touch_lands_on_the_zoomed_picture() {
    let mut h = handler(TouchChoice::Direct);
    feed(&mut h, &pinch(0, 200.0, 600.0));
    // Zoomed 3x about the centre, the window's left edge shows the picture one third across.
    let zoomed = h.zoom().apply(fit(), WINDOW);
    let view = StreamView::from(zoomed);
    let ((x, y), (w, h_)) = view.map((0.0, 1278.0));
    assert!((x / w - 1.0 / 3.0).abs() < 1e-3, "{x} of {w}");
    assert!(
        (w - 3537.0).abs() < 0.5 && (h_ - 1989.0).abs() < 0.5,
        "{w} x {h_}"
    );
    assert!((y - (1278.0 - 283.0)).abs() < 0.5, "{y}");
    let out = feed(
        &mut h,
        &[
            (1000, touch(5, TouchPhase::Started, 0.0, 1278.0)),
            (1080, touch(5, TouchPhase::Ended, 0.0, 1278.0)),
        ],
    );
    let to16 = |v: f64| v as i16;
    let at = proto_input::mouse_position_packet(to16(x), to16(y), to16(w), to16(h_));
    assert_eq!(out.packets.first(), Some(&at), "{:?}", out.packets);
    assert!(
        out.packets
            .contains(&proto_input::mouse_button_packet(MouseButton::Left, true))
    );
}

#[test]
fn fit_picture_goes_back_to_the_fit() {
    let mut h = handler(TouchChoice::Direct);
    feed(&mut h, &pinch(0, 200.0, 600.0));
    assert!(!h.zoom().is_fit());
    h.fit_picture();
    assert_eq!(h.zoom(), Zoom::FIT);
    // A tap at the window's left edge is the picture's left edge again.
    let out = feed(
        &mut h,
        &[
            (1000, touch(5, TouchPhase::Started, 0.0, 1278.0)),
            (1080, touch(5, TouchPhase::Ended, 0.0, 1278.0)),
        ],
    );
    assert_eq!(
        out.packets.first(),
        Some(&proto_input::mouse_position_packet(0, 332, 1179, 663))
    );
}

#[test]
fn touch_passthrough_gives_pinches_to_the_host() {
    let mut h = handler(TouchChoice::Passthrough);
    let out = feed(&mut h, &pinch(0, 200.0, 600.0));
    assert!(!out.zoomed);
    assert_eq!(h.zoom(), Zoom::FIT);
    // Two downs, twenty moves, two ups: every finger update reaches the Host.
    assert_eq!(out.packets.len(), 24);
}

#[test]
fn no_pinch_before_the_picture_is_known() {
    let mut h = TouchTrackpad::for_choice(TouchChoice::Trackpad, GestureMap::default(), SCALE);
    let out = feed(&mut h, &pinch(0, 200.0, 600.0));
    assert!(!out.zoomed);
    assert_eq!(h.zoom(), Zoom::FIT);
}

/// The headless render: the presenter draws the zoomed picture where the touch mapping says it is.
/// Needs a GPU adapter; without one it prints why and passes (set `LUMEN_REQUIRE_GPU` to fail instead).
#[cfg(not(any(target_os = "ios", target_os = "android")))]
mod render {
    use super::*;
    use lumen_render::{ColorMatrix, ColorRange, PixelLayout, Plane, Presenter, YuvFrame};

    const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
    /// Vertical bands this wide (Stream pixels), each its own colour, and a top and bottom half.
    const BAND: u32 = 240;

    struct Gpu {
        device: wgpu::Device,
        queue: wgpu::Queue,
    }

    fn gpu() -> Option<Gpu> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = match pollster::block_on(
            instance.request_adapter(&wgpu::RequestAdapterOptions::default()),
        ) {
            Ok(a) => a,
            Err(e) => return skip(&format!("no wgpu adapter on this machine ({e})")),
        };
        match pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())) {
            Ok((device, queue)) => Some(Gpu { device, queue }),
            Err(e) => skip(&format!("the wgpu adapter gave no device ({e})")),
        }
    }

    fn skip(why: &str) -> Option<Gpu> {
        if std::env::var_os("LUMEN_REQUIRE_GPU").is_some() {
            panic!("LUMEN_REQUIRE_GPU is set but {why}");
        }
        eprintln!("SKIP: {why}; the zoomed picture was not rendered");
        None
    }

    /// A 1920x1080 4:4:4 frame of eight vertical bands, darker in the bottom half.
    fn frame_planes() -> [Vec<u8>; 3] {
        let (w, h) = STREAM;
        let mut y = Vec::with_capacity((w * h) as usize);
        let mut u = Vec::with_capacity((w * h) as usize);
        let mut v = Vec::with_capacity((w * h) as usize);
        for row in 0..h {
            for col in 0..w {
                let band = col / BAND;
                y.push(if row < h / 2 { 200 } else { 80 });
                u.push((band * 32) as u8);
                v.push((255 - band * 32) as u8);
            }
        }
        [y, u, v]
    }

    fn render(gpu: &Gpu, presenter: &mut Presenter, (w, h): (u32, u32)) -> Vec<[u8; 4]> {
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test readback"),
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        presenter.render(&mut encoder, &view, TARGET_FORMAT, (w, h));
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        gpu.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let bytes = slice.get_mapped_range().expect("mapped readback");
        let mut pixels = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let o = (y * row + x * 4) as usize;
                pixels.push([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
            }
        }
        pixels
    }

    fn near(a: [u8; 4], b: [u8; 4]) -> bool {
        a.iter().zip(b).all(|(&x, y)| x.abs_diff(y) <= 3)
    }

    #[test]
    fn a_1080p_stream_zoomed_3x_in_an_upright_phone_window() {
        let Some(gpu) = gpu() else { return };
        let planes = frame_planes();
        let planes: Vec<Plane> = planes
            .iter()
            .map(|p| Plane {
                data: p,
                stride: STREAM.0,
            })
            .collect();
        let frame = YuvFrame {
            width: STREAM.0,
            height: STREAM.1,
            layout: PixelLayout::Yuv444,
            matrix: ColorMatrix::Bt709,
            range: ColorRange::Full,
            planes: &planes,
        };
        let mut presenter = Presenter::new(&gpu.device, &gpu.queue);
        presenter.upload(&frame).expect("frame accepted");

        // The Stream's own pixels, drawn 1:1, to compare with.
        let reference = render(&gpu, &mut presenter, STREAM);

        // Pinch 3x about the window's centre, as on the phone, and draw what the touch handling zoomed to.
        let mut h = handler(TouchChoice::Direct);
        h.set_picture(presenter.fit_placement(WINDOW), WINDOW);
        feed(&mut h, &pinch(0, 200.0, 600.0));
        assert!((h.zoom().factor() - 3.0).abs() < 1e-6, "{:?}", h.zoom());
        presenter.zoom = h.zoom();
        let placement = presenter.placement(WINDOW).expect("a frame");
        assert_eq!(
            (placement.x, placement.y, placement.width, placement.height),
            (0, 283, 1179, 1989)
        );
        let pixels = render(&gpu, &mut presenter, WINDOW);
        let (ww, wh) = WINDOW;

        // Above and below the picture: black bars.
        for &(x, y) in &[(10, 10), (600, 282), (1170, 2273), (600, 2550)] {
            assert_eq!(
                pixels[(y * ww + x) as usize],
                [0, 0, 0, 255],
                "bar at {x},{y}"
            );
        }

        // Inside: each window pixel shows the Stream pixel the touch mapping puts under it.
        let view = StreamView::from(placement);
        let mut checked = 0;
        let mut bands = std::collections::BTreeSet::new();
        for wy in (300..2260).step_by(37) {
            for wx in (0..ww).step_by(23) {
                let ((x, y), (w, h_)) = view.map((f64::from(wx) + 0.5, f64::from(wy) + 0.5));
                let sx = x / w * f64::from(STREAM.0);
                let sy = y / h_ * f64::from(STREAM.1);
                // Skip where filtering blends two bands or the two halves.
                let in_band = sx % f64::from(BAND);
                if !(3.0..f64::from(BAND) - 3.0).contains(&in_band)
                    || (sy - f64::from(STREAM.1 / 2)).abs() < 3.0
                {
                    continue;
                }
                let want = reference[(sy as u32 * STREAM.0 + sx as u32) as usize];
                let got = pixels[(wy * ww + wx) as usize];
                assert!(
                    near(got, want),
                    "window {wx},{wy} -> Stream {sx:.0},{sy:.0}: {got:?}, want {want:?}"
                );
                bands.insert(sx as u32 / BAND);
                checked += 1;
            }
        }
        assert!(checked > 1000, "{checked}");
        // The middle third of a 1920 picture: Stream x 640 to 1280, bands 2 to 5.
        assert_eq!(bands.into_iter().collect::<Vec<_>>(), vec![2, 3, 4, 5]);
        let _ = wh;
    }
}

/// The part of the zoomed picture the window shows, in window pixels: (left, top, right, bottom).
fn shown(h: &TouchTrackpad) -> (f64, f64, f64, f64) {
    let (x, y, w, hh) = h.zoom().rect(&fit(), WINDOW);
    let (ww, wh) = (f64::from(WINDOW.0), f64::from(WINDOW.1));
    (x.max(0.0), y.max(0.0), (x + w).min(ww), (y + hh).min(wh))
}

/// Where the Host's pointer is thought to be, in window pixels.
fn cursor_at(h: &TouchTrackpad) -> (f64, f64) {
    let (u, v) = h.cursor().expect("the pointer moved");
    let (x, y, w, hh) = h.zoom().rect(&fit(), WINDOW);
    (x + u * w, y + v * hh)
}

/// Asserts the pointer is on the shown part of the picture.
fn assert_cursor_shown(h: &TouchTrackpad, what: &str) {
    if h.cursor().is_none() {
        // Not moved yet (the finger has not left its touch slop).
        return;
    }
    let (l, t, r, b) = shown(h);
    let (cx, cy) = cursor_at(h);
    assert!(
        (l - 0.5..=r + 0.5).contains(&cx) && (t - 0.5..=b + 0.5).contains(&cy),
        "{what}: the pointer at {cx:.1},{cy:.1} is off the shown part {l:.1},{t:.1} to {r:.1},{b:.1}"
    );
}

/// A Trackpad mode handler on a 1920x1080 Stream, zoomed in all the way (8x) about the window's centre, so
/// the picture sticks out of the window on every side.
fn zoomed_in() -> TouchTrackpad {
    let mut h = handler(TouchChoice::Trackpad);
    h.set_stream_size(Some(STREAM));
    feed(&mut h, &pinch(0, 100.0, 800.0));
    assert!(h.zoom().factor() > 7.9, "{:?}", h.zoom());
    let (l, t, r, b) = shown(&h);
    assert_eq!((l, t, r, b), (0.0, 0.0, 1179.0, 2556.0));
    h
}

/// One finger swiping `(dx, dy)` pixels from the window's centre in 10 steps at `start_ms`, checking the
/// pointer after every update.
fn swipe(h: &mut TouchTrackpad, start_ms: u64, (dx, dy): (f64, f64), what: &str) {
    let (cx, cy) = (589.5, 1278.0);
    feed(h, &[(start_ms, touch(7, TouchPhase::Started, cx, cy))]);
    for step in 1..=10 {
        let f = step as f64 / 10.0;
        let t = start_ms + 10 * step;
        feed(
            h,
            &[(t, touch(7, TouchPhase::Moved, cx + dx * f, cy + dy * f))],
        );
        assert_cursor_shown(h, what);
    }
    let t = start_ms + 110;
    feed(h, &[(t, touch(7, TouchPhase::Ended, cx + dx, cy + dy))]);
    assert_cursor_shown(h, what);
}

#[test]
fn the_view_pans_to_keep_the_pointer_on_screen_past_every_edge() {
    for (what, dir) in [
        ("left", (-1.0, 0.0)),
        ("right", (1.0, 0.0)),
        ("top", (0.0, -1.0)),
        ("bottom", (0.0, 1.0)),
    ] {
        let mut h = zoomed_in();
        let before = shown(&h);
        let start = h.zoom().rect(&fit(), WINDOW);
        // Enough swipes to cross the whole 8x picture and push on past its far edge.
        for i in 0..40 {
            swipe(
                &mut h,
                1000 + 1000 * i,
                (500.0 * dir.0, 500.0 * dir.1),
                what,
            );
        }
        assert_eq!(shown(&h), before, "{what}: the window stays covered");
        let end = h.zoom().rect(&fit(), WINDOW);
        // The picture moved the other way to the pointer: it panned all the way to that edge.
        let (pic_w, pic_h) = (end.2, end.3);
        match what {
            "left" => assert_eq!(end.0, 0.0, "{what}: {start:?} {end:?}"),
            "right" => assert!((end.0 - (1179.0 - pic_w)).abs() < 1e-6, "{what}: {end:?}"),
            "top" => assert_eq!(end.1, 0.0, "{what}: {start:?} {end:?}"),
            _ => assert!((end.1 - (2556.0 - pic_h)).abs() < 1e-6, "{what}: {end:?}"),
        }
    }
}

/// Two fingers pinching in all the way (8x) about the window's centre, then, still down, dragging the
/// picture `dx` pixels sideways in 10 steps before lifting: a pinch that pans as it zooms.
fn pinch_then_pan(start_ms: u64, dx: f64) -> Vec<(u64, Touch)> {
    let mut events = pinch(start_ms, 100.0, 800.0);
    events.truncate(events.len() - 2);
    let (l, r, cy) = (189.5, 989.5, 1278.0);
    for step in 1..=10 {
        let d = dx * step as f64 / 10.0;
        let t = start_ms + 200 + 10 * step;
        events.push((t, touch(1, TouchPhase::Moved, l + d, cy)));
        events.push((t, touch(2, TouchPhase::Moved, r + d, cy)));
    }
    let t = start_ms + 320;
    events.push((t, touch(1, TouchPhase::Ended, l + dx, cy)));
    events.push((t, touch(2, TouchPhase::Ended, r + dx, cy)));
    events
}

#[test]
fn a_pointer_a_pinch_left_off_screen_comes_back_on_the_next_move() {
    for (what, pan) in [("left", 3000.0), ("right", -3000.0)] {
        let mut h = handler(TouchChoice::Trackpad);
        h.set_stream_size(Some(STREAM));
        // The pointer first moves a little, so lumen knows where it is.
        swipe(&mut h, 0, (60.0, 0.0), "before the pinch");
        // A pinch drags the picture far sideways: the pointer is now off the window to the `what` side.
        feed(&mut h, &pinch_then_pan(1000, pan));
        let (l, _, r, _) = shown(&h);
        let (cx, _) = cursor_at(&h);
        assert!(
            cx < l || cx > r,
            "{what}: the pinch should have left the pointer off screen"
        );
        // The next small move, any way, brings it back on screen: from the first update that moves the
        // Host's pointer (before it the finger is still in its touch slop) to the lift.
        let (cx, cy) = (589.5, 1278.0);
        feed(&mut h, &[(3000, touch(7, TouchPhase::Started, cx, cy))]);
        let mut moved = false;
        for step in 1..=10 {
            let t = 3000 + 10 * step;
            let out = feed(
                &mut h,
                &[(t, touch(7, TouchPhase::Moved, cx, cy + 3.0 * step as f64))],
            );
            moved |= !out.packets.is_empty();
            if moved {
                assert_cursor_shown(&h, what);
            }
        }
        assert!(moved, "{what}: the finger should have moved the pointer");
    }
}

#[test]
fn zoomed_in_the_host_pointer_goes_where_it_is_shown() {
    let mut h = zoomed_in();
    let mut sent = TouchResult::default();
    for i in 0..3 {
        let (cx, cy) = (589.5, 1278.0);
        let t = 1000 + 1000 * i;
        let mut events = vec![(t, touch(7, TouchPhase::Started, cx, cy))];
        for step in 1..=10 {
            let d = 200.0 * step as f64 / 10.0;
            events.push((
                t + 10 * step,
                touch(7, TouchPhase::Moved, cx + d, cy + d / 2.0),
            ));
        }
        events.push((t + 110, touch(7, TouchPhase::Ended, cx + 200.0, cy + 100.0)));
        sent = feed(&mut h, &events);
    }
    // The Host's pointer is put where lumen shows it, whatever the Host did with the moves before (its
    // pointer speed, or a pointer lumen never saw move): its last move is to that spot on the Stream.
    let (u, v) = h.cursor().expect("the pointer moved");
    let (_, _, w, hh) = h.zoom().rect(&fit(), WINDOW);
    let (rw, rh) = (w.round() as i16, hh.round() as i16);
    let want = proto_input::mouse_position_packet(
        (u * f64::from(rw)).round() as i16,
        (v * f64::from(rh)).round() as i16,
        rw,
        rh,
    );
    let last = sent.packets.last().expect("the moves sent packets");
    assert_eq!(last.bytes, want.bytes);
}
