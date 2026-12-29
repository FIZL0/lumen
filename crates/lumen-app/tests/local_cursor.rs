//! The local cursor hides over the Host's picture, which has the Host's own pointer in it, and shows elsewhere (B108).

use std::time::{Duration, Instant};

use egui::{CursorIcon, Id, Order, Pos2, Rect, Vec2};
use lumen_app::shell::local_cursor::LocalCursor;
use lumen_decode::{ChromaFormat, ColorSpace, CpuFrame, CpuLayout, CpuPlane, FrameFormat};
use lumen_render::{Crop, Filter, Placement, Rotation};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, WindowEvent};

/// A 4:3 picture in a 1920x1080 window: the window is black left of x 240 and from x 1680.
const PICTURE: Placement = Placement {
    x: 240,
    y: 0,
    width: 1440,
    height: 1080,
    rotation: Rotation::None,
    filter: Filter::Linear,
    crop: Crop::FULL,
    clear: None,
};

/// A 192x108 picture of a grey Host desktop with a black bar of `bar` pixels left and right.
fn host_picture(bar: usize) -> CpuFrame {
    let (w, h) = (192, 108);
    let row = (0..w).map(|x| if x < bar || x >= w - bar { 16 } else { 120 });
    let luma: Vec<u8> = std::iter::repeat_n(row, h).flatten().collect();
    let (width, height) = (w as u32, h as u32);
    CpuFrame {
        format: FrameFormat {
            width,
            height,
            chroma: ChromaFormat::Yuv420,
            bit_depth: 8,
            color_space: ColorSpace::Bt709,
            full_range: false,
        },
        layout: CpuLayout::Nv12,
        planes: vec![
            CpuPlane { data: luma, stride: w, width, height },
            CpuPlane { data: vec![128; w * h / 2], stride: w, width: width / 2, height: height / 2 },
        ],
        pts: None,
    }
}

fn move_to(cursor: &mut LocalCursor, x: f64, y: f64) {
    cursor.window_event(&WindowEvent::CursorMoved {
        device_id: DeviceId::dummy(),
        position: PhysicalPosition::new(x, y),
    });
}

/// A cursor at this place, over a window whose cursor shows.
fn at(x: f64, y: f64) -> LocalCursor {
    let mut cursor = LocalCursor::default();
    assert_eq!(cursor.follow(false, None), Some(true));
    move_to(&mut cursor, x, y);
    cursor
}

/// One frame of lumen at 2 pixels a point, with an overlay at `rect` (in points) when given.
fn frame(ctx: &egui::Context, cursor: &mut LocalCursor, rect: Option<Rect>, icon: CursorIcon) {
    ctx.set_pixels_per_point(2.0);
    let mut output = ctx.run_ui(Default::default(), |ui| {
        if let Some(rect) = rect {
            egui::Area::new(Id::unique("overlay"))
                .fixed_pos(rect.min)
                .order(Order::Foreground)
                // As the prefix hint, which takes no clicks.
                .interactable(false)
                .show(ui.ctx(), |ui| ui.allocate_space(rect.size()));
        }
    });
    output.textures_delta.clear();
    cursor.drawn(ctx, icon);
}

#[test]
fn hides_over_the_picture_and_shows_beside_it() {
    let mut cursor = at(960.0, 540.0);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false), "over the picture");
    assert_eq!(cursor.follow(false, Some(&PICTURE)), None, "asked for once");
    for (x, visible) in [(239.0, true), (240.0, false), (1680.0, true), (1679.5, false)] {
        move_to(&mut cursor, x, 540.0);
        assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(visible), "x {x}");
    }
}

/// The Host's desktop has another shape than the Stream, which fills the window: the Host's pointer stays out of the
/// bars, so the local cursor shows there.
#[test]
fn shows_over_the_hosts_black_bars() {
    let full = Placement { x: 0, width: 1920, ..PICTURE };
    let now = Instant::now();
    let mut cursor = at(960.0, 540.0);
    cursor.see_frame(1, &host_picture(24), now);
    assert_eq!(cursor.follow(false, Some(&full)), Some(false), "over the Host's desktop");
    for (x, visible) in [(239.0, true), (241.0, false), (1681.0, true), (1679.0, false)] {
        move_to(&mut cursor, x, 540.0);
        assert_eq!(cursor.follow(false, Some(&full)), Some(visible), "x {x}");
    }

    // Something shows in the bars, so they were the desktop's own black.
    move_to(&mut cursor, 100.0, 540.0);
    assert_eq!(cursor.follow(false, Some(&full)), Some(true));
    cursor.see_frame(1, &host_picture(0), now + Duration::from_millis(100));
    assert_eq!(cursor.follow(false, Some(&full)), Some(false));

    // The next Stream starts over.
    cursor.see_frame(2, &host_picture(24), now + Duration::from_millis(101));
    assert_eq!(cursor.follow(false, Some(&full)), Some(true));
}

