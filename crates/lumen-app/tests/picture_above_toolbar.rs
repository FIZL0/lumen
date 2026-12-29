//! B146: on an upright Android phone the whole desktop shows between the status bar and the docked Keyboard toolbar.
//!
//! The numbers are the emulator hst34's: a 1080x2400 window with 128 rows under the status bar and 242 under the
//! docked toolbar and the navigation bar.

use lumen_app::portrait::{PortraitChoice, Strategy, StreamPlan};
use lumen_app::resolution::{Limits, ResolutionChoice, stream_size};
use lumen_app::uncovered;
use lumen_render::{Filter, Placement, Rotation, ScalingMode};

const UPRIGHT: (u32, u32) = (1080, 2400);
const TOP: u32 = 128;
const BOTTOM: u32 = 242;
/// The first row the toolbar covers.
const TOOLBAR: u32 = 2400 - BOTTOM;

/// What lumen asks the Host for.
fn asked(resolution: ResolutionChoice, portrait: PortraitChoice, window: (u32, u32), host: Strategy) -> StreamPlan {
    let base = stream_size(resolution, window, Limits::DEFAULT);
    let rows = uncovered::rows(window, TOP, BOTTOM);
    uncovered::plan(portrait.plan(base, window, true, host), resolution, window, rows)
}

/// Where a picture of `stream` goes in the upright window.
fn shown(stream: (u32, u32), rotation: Rotation) -> Placement {
    let rows = uncovered::rows(UPRIGHT, TOP, BOTTOM).expect("bars cover the window");
    Placement::compute_clear(stream, UPRIGHT, rows, ScalingMode::Linear, rotation)
}

#[test]
fn a_virtual_display_gets_the_size_of_the_uncovered_part() {
    let plan = asked(
        ResolutionChoice::FollowWindow,
        PortraitChoice::FollowDevice,
        UPRIGHT,
        Strategy::HostDisplay,
    );
    assert_eq!((plan.size, plan.rotation), ((1080, 2030), Rotation::None));
    // It fills that part 1:1: the taskbar is right above the toolbar.
    let p = shown(plan.size, plan.rotation);
    assert_eq!((p.x, p.y, p.width, p.y + p.height), (0, TOP, 1080, TOOLBAR));
    assert_eq!(p.filter, Filter::Nearest);
}

#[test]
fn a_desktop_that_stays_as_tall_as_the_screen_is_fitted_above_the_toolbar() {
    // An app that keeps its Virtual display, or a fixed Resolution; and a wide desktop turned a quarter.
    for (stream, rotation) in [((1080, 2400), Rotation::None), ((2400, 1080), Rotation::Cw90)] {
        let p = shown(stream, rotation);
        assert!(p.y >= TOP && p.y + p.height <= TOOLBAR, "{p:?}");
    }
    // A 16:9 desktop is clear of both already, and stays in the middle of the screen.
    assert_eq!(shown((1920, 1080), Rotation::None).y, 896);
}

#[test]
fn every_other_stream_asks_for_the_same_size_as_before() {
    let follow = ResolutionChoice::FollowWindow;
    let fixed = ResolutionChoice::Fixed { width: 1080, height: 2400 };
    let device = PortraitChoice::FollowDevice;
    // Sideways, where the picture has the whole window.
    assert_eq!(asked(follow, device, (2272, 1080), Strategy::HostDisplay).size, (2272, 1080));
    // Portrait off: a wide desktop.
    assert_eq!(asked(follow, PortraitChoice::Off, UPRIGHT, Strategy::HostDisplay).size, (2400, 1080));
    // A Host that cannot turn its display.
    assert_eq!(asked(follow, device, UPRIGHT, Strategy::RotateLocally).size, (2400, 1350));
    // A size the person chose.
    assert_eq!(asked(fixed, device, UPRIGHT, Strategy::HostDisplay).size, (1080, 2400));
    // No bars over the window.
    let base = StreamPlan { size: UPRIGHT, rotation: Rotation::None };
    assert_eq!(uncovered::plan(base, follow, UPRIGHT, None), base);
}

#[test]
fn a_window_the_bars_would_fill_is_left_whole() {
    assert_eq!(uncovered::rows((200, 300), 128, 242), None);
    assert_eq!(uncovered::rows(UPRIGHT, 0, 0), None);
}
