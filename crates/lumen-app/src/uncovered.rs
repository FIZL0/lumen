//! The part of a phone's window that the bars over it leave free for the Host's picture.
//!
//! On Android the window runs under the status bar and the navigation bar, and the Keyboard toolbar is docked above the
//! latter; held sideways, a three-button navigation bar stands at the window's side. On iOS it runs under the status
//! bar and the Dynamic Island, and the toolbar is docked above the home indicator. A desktop as large as the window
//! would have its edges there. So a Stream that would ask for a desktop of the window's size asks for one of the free
//! part's size ([`plan`]), and any picture that would still reach under the bars is fitted between them
//! ([`lumen_render::Placement::compute_clear`]).

use lumen_render::ClearPart;

use crate::portrait::StreamPlan;
use crate::resolution::{Limits, ResolutionChoice, stream_size};

/// The part of a `window` (width, height) that stays free when `bars` (left, top, right, bottom, in pixels) cover its
/// edges. `None` when the whole window is the picture's: nothing covers it, or nothing would be left of it.
pub fn part(window: (u32, u32), bars: (u32, u32, u32, u32)) -> Option<ClearPart> {
    let (left, top, right, bottom) = bars;
    let part = ClearPart {
        columns: (left, window.0.saturating_sub(right)),
        rows: (top, window.1.saturating_sub(bottom)),
    };
    let (width, height) = part.size();
    (bars != (0, 0, 0, 0) && width > 0 && height > 0).then_some(part)
}

/// `plan` with the size of the free `part` ([`part`]) when it asks for a desktop of the whole `window`'s size. A size
/// the person chose, a wide desktop in an upright window and a turned picture stay as they are.
pub fn plan(
    plan: StreamPlan,
    resolution: ResolutionChoice,
    window: (u32, u32),
    part: Option<ClearPart>,
) -> StreamPlan {
    let follow = ResolutionChoice::FollowWindow;
    match part {
        Some(part)
            if resolution == follow && plan.size == stream_size(follow, window, Limits::DEFAULT) =>
        {
            StreamPlan { size: stream_size(follow, part.size(), Limits::DEFAULT), ..plan }
        }
        _ => plan,
    }
}
