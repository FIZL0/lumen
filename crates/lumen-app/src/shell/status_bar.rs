//! Android's status bar: hidden while a Stream is up on a phone held sideways, shown everywhere else.
//!
//! lumen's window runs edge to edge, so the status bar lies over it. Sideways, the picture at its fit reaches the top
//! edge, and the bar would cover the top of the Host's desktop (its title bars or menu bar). There the picture only
//! stays above the docked Keyboard toolbar ([`clear_rows`]). Upright, the bar shows
//! as on the Host list: a wide desktop at its fit stays clear of it, and one as tall as the screen is fitted into the
//! rows between it and the docked Keyboard toolbar ([`clear_rows`]). It is not hidden there: with the bar gone,
//! Android keeps the window out of a camera cutout's rows, so the picture would gain nothing. A swipe down from the
//! top edge brings a hidden bar back for a moment. iOS hides its status bar sideways by itself; on other platforms
//! this does nothing.

use std::ops::Range;

use egui::SafeAreaInsets;

use super::overlay::extra_keys::ROW_HEIGHT;
use crate::uncovered;

/// The rows of a phone's window (`size`, in pixels at `scale` per point) that the status bar, a camera cutout, the
/// docked Keyboard toolbar and the navigation bar leave clear for the Host's picture. Sideways the top row is always
/// clear: a Stream hides the status bar there ([`hides`]), which may still show while the Stream's size is picked.
/// `None`: the picture has the whole window. The rows stay the same while the Soft keyboard or the More keys are up.
pub(super) fn clear_rows(size: (u32, u32), insets: Option<SafeAreaInsets>, scale: f32) -> Option<Range<u32>> {
    let insets = insets?.0;
    let px = |points: f32| (points * scale).round() as u32;
    let top = if hides(true, size) { 0 } else { px(insets.top) };
    uncovered::rows(size, top, px(insets.bottom + ROW_HEIGHT))
}

/// What lumen last asked of the status bar, so the system is only told when that changes.
#[derive(Debug, Default)]
pub struct StatusBar {
    hidden: Option<bool>,
}

/// Whether the status bar goes away: only over a Stream (`streaming`) in a window (`size`, in pixels) wider than tall.
pub(super) fn hides(streaming: bool, size: (u32, u32)) -> bool {
    streaming && size.0 > size.1
}

impl StatusBar {
    /// Asks the system to hide the status bar (`hidden`) or show it, when that differs from the last request.
    pub(super) fn follow(&mut self, hidden: bool) {
        if self.update(hidden) {
            apply(hidden);
        }
    }

    /// Records `hidden`; true when it differs from the last one recorded.
    fn update(&mut self, hidden: bool) -> bool {
        self.hidden.replace(hidden) != Some(hidden)
    }
}

#[cfg(target_os = "android")]
fn apply(hidden: bool) {
    super::game_activity::hide_status_bar(hidden);
}

#[cfg(not(target_os = "android"))]
fn apply(_hidden: bool) {}

#[cfg(test)]
mod tests {
    use egui::epaint::MarginF32;
    use lumen_render::{Placement, Rotation, ScalingMode};

    use super::*;

    #[test]
    fn hides_only_over_a_stream_held_sideways() {
        assert!(hides(true, (2400, 1080)));
        assert!(!hides(true, (1080, 2400)), "upright");
        assert!(!hides(false, (2400, 1080)), "the Host list, sideways");
        assert!(!hides(false, (1080, 2400)));
    }

    #[test]
    fn upright_the_bar_stays_and_a_tall_desktop_starts_below_it() {
        // The emulator hst34 with Apollo's Virtual display (R72, B147).
        let window = (1080, 2400);
        assert!(!hides(true, window));
        let insets = |top, right, bottom| {
            Some(SafeAreaInsets(MarginF32 { left: 0.0, top, right, bottom }))
        };
        let clear = clear_rows(window, insets(128.0 / 2.625, 0.0, 48.0), 2.625).expect("bars cover it");
        assert_eq!(clear, 128..2158, "up to the docked Keyboard toolbar");
        let fit = |stream| {
            Placement::compute_clear(stream, window, clear.clone(), ScalingMode::Linear, Rotation::None)
        };
        assert_eq!(fit((1080, 2400)).y, 128, "the desktop's top row is right below the bar");
        assert_eq!(fit((1920, 1080)).y, 896, "a 16:9 desktop stays in the middle");
        assert_eq!(clear_rows(window, None, 2.625), None, "no insets known yet");
    }

    #[test]
    fn sideways_the_desktop_ends_above_the_keyboard_toolbar() {
        // The emulator hst34 again, with its navigation bar on the right (B148b).
        let window = (2272, 1080);
        let insets = |top| Some(SafeAreaInsets(MarginF32 { left: 0.0, top, right: 48.0, bottom: 0.0 }));
        let clear = clear_rows(window, insets(0.0), 2.625).expect("the toolbar covers it");
        assert_eq!(clear, 0..964, "from the top edge to the docked Keyboard toolbar");
        let fit = Placement::compute_clear(window, window, clear.clone(), ScalingMode::Linear, Rotation::None);
        assert!(fit.y + fit.height <= 964, "{fit:?}");
        // The Host list still shows the status bar when the Stream's size is picked.
        assert_eq!(clear_rows(window, insets(24.0), 2.625), Some(clear));
    }

    #[test]
    fn asks_only_when_it_changes() {
        let mut bar = StatusBar::default();
        assert!(bar.update(false), "a new window is always told");
        assert!(!bar.update(false));
        assert!(bar.update(true), "turned sideways during a Stream");
        assert!(!bar.update(true));
        assert!(bar.update(false), "back on the Host list");
    }
}
