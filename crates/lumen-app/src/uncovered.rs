//! The part of an upright phone's window that the bars over it leave free for the Host's picture.
//!
//! On Android the window runs under the status bar and the navigation bar. A desktop as tall as the screen would have
//! its top and its bottom under them, so its picture is fitted between them.

use std::ops::Range;

/// The rows (pixels from the top) of a `window` (width, height) held upright that stay free when bars cover its first
/// `top` and its last `bottom` rows. `None` when the whole window is the picture's: nothing covers it, nothing would
/// be left of it, or it is not upright, where the height is too short to give any away.
pub fn rows(window: (u32, u32), top: u32, bottom: u32) -> Option<Range<u32>> {
    let end = window.1.saturating_sub(bottom);
    let covered = top > 0 || bottom > 0;
    (window.1 > window.0 && covered && end > top).then_some(top..end)
}
