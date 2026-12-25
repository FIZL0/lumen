//! The phone layout check: lumen's phone screens drawn offscreen with wgpu as an iPhone 15 Pro shows them,
//! written as PNG pictures, and checked pixel by pixel, so a sideways or cut-off viewer is caught here and not
//! on the person's phone (B25 shipped while every unit test passed).
//!
//! * The Stream view: a 1920x1080 Stream from a Host that cannot make a tall display (Sunshine), Portrait
//!   Follow device, in the 1179x2556 screen held upright and the 2556x1179 screen held sideways. The picture's
//!   bright corner must be at its top left (upright), the black bars where Scaling puts them, and the picture
//!   clear of the status bar and the Dynamic Island (it is drawn edge to edge, so held sideways it reaches
//!   under the home indicator, as full-screen video does).
//! * The Host list while lumen searches, with Hosts found and with none: what is on it and where, frame by frame
//!   without a GPU, and pictures of each, light and dark, on a phone and in a desktop window.
//! * The Host list and the Edge menu, upright and sideways: drawn, and nothing but the background outside the
//!   safe area.
//!
//! Pictures go to `LUMEN_SHOT_DIR`, else `<target>/tmp/phone-layout`. Needs a GPU adapter (a software one
//! does); without one each test prints why and passes (set `LUMEN_REQUIRE_GPU` to fail instead).

use egui::epaint::MarginF32;
use lumen_app::hosts::HostRow;
use lumen_app::more_settings::ScalingChoice;
use lumen_app::portrait::{PortraitChoice, Strategy, StreamPlan};
use lumen_app::shell::phone_shots::{self, HostListRun};
use lumen_app::snapshot::{RgbPicture, is_blank, write_png};
use lumen_render::{
    ColorMatrix, ColorRange, PixelLayout, Placement, Plane, Presenter, Rotation, YuvFrame,
};

/// The iPhone 15 Pro screen in pixels, held upright, and its scale (pixels per point).
const SCREEN: (u32, u32) = (1179, 2556);
const SCALE: u32 = 3;
/// Its safe area insets in points, held upright: the Dynamic Island and status bar, and the home indicator.
const UPRIGHT_INSETS: MarginF32 = MarginF32 {
    left: 0.0,
    top: 59.0,
    right: 0.0,
    bottom: 34.0,
};
/// Held sideways: the Dynamic Island's side, both sides alike, and the home indicator.
const SIDEWAYS_INSETS: MarginF32 = MarginF32 {
    left: 59.0,
    top: 0.0,
    right: 59.0,
    bottom: 21.0,
};

/// The Host's desktop size.
const STREAM: (u32, u32) = (1920, 1080);
/// The bright block in the picture's top-left corner, in Stream pixels.
const CORNER: (u32, u32) = (480, 270);
/// Full-range luma: the bright corner, and the rest of the desktop (grey, so it is told apart from the bars).
const BRIGHT: u8 = 255;
const GREY: u8 = 96;

/// The two ways the phone is held: the screen size in pixels and the safe area insets in points.
const HOLDS: [(&str, (u32, u32), MarginF32); 2] = [
    ("upright", SCREEN, UPRIGHT_INSETS),
    ("sideways", (SCREEN.1, SCREEN.0), SIDEWAYS_INSETS),
];