/// The Host's desktop takes another shape during the Stream (60 pictures a second): its new bars count within seconds.
#[test]
fn shows_over_black_bars_that_come_during_the_stream() {
    let full = Placement { x: 0, width: 1920, ..PICTURE };
    let start = Instant::now();
    let mut cursor = at(100.0, 540.0);
    cursor.see_frame(1, &host_picture(0), start);
    assert_eq!(cursor.follow(false, Some(&full)), Some(false), "the desktop fills the picture");
    let shown = (1..600).find(|n| {
        cursor.see_frame(1, &host_picture(24), start + Duration::from_millis(n * 1000 / 60));
        cursor.follow(false, Some(&full)) == Some(true)
    });
    let pictures = shown.expect("the new bars were never seen");
    assert!((60..=60 * 5).contains(&pictures), "after {pictures} pictures");
}

/// Portrait mode on a Host that cannot turn its display: the picture is turned, and its bars with it.
#[test]
fn black_bars_turn_with_the_picture() {
    let turned = Placement { x: 0, y: 0, width: 1080, height: 1920, rotation: Rotation::Cw90, ..PICTURE };
    let mut cursor = at(100.0, 960.0);
    cursor.see_frame(1, &host_picture(24), Instant::now());
    assert_eq!(cursor.follow(false, Some(&turned)), Some(false), "beside: the desktop");
    move_to(&mut cursor, 540.0, 100.0);
    assert_eq!(cursor.follow(false, Some(&turned)), Some(true), "above: a bar");
}

#[test]
fn shows_when_no_stream_is_live() {
    let mut cursor = at(960.0, 540.0);
    assert_eq!(cursor.follow(false, None), None, "it shows already");
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false), "the Stream started");
    assert_eq!(cursor.follow(false, None), Some(true), "the Stream ended");
}

#[test]
fn stays_right_after_input_grab_is_turned_off() {
    let mut cursor = at(960.0, 540.0);
    assert_eq!(cursor.follow(true, Some(&PICTURE)), Some(false), "grabbed");
    assert_eq!(cursor.follow(false, Some(&PICTURE)), None, "still over the picture: still hidden");

    let mut cursor = at(100.0, 540.0);
    assert_eq!(cursor.follow(true, Some(&PICTURE)), Some(false), "grabbed over a black bar");
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(true), "grab off over a black bar");
}

#[test]
fn shows_over_an_overlay_and_hides_when_it_goes() {
    let ctx = egui::Context::default();
    let mut cursor = at(960.0, 540.0);
    // 900,500 to 1100,600 in pixels.
    let overlay = Rect::from_min_size(Pos2::new(450.0, 250.0), Vec2::new(100.0, 50.0));
    frame(&ctx, &mut cursor, None, CursorIcon::Default);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false), "no overlay");
    // egui draws a new Area from its second frame.
    for _ in 0..2 {
        frame(&ctx, &mut cursor, Some(overlay), CursorIcon::Default);
    }
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(true), "over the overlay");
    move_to(&mut cursor, 880.0, 540.0);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false), "beside the overlay");
    move_to(&mut cursor, 960.0, 540.0);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(true));
    frame(&ctx, &mut cursor, None, CursorIcon::Default);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false), "the overlay went, the pointer did not move");
}

/// egui-winit shows the cursor when egui's icon changes, such as from the hand over a Host's row.
#[test]
fn hides_again_after_egui_showed_it() {
    let ctx = egui::Context::default();
    let mut cursor = at(960.0, 540.0);
    frame(&ctx, &mut cursor, None, CursorIcon::PointingHand);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false));
    frame(&ctx, &mut cursor, None, CursorIcon::Default);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false), "egui showed it");
    frame(&ctx, &mut cursor, None, CursorIcon::Default);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), None, "the same icon: egui did nothing");
}

#[test]
fn shows_once_the_pointer_left_the_window() {
    let mut cursor = at(960.0, 540.0);
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(false));
    cursor.window_event(&WindowEvent::CursorLeft {
        device_id: DeviceId::dummy(),
    });
    assert_eq!(cursor.follow(false, Some(&PICTURE)), Some(true));
}
