//! Android's status bar: hidden while a Stream is up on a phone held sideways, shown everywhere else.
//!
//! lumen's window runs edge to edge, so the status bar lies over it. Sideways, the picture at its fit reaches the top
//! edge, and the bar would cover the top of the Host's desktop (its title bars or menu bar). Upright, a
//! wide desktop at its fit stays clear of the bar, which then shows as on the Host list (a desktop as tall as the
//! screen may still reach under it: R72). A swipe down from the top edge brings a hidden bar back for a moment. iOS hides its status bar sideways by itself; on other platforms this does nothing.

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
    use super::*;

    #[test]
    fn hides_only_over_a_stream_held_sideways() {
        assert!(hides(true, (2400, 1080)));
        assert!(!hides(true, (1080, 2400)), "upright");
        assert!(!hides(false, (2400, 1080)), "the Host list, sideways");
        assert!(!hides(false, (1080, 2400)));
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
