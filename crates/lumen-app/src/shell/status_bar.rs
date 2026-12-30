//! A phone's status bar, and the part of the window that it and the other bars leave clear for the picture.
//!
//! Android's is hidden while a Stream is up on a phone held sideways, and shown everywhere else. lumen's window runs
//! edge to edge, so the status bar lies over it. Sideways, the picture reaches the top edge, and the bar would cover
//! the top of the Host's desktop (its title bars or menu bar); the picture ends above the docked Keyboard toolbar
//! and beside a three-button navigation bar, which stands at the window's side there ([`clear_part`]). Upright, the
//! bar shows as on the Host list: a wide desktop at its fit stays clear of it, and one as tall as the screen is fitted
//! into the rows between it and the toolbar. It is not hidden there: with the bar gone, Android keeps the
//! window out of a camera cutout's rows, so the picture would gain nothing. A swipe down from the top edge brings a
//! hidden bar back for a moment.
//!
//! On iOS nothing is asked of the status bar. Sideways, the picture ends above the docked Keyboard toolbar too, but keeps
//! the window's whole width, beside the Dynamic Island as well; the iOS 27.2 Simulator still draws the clock over it
//! (B153). Upright, the status bar and Dynamic Island lie over the window as Android's bar does, and the picture is
//! fitted the same way. Other platforms have neither.

use egui::SafeAreaInsets;
use lumen_render::ClearPart;

use super::overlay::extra_keys::ROW_HEIGHT;
use crate::uncovered;

/// Whether a picture held sideways stays clear of what covers the window's sides too: Android's navigation bar. On iOS
/// it runs from edge to edge there.
pub(super) const CLEAR_OF_SIDES: bool = cfg!(target_os = "android");

/// The part of a phone's window that the status bar, a camera cutout or the Dynamic Island, the docked Keyboard toolbar
/// and the navigation bar or home indicator leave clear for the Host's picture. `size` is the whole window's that the
/// picture is drawn in, in pixels at `scale` per point: on iOS not winit's inner size, which is the safe area's.
/// Sideways the top row is always clear: a Stream hides the status bar there ([`hides`]), which may still show while
/// the Stream's size is picked. Without `clear_of_sides` ([`CLEAR_OF_SIDES`]) every column is clear sideways. `None`: the
/// picture has the whole window. The part stays the same while the Soft keyboard or the More keys are up.
pub(super) fn clear_part(
    size: (u32, u32),
    insets: Option<SafeAreaInsets>,
    scale: f32,
    clear_of_sides: bool,
) -> Option<ClearPart> {
    let insets = insets?.0;
    let px = |points: f32| (points * scale).round() as u32;
    let sideways = hides(true, size);
    let top = if sideways { 0 } else { px(insets.top) };
    let (left, right) =
        if sideways && !clear_of_sides { (0, 0) } else { (px(insets.left), px(insets.right)) };
    uncovered::part(size, (left, top, right, px(insets.bottom + ROW_HEIGHT)))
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
        let clear = clear_part(window, insets(128.0 / 2.625, 0.0, 48.0), 2.625, true).expect("bars cover it");
        assert_eq!((clear.columns, clear.rows), ((0, 1080), (128, 2158)), "up to the docked Keyboard toolbar");
        let fit = |stream| {
            Placement::compute_clear(stream, window, clear, ScalingMode::Linear, Rotation::None)
        };
        assert_eq!(fit((1080, 2400)).y, 128, "the desktop's top row is right below the bar");
        assert_eq!(fit((1920, 1080)).y, 896, "a 16:9 desktop stays in the middle");
        assert_eq!(clear_part(window, None, 2.625, true), None, "no insets known yet");
    }

    #[test]
    fn sideways_the_desktop_is_clear_of_the_keyboard_toolbar_and_the_navigation_bar() {
        // The emulator hst34 again, with its navigation bar on the right (B148b, B154).
        let window = (2272, 1080);
        let insets = |top| Some(SafeAreaInsets(MarginF32 { left: 0.0, top, right: 48.0, bottom: 0.0 }));
        let clear = clear_part(window, insets(0.0), 2.625, true).expect("the toolbar covers it");
        assert_eq!(clear.rows, (0, 964), "from the top edge to the docked Keyboard toolbar");
        assert_eq!(clear.columns, (0, 2146), "up to the navigation bar");
        let fit = Placement::compute_clear(window, window, clear, ScalingMode::Linear, Rotation::None);
        assert!(fit.y + fit.height <= 964, "{fit:?}");
        assert!(fit.x + fit.width <= 2146, "the navigation bar covers the taskbar's clock: {fit:?}");
        // Turned the other way, the navigation bar is on the left.
        let other = Some(SafeAreaInsets(MarginF32 { left: 48.0, top: 0.0, right: 0.0, bottom: 0.0 }));
        assert_eq!(clear_part(window, other, 2.625, true).map(|clear| clear.columns), Some((126, 2272)));
        // The Host list still shows the status bar when the Stream's size is picked.
        assert_eq!(clear_part(window, insets(24.0), 2.625, true), Some(clear));
    }

    #[test]
    fn on_an_iphone_the_desktop_is_clear_of_the_bars_upright_and_of_the_toolbar_sideways() {
        // The Simulator's iPhone 18 Pro (R75, B153, B158).
        let insets = |top, side, bottom| {
            Some(SafeAreaInsets(MarginF32 { left: side, top, right: side, bottom }))
        };
        let upright = clear_part((1206, 2622), insets(62.0, 0.0, 34.0), 3.0, false);
        let clear = ClearPart { columns: (0, 1206), rows: (186, 2388) };
        assert_eq!(upright, Some(clear), "from the status bar to the docked Keyboard toolbar");
        let window = (2622, 1206);
        let clear = clear_part(window, insets(0.0, 62.0, 21.0), 3.0, false).expect("the toolbar covers it");
        assert_eq!(clear.rows, (0, 1011), "from the top edge to the docked Keyboard toolbar");
        assert_eq!(clear.columns, (0, 2622), "from edge to edge, beside the Dynamic Island too");
        for stream in [window, (1920, 1080)] {
            let fit = Placement::compute_clear(stream, window, clear, ScalingMode::Linear, Rotation::None);
            assert!(fit.y + fit.height <= 1011, "the toolbar covers the taskbar: {fit:?}");
        }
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