/// What the phone does with the Stream: the app's own plan for Follow device on a phone (iOS and Android
/// follow the device) with a Host that cannot make a tall display.
fn phone_plan(window: (u32, u32)) -> StreamPlan {
    PortraitChoice::FollowDevice.plan(STREAM, window, true, Strategy::RotateLocally)
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Option<Gpu> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        {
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
    eprintln!("SKIP: {why}; the phone layout was not drawn");
    None
}

fn save(picture: &RgbPicture, name: &str) {
    let dir = std::env::var_os("LUMEN_SHOT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("phone-layout"));
    let path = dir.join(format!("{name}.png"));
    write_png(picture, &path).unwrap();
    eprintln!("wrote {}", path.display());
}

/// A pixel rectangle: left, top, right and bottom (exclusive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl Rect {
    fn of(p: Placement) -> Rect {
        Rect {
            left: p.x,
            top: p.y,
            right: p.x + p.width,
            bottom: p.y + p.height,
        }
    }

    /// The safe area of a `size` screen with `insets` in points, at `scale` pixels a point.
    fn safe(size: (u32, u32), insets: MarginF32, scale: u32) -> Rect {
        let px = |points: f32| points as u32 * scale;
        Rect {
            left: px(insets.left),
            top: px(insets.top),
            right: size.0 - px(insets.right),
            bottom: size.1 - px(insets.bottom),
        }
    }

    fn contains(self, x: u32, y: u32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }

    fn inside(self, outer: Rect) -> bool {
        self.left >= outer.left
            && self.top >= outer.top
            && self.right <= outer.right
            && self.bottom <= outer.bottom
    }
}

fn luma([r, g, b]: [u8; 3]) -> u32 {
    (u32::from(r) * 2126 + u32::from(g) * 7152 + u32::from(b) * 722) / 10_000
}

/// The smallest rectangle holding every pixel that is not black: where the picture landed.
fn drawn_rect(picture: &RgbPicture) -> Rect {
    let mut r = Rect {
        left: u32::MAX,
        top: u32::MAX,
        right: 0,
        bottom: 0,
    };
    for y in 0..picture.height {
        for x in 0..picture.width {
            if luma(picture.pixel(x, y)) > 8 {
                r.left = r.left.min(x);
                r.top = r.top.min(y);
                r.right = r.right.max(x + 1);
                r.bottom = r.bottom.max(y + 1);
            }
        }
    }
    assert!(r.right > 0, "nothing was drawn");
    r
}

/// Whether the shown picture is upright: bright in its top-left corner, grey in the other three.
fn upright(picture: &RgbPicture, shown: Rect) -> Result<(), String> {
    let (w, h) = (shown.right - shown.left, shown.bottom - shown.top);
    // A point a tenth of the way in from each corner: inside the corner block only when the picture is upright.
    let at = |fx: u32, fy: u32| {
        let x = shown.left + w * fx / 10;
        let y = shown.top + h * fy / 10;
        luma(picture.pixel(x, y))
    };
    let corners = [
        ("top left", at(1, 1)),
        ("top right", at(9, 1)),
        ("bottom left", at(1, 9)),
        ("bottom right", at(9, 9)),
    ];
    let bright: Vec<&str> = corners
        .iter()
        .filter(|(_, l)| *l > 200)
        .map(|(n, _)| *n)
        .collect();
    if bright != ["top left"] {
        return Err(format!(
            "the bright corner is at {bright:?}, not the top left: the picture is not upright ({corners:?})"
        ));
    }
    if w <= h {
        return Err(format!(
            "the wide desktop is shown {w}x{h}, taller than wide"
        ));
    }
    Ok(())
}

/// The Host's desktop: 4:4:4 full range, grey with a bright block in its top-left corner.
fn desktop() -> Vec<Vec<u8>> {
    let (w, h) = STREAM;
    let mut y = vec![GREY; (w * h) as usize];
    for row in 0..CORNER.1 {
        let start = (row * w) as usize;
        y[start..start + CORNER.0 as usize].fill(BRIGHT);
    }
    let chroma = vec![128u8; (w * h) as usize];
    vec![y, chroma.clone(), chroma]
}

/// The Stream view: the desktop drawn by the app's presenter into a `window` screen, turned by `rotation`.
fn stream_view(
    gpu: &Gpu,
    planes: &[Vec<u8>],
    window: (u32, u32),
    scaling: ScalingChoice,
    rotation: Rotation,
) -> RgbPicture {
    let planes: Vec<Plane> = planes
        .iter()
        .map(|data| Plane {
            data,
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
    presenter.upload(&frame).expect("the desktop frame");
    presenter.scaling = scaling.mode();
    presenter.rotation = rotation;
    render(gpu, &mut presenter, window)
}

/// The window's surface format: the shell draws into a non-sRGB target (shell/gpu.rs).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn render(gpu: &Gpu, presenter: &mut Presenter, (w, h): (u32, u32)) -> RgbPicture {
    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("phone screen"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("phone screen readback"),
        size: u64::from(row * h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    presenter.render(&mut encoder, &view, FORMAT, (w, h));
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
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        let start = (y * row) as usize;
        for px in bytes[start..start + (w * 4) as usize].as_chunks::<4>().0 {
            data.extend_from_slice(&px[..3]);
        }
    }
    RgbPicture {
        width: w,
        height: h,
        data,
    }
}

#[test]
fn the_stream_is_upright_letterboxed_and_clear_of_the_dynamic_island() {
    let Some(gpu) = gpu() else { return };
    let planes = desktop();
    for (hold, window, insets) in HOLDS {
        let plan = phone_plan(window);
        assert_eq!(
            plan.size, STREAM,
            "{hold}: a Sunshine Host keeps its wide desktop"
        );
        // The Stream is drawn edge to edge, as full-screen video is: held sideways it reaches under the home
        // indicator (a thin line drawn over the picture). It must stay clear of what hides it: the status
        // bar and the Dynamic Island, on the top upright and on a side sideways.
        let clear = Rect::safe(
            window,
            MarginF32 {
                bottom: 0.0,
                ..insets
            },
            SCALE,
        );
        for scaling in ScalingChoice::ALL {
            let picture = stream_view(&gpu, &planes, window, scaling, plan.rotation);
            let name = format!("stream-{hold}-{}", scaling.label().replace(' ', "-"));
            save(&picture, &name);
            let shown = drawn_rect(&picture);
            if let Err(e) = upright(&picture, shown) {
                panic!("{name}: {e}");
            }
            // The bars are where Scaling puts the picture, by the placement code here; by hand in
            // `the_bars_are_where_scaling_puts_them`.
            let wanted = Rect::of(Placement::compute(
                STREAM,
                window,
                scaling.mode(),
                plan.rotation,
            ));
            assert_eq!(shown, wanted, "{name}: the bars are not where Scaling says");
            assert!(
                shown.inside(clear),
                "{name}: the picture {shown:?} is under the status bar or the Dynamic Island, outside {clear:?}"
            );
        }
    }
}

/// The bars by hand, so the check does not only trust the placement code.
#[test]
fn the_bars_are_where_scaling_puts_them() {
    let Some(gpu) = gpu() else { return };
    let planes = desktop();
    // Upright, every choice: 1920 columns do not fit in 1179, so the desktop shrinks to the full width,
    // 1080 * 1179 / 1920 = 663 rows centred in 2556, black above and below.
    let upright = Rect {
        left: 0,
        top: 946,
        right: 1179,
        bottom: 946 + 663,
    };
    // Sideways, Smooth and Sharp fit the full height: 1920 * 1179 / 1080 = 2096 columns centred in 2556,
    // black left and right.
    let sideways_fit = Rect {
        left: 230,
        top: 0,
        right: 230 + 2096,
        bottom: 1179,
    };
    // Sideways, Whole steps: the desktop fits once, so it is shown 1:1 and centred, black all round.
    let sideways_whole = Rect {
        left: (2556 - 1920) / 2,
        top: (1179 - 1080) / 2,
        right: (2556 - 1920) / 2 + 1920,
        bottom: (1179 - 1080) / 2 + 1080,
    };
    let cases = [
        ("upright", ScalingChoice::Smooth, upright),
        ("upright", ScalingChoice::Sharp, upright),
        ("upright", ScalingChoice::Whole, upright),
        ("sideways", ScalingChoice::Smooth, sideways_fit),
        ("sideways", ScalingChoice::Sharp, sideways_fit),
        ("sideways", ScalingChoice::Whole, sideways_whole),
    ];
    for (hold, scaling, wanted) in cases {
        let window = if hold == "upright" {
            SCREEN
        } else {
            (SCREEN.1, SCREEN.0)
        };
        let picture = stream_view(&gpu, &planes, window, scaling, phone_plan(window).rotation);
        assert_eq!(drawn_rect(&picture), wanted, "{hold} {}", scaling.label());
    }
    // And the plan behind it: the wide desktop is not turned on the phone either way it is held.
    for (hold, window, _) in HOLDS {
        assert_eq!(phone_plan(window).rotation, Rotation::None, "{hold}");
    }
}

/// The check itself catches the B25 picture: the desktop a quarter turn clockwise on the upright phone.
#[test]
fn a_sideways_desktop_fails_the_upright_check() {
    let Some(gpu) = gpu() else { return };
    let planes = desktop();
    for rotation in [Rotation::Cw90, Rotation::Ccw90, Rotation::Half] {
        let picture = stream_view(&gpu, &planes, SCREEN, ScalingChoice::Smooth, rotation);
        let shown = drawn_rect(&picture);
        assert!(
            upright(&picture, shown).is_err(),
            "{rotation:?} passed the upright check"
        );
    }
}

/// The same colour give or take egui's dithering (one step a channel, two for safety).
fn same(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2)
}

/// Nothing outside the safe area (give or take a pixel of smoothing at its edge) differs from the background,
/// the colour in the screen's top-left corner; and something is drawn inside it.
fn assert_only_inside(picture: &RgbPicture, safe: Rect, name: &str) {
    assert!(!is_blank(picture), "{name} is blank");
    let background = picture.pixel(0, 0);
    let near = Rect {
        left: safe.left.saturating_sub(1),
        top: safe.top.saturating_sub(1),
        right: safe.right + 1,
        bottom: safe.bottom + 1,
    };
    for y in 0..picture.height {
        for x in 0..picture.width {
            if !near.contains(x, y) && !same(picture.pixel(x, y), background) {
                panic!(
                    "{name}: drawn outside the safe area {safe:?} at ({x}, {y}): {:?}, background {background:?}",
                    picture.pixel(x, y)
                );
            }
        }
    }
}

/// Outside the safe area only the screen's own ground shows: its status bar strip, nav bar and pinstripes, which
/// run to every edge. They repeat every [`STRIPES`] points across, so anything else there (text, a table's side, a
/// button) differs from the pixels that far beside it; and below the safe area no row differs from the last.
fn assert_only_ground_outside(picture: &RgbPicture, safe: Rect, name: &str) {
    assert!(!is_blank(picture), "{name} is blank");
    let near = Rect {
        left: safe.left.saturating_sub(1),
        top: safe.top,
        right: safe.right + 1,
        bottom: safe.bottom + 1,
    };
    for y in 0..picture.height {
        for x in 0..picture.width {
            if near.contains(x, y) {
                continue;
            }
            let here = picture.pixel(x, y);
            let beside = x + STRIPES;
            if beside < picture.width && !near.contains(beside, y) {
                let there = picture.pixel(beside, y);
                assert!(
                    same(here, there),
                    "{name}: drawn outside the safe area {safe:?} at ({x}, {y}): {here:?}, beside it {there:?}"
                );
            }
            if y > safe.bottom {
                let last = picture.pixel(x, picture.height - 1);
                assert!(
                    same(here, last),
                    "{name}: drawn below the safe area {safe:?} at ({x}, {y}): {here:?}, ground {last:?}"
                );
            }
        }
    }
}

/// The period of the dark ground's pinstripes, in points.
const STRIPES: u32 = 8;

fn row(name: &str, paired: bool, online: bool) -> HostRow {
    HostRow {
        name: name.into(),
        unique_id: format!("id-{name}"),
        addresses: vec!["100.101.102.103:47989".into()],
        route: "Tailscale",
        saved: true,
        paired,
        forgot_us: false,
        online,
        busy: false,
        mac: None,
    }
}

fn points((w, h): (u32, u32)) -> egui::Vec2 {
    egui::vec2((w / SCALE) as f32, (h / SCALE) as f32)
}

#[test]
fn the_host_list_stays_inside_the_safe_area() {
    let Some(gpu) = gpu() else { return };
    let rows = vec![
        row("omarchy-desktop", true, true),
        row("omarchy-corsairai", true, true),
        row("work-laptop", true, false),
        HostRow {
            saved: false,
            route: "LAN",
            ..row(
                "a-living-room-pc-with-a-very-long-hostname-indeed",
                false,
                true,
            )
        },
    ];
    for (hold, window, insets) in HOLDS {
        let size = points(window);
        let picture = phone_shots::host_list(&gpu.device, &gpu.queue, size, insets, &rows);
        let name = format!("hosts-{hold}");
        save(&picture, &name);
        let safe = Rect::safe((picture.width, picture.height), insets, 1);
        assert_only_ground_outside(&picture, safe, &name);
    }
}

/// The screens the Host list's three states are looked at on: a phone and a desktop window.
const LIST_SCREENS: [(&str, egui::Vec2, MarginF32); 2] = [
    ("390x844", egui::vec2(390.0, 844.0), UPRIGHT_INSETS),
    ("1280x800", egui::vec2(1280.0, 800.0), MarginF32::ZERO),
];

const NOTHING_FOUND: &str =
    "No computers found nearby. Check that yours is on and runs Sunshine or Apollo.";

/// The rows while the first search runs, once it found Hosts, and once it found nothing: two saved Hosts, and
/// (found) the first of them on and one more nearby.
fn search_states() -> [(&'static str, bool, Vec<HostRow>); 3] {
    let saved = |online| {
        vec![
            row("omarchy-desktop", true, online),
            HostRow {
                mac: "16:00:18:77:44:06".parse().ok(),
                ..row("work-laptop", true, false)
            },
        ]
    };
    let nearby = HostRow {
        saved: false,
        route: "LAN",
        ..row("living-room", false, true)
    };
    let mut found = saved(true);
    found.push(nearby);
    [
        ("searching", true, saved(false)),
        ("found", false, found),
        ("nothing-found", false, saved(false)),
    ]
}

#[test]
fn the_host_list_keeps_its_places_while_searching_found_and_nothing_found() {
    for (name, size, insets) in LIST_SCREENS {
        let [searching, found, nothing] = search_states();
        // Every order an answer can come in, on one screen: a search, its answer, Look again, the other answer.
        for states in [
            [&searching, &found, &searching, &nothing],
            [&searching, &nothing, &searching, &found],
        ] {
            let mut run = HostListRun::new(size, insets);
            let mut places = Vec::new();
            let mut skeleton = egui::Rect::NOTHING;
            for (i, (what, looking, rows)) in states.into_iter().enumerate() {
                let mut last = None;
                for f in 0..4 {
                    last = Some(run.frame((i * 4 + f) as f64, *looking, rows, vec![]));
                }
                let frame = last.unwrap();
                let one = |label: &str| {
                    // The row or the button, not the words on it.
                    let mut all = frame.all(label);
                    all.retain(|r| r.height() >= 44.0);
                    assert_eq!(all.len(), 1, "{name} {what}: {label} in {:?}", frame.parts);
                    all[0]
                };
                places.push([
                    one("omarchy-desktop"),
                    one("work-laptop"),
                    one("Look again"),
                    one("Add by address"),
                ]);
                // A Host that answered has its dot; the others a spinner for as long as lumen looks.
                let spinners = if *looking { 2 } else { 0 };
                assert_eq!(frame.all("Working").len(), spinners, "{name} {what}");
                let loading = frame.all("Loading");
                assert_eq!(loading.len(), if *looking { 2 } else { 0 }, "{name} {what}");
                skeleton = loading.first().copied().unwrap_or(skeleton);
                let nothing_found = usize::from(*what == "nothing-found");
                assert_eq!(
                    frame.all(NOTHING_FOUND).len(),
                    nothing_found,
                    "{name} {what}"
                );
                if *what == "found" {
                    assert_eq!(
                        one("living-room"),
                        skeleton,
                        "{name}: in the first skeleton's place"
                    );
                }
                assert_eq!(
                    frame.moving, *looking,
                    "{name} {what}: frames only while it moves"
                );
            }
            for later in &places[1..] {
                assert_eq!(*later, places[0], "{name}: a row moved");
            }
        }
    }
}

/// Before the first search ends lumen does not know that a saved Host is off, so it does not say so.
#[test]
fn a_saved_host_is_not_called_offline_before_the_first_search_ends() {
    let (_, size, insets) = LIST_SCREENS[0];
    let [(_, _, rows), ..] = search_states();
    let mut run = HostListRun::new(size, insets);
    let says = |frame: &phone_shots::HostListFrame, text: &str| {
        frame
            .parts
            .iter()
            .filter(|(l, _)| l.starts_with(text))
            .count()
    };
    let first = run.frame(0.0, true, &rows, vec![]);
    assert_eq!((says(&first, "Offline"), says(&first, "Looking…")), (0, 2));
    let ended = run.frame(1.0, false, &rows, vec![]);
    assert_eq!((says(&ended, "Offline"), says(&ended, "Looking…")), (2, 0));
    // Look again: the last answer stands until the next one.
    let again = run.frame(2.0, true, &rows, vec![]);
    assert_eq!((says(&again, "Offline"), says(&again, "Looking…")), (2, 0));
}

/// A flick on the list goes on after the finger has left, slows down and stops; the nav bar stays.
#[test]
fn a_flick_on_the_host_list_keeps_its_momentum() {
    use egui::{Event, Modifiers, PointerButton, TouchPhase, pos2};
    let (_, size, insets) = LIST_SCREENS[0];
    let rows: Vec<HostRow> = (0..30)
        .map(|i| row(&format!("host-{i}"), true, true))
        .collect();
    let mut run = HostListRun::new(size, insets);
    let mut time = 0.0;
    let mut frame = |events: Vec<Event>| {
        time += 1.0 / 60.0;
        let frame = run.frame(time, false, &rows, events);
        // The heading scrolls out of sight; the last row's own place is known all the same.
        let bar = frame.all("lumen")[0].top();
        (frame.all("host-29")[0].top(), bar, frame.moving)
    };
    let touch = |phase, y| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(0),
        phase,
        pos: pos2(200.0, y),
        force: None,
    };
    let button = |y, pressed| Event::PointerButton {
        pos: pos2(200.0, y),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    // A finger seen once tells egui this is a touch screen.
    frame(vec![
        touch(TouchPhase::Start, 600.0),
        touch(TouchPhase::End, 600.0),
    ]);
    for _ in 0..3 {
        frame(vec![]);
    }
    let (_, bar, _) = frame(vec![
        touch(TouchPhase::Start, 600.0),
        Event::PointerMoved(pos2(200.0, 600.0)),
        button(600.0, true),
    ]);
    let mut y = 600.0;
    for _ in 0..8 {
        y -= 20.0;
        frame(vec![
            touch(TouchPhase::Move, y),
            Event::PointerMoved(pos2(200.0, y)),
        ]);
    }
    let (left, ..) = frame(vec![
        touch(TouchPhase::End, y),
        button(y, false),
        Event::PointerGone,
    ]);
    let mut tops = vec![left];
    let mut stopped = false;
    for _ in 0..600 {
        let (top, now_bar, moving) = frame(vec![]);
        assert_eq!(now_bar, bar, "the nav bar stays");
        tops.push(top);
        if !moving {
            stopped = true;
            break;
        }
    }
    let gone = tops[0] - tops[tops.len() - 1];
    assert!(gone > 100.0, "it went on only {gone} points: {tops:?}");
    assert!(stopped, "it never came to rest");
    let first = tops[1] - tops[2];
    let late = tops[tops.len() - 3] - tops[tops.len() - 2];
    assert!(first > late, "it slows down: {first} then {late}");
}

/// The three states of a search, light and dark, on a phone and in a desktop window. A found row halfway through
/// its fade is not among them: each picture is of the screen at rest.
#[test]
fn the_host_lists_search_states_are_drawn_light_and_dark() {
    let Some(gpu) = gpu() else { return };
    for (screen, size, insets) in LIST_SCREENS {
        for (tone, theme) in [("light", egui::Theme::Light), ("dark", egui::Theme::Dark)] {
            for (what, searching, rows) in search_states() {
                let picture = phone_shots::host_list_search(
                    &gpu.device,
                    &gpu.queue,
                    size,
                    insets,
                    theme,
                    searching,
                    &rows,
                );
                let name = format!("hosts-{what}-{tone}-{screen}");
                save(&picture, &name);
                assert!(!is_blank(&picture), "{name} is blank");
            }
        }
    }
}

/// An Apollo Host's commands in the Edge menu, and the question a tap on one asks: drawn inside the safe area
/// upright and sideways (where the rows scroll rather than run off the screen).
#[test]
fn server_commands_in_the_edge_menu_stay_inside_the_safe_area() {
    use lumen_app::server_commands::HostCommands;
    use lumen_proto::server_commands::HostCommand;
    let Some(gpu) = gpu() else { return };
    let names = [
        "Lock screen",
        "Sleep",
        "Restart Explorer",
        "Turn off the screens",
    ];
    let mut commands = HostCommands::new(
        names
            .iter()
            .zip(0..)
            .map(|(name, index)| HostCommand {
                index,
                name: name.to_string(),
            })
            .collect(),
    );
    for asking in [None, Some(1)] {
        commands.asking = asking;
        for (hold, window, insets) in HOLDS {
            let size = points(window);
            let picture =
                phone_shots::edge_menu_with(&gpu.device, &gpu.queue, size, insets, &commands);
            let name = format!(
                "edge-menu-host-commands{}-{hold}",
                if asking.is_some() { "-asking" } else { "" }
            );
            save(&picture, &name);
            assert_edge_menu(&picture, insets, &name);
        }
    }
}

/// The Edge menu's panel stands against the left edge from the screen's top to its bottom, the dimmed Stream
/// beside it, and nothing but those two is outside the safe area: each column there has one colour.
fn assert_edge_menu(picture: &RgbPicture, insets: MarginF32, name: &str) {
    assert!(!is_blank(picture), "{name} is blank");
    let safe = Rect::safe((picture.width, picture.height), insets, 1);
    let bottom = picture.height - 1;
    for x in 0..picture.width {
        let ground = picture.pixel(x, bottom);
        for y in (0..picture.height).filter(|&y| !safe.contains(x, y)) {
            let here = picture.pixel(x, y);
            assert!(
                same(here, ground),
                "{name}: drawn outside the safe area {safe:?} at ({x}, {y}): {here:?}, ground {ground:?}"
            );
        }
    }
    let (panel, dimmed) = (picture.pixel(150, bottom), picture.pixel(310, bottom));
    assert!(!same(panel, dimmed), "{name}: no panel: {panel:?}");
    // The panel is a slow gradient across, so near columns are alike.
    let (left, beside) = (picture.pixel(0, bottom), picture.pixel(8, bottom));
    assert!(
        same(left, beside),
        "{name}: the panel starts away from the edge"
    );
    let right = picture.pixel(picture.width - 1, bottom);
    assert!(same(right, dimmed), "{name}: the dimmed Stream is cut");
}

#[test]
fn the_edge_menu_stands_against_the_left_edge_with_its_buttons_in_the_safe_area() {
    let Some(gpu) = gpu() else { return };
    for (hold, window, insets) in HOLDS {
        let size = points(window);
        let picture = phone_shots::edge_menu(&gpu.device, &gpu.queue, size, insets);
        let name = format!("edge-menu-{hold}");
        save(&picture, &name);
        assert_edge_menu(&picture, insets, &name);
    }
}

/// Why Portrait mode has no tall desktop on an Apollo Host with no ready Virtual display (F60): the line
/// wraps inside the safe area on the phone held upright.
#[test]
fn the_portrait_notice_fits_the_upright_phone() {
    use lumen_app::portrait::{Orientation, no_tall_desktop_reason};
    let Some(gpu) = gpu() else { return };
    let hosts = [
        (
            "not-ready",
            "<VirtualDisplayCapable>true</VirtualDisplayCapable><VirtualDisplayDriverReady>false</VirtualDisplayDriverReady>",
        ),
        (
            "not-capable",
            "<VirtualDisplayCapable>false</VirtualDisplayCapable>",
        ),
    ];
    for (why, fields) in hosts {
        let info = lumen_proto::http::ServerInfo::parse(&format!(
            "<root status_code=\"200\"><hostname>h</hostname><appversion>7.1.431.-1</appversion>\
             <uniqueid>u</uniqueid>{fields}</root>"
        ))
        .unwrap();
        let text = no_tall_desktop_reason(&info, true, Some(Orientation::Portrait)).unwrap();
        let picture = phone_shots::stream_notice(
            &gpu.device,
            &gpu.queue,
            points(SCREEN),
            UPRIGHT_INSETS,
            text,
        );
        let name = format!("portrait-notice-{why}-upright");
        save(&picture, &name);
        let safe = Rect::safe((picture.width, picture.height), UPRIGHT_INSETS, 1);
        assert_only_inside(&picture, safe, &name);
    }
}
