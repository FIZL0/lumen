//! The part of a phone's window that the bars over it leave free for the Host's picture.
//!
//! On Android the window runs under the status bar and the navigation bar, and the Keyboard toolbar is docked above the
//! latter; on iOS it runs under the status bar and the Dynamic Island, and the toolbar is docked above the home
//! indicator. A desktop as tall as the window would have rows of its top and its bottom there. So a Stream that
//! would ask for a desktop of the window's size asks for one of the free part's size ([`plan`]), and any picture that
//! would still reach under the bars is fitted between them ([`lumen_render::Placement::compute_clear`]).

use std::ops::Range;

use crate::portrait::StreamPlan;
use crate::resolution::{Limits, ResolutionChoice, stream_size};

/// The rows (pixels from the top) of a `window` (width, height) that stay free when bars cover its first `top` and its
/// last `bottom` rows. `None` when the whole window is the picture's: nothing covers it, or nothing would be left of it.
pub fn rows(window: (u32, u32), top: u32, bottom: u32) -> Option<Range<u32>> {
    let end = window.1.saturating_sub(bottom);
    let covered = top > 0 || bottom > 0;
    (covered && end > top).then_some(top..end)
}

/// `plan` with the size of the free `rows` ([`rows`]) when it asks for a desktop of the whole `window`'s size. A size
/// the person chose, a wide desktop in an upright window and a turned picture stay as they are.
pub fn plan(
    plan: StreamPlan,
    resolution: ResolutionChoice,
    window: (u32, u32),
    rows: Option<Range<u32>>,
) -> StreamPlan {
    let follow = ResolutionChoice::FollowWindow;
    match rows {
        Some(rows)
            if resolution == follow && plan.size == stream_size(follow, window, Limits::DEFAULT) =>
        {
            let free = (window.0, rows.end - rows.start);
            StreamPlan { size: stream_size(follow, free, Limits::DEFAULT), ..plan }
        }
        _ => plan,
    }
}
