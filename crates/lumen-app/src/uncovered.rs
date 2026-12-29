//! The part of an upright phone's window that the bars over it leave free for the Host's picture.
//!
//! On Android the window runs under the status bar and the navigation bar, and the Keyboard toolbar is docked above the
//! latter. A desktop as tall as the screen would have its top and its bottom (Windows' taskbar) there. So a Host that
//! makes a display of any shape is asked for one of the free part's size ([`plan`]), and any picture that would still
//! reach under the bars is fitted between them ([`lumen_render::Placement::compute_clear`]).

use std::ops::Range;

use crate::portrait::StreamPlan;
use crate::resolution::{Limits, ResolutionChoice, stream_size};

/// The rows (pixels from the top) of a `window` (width, height) held upright that stay free when bars cover its first
/// `top` and its last `bottom` rows. `None` when the whole window is the picture's: nothing covers it, nothing would
/// be left of it, or it is not upright, where the height is too short to give any away.
pub fn rows(window: (u32, u32), top: u32, bottom: u32) -> Option<Range<u32>> {
    let end = window.1.saturating_sub(bottom);
    let covered = top > 0 || bottom > 0;
    (window.1 > window.0 && covered && end > top).then_some(top..end)
}

/// `plan` with the size of the free `rows` ([`rows`]) when it asks for a desktop of the whole upright `window`'s size,
/// which only a Host that can make one is asked for. A size the person chose, a wide desktop and a turned picture stay
/// as they are.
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
