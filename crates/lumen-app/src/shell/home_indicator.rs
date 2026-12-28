//! The iPhone home indicator: dimmed while a Stream is up, plain on every other screen.
//!
//! During a Stream the picture runs edge to edge, down to where iOS makes its swipe up. lumen asks iOS to defer the
//! bottom edge's system gesture, so the first swipe up goes to the Stream (and a stray trackpad drag near the bottom
//! does not leave lumen); a second swipe right after it still reaches the system. iOS should dim the indicator meanwhile
//! (screenshots do not show it, so a person has to look).
//! lumen does not ask to hide it: iOS ignores the deferral while the indicator is auto-hidden, and the first swipe
//! then leaves lumen (B118). The Edge menu, opened from the left edge, stays the way out of a Stream. On other
//! platforms this does nothing.

use super::Screen;

/// What lumen last asked of the home indicator, so the system is only told when that changes.
#[derive(Debug, Default)]
pub struct HomeIndicator {
    deferring: Option<bool>,
}

/// Which screen is up, without what it holds (a Stream's state cannot be built in a test).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Hosts,
    Pairing,
    Connecting,
    Stream,
}

impl Shown {
    fn of(screen: &Screen) -> Self {
        match screen {
            Screen::Hosts => Shown::Hosts,
            Screen::Pairing { .. } => Shown::Pairing,
            Screen::Connecting => Shown::Connecting,
            Screen::Stream(_) => Shown::Stream,
        }
    }

    /// Whether the first swipe up from the bottom edge goes to this screen, not to iOS: only on the Stream.
    fn defers_swipe(self) -> bool {
        match self {
            Shown::Stream => true,
            Shown::Hosts | Shown::Pairing | Shown::Connecting => false,
        }
    }
}

/// Whether the first swipe up from the bottom edge goes to `screen`, not to iOS.
pub(super) fn defers_on(screen: &Screen) -> bool {
    Shown::of(screen).defers_swipe()
}

impl HomeIndicator {
    /// Asks the system to defer its swipe up (`deferring`) or not, when that differs from the last request.
    /// Returns whether it asked.
    pub(super) fn follow(&mut self, window: &winit::window::Window, deferring: bool) -> bool {
        if !self.update(deferring) {
            return false;
        }
        apply(window, deferring);
        true
    }

    /// Records `deferring`; true when it differs from the last one recorded.
    fn update(&mut self, deferring: bool) -> bool {
        if self.deferring == Some(deferring) {
            return false;
        }
        self.deferring = Some(deferring);
        true
    }
}

#[cfg(target_os = "ios")]
fn apply(window: &winit::window::Window, deferring: bool) {
    use winit::platform::ios::{ScreenEdge, WindowExtIOS};
    // Never set_prefers_home_indicator_hidden beside this: it turns the deferral off.
    window.set_preferred_screen_edges_deferring_system_gestures(if deferring {
        ScreenEdge::BOTTOM
    } else {
        ScreenEdge::NONE
    });
}

#[cfg(not(target_os = "ios"))]
fn apply(_window: &winit::window::Window, _deferring: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_stream_defers_the_swipe() {
        assert!(Shown::Stream.defers_swipe());
        assert!(!Shown::Hosts.defers_swipe());
        assert!(!Shown::Pairing.defers_swipe());
        assert!(!Shown::Connecting.defers_swipe());
    }

    #[test]
    fn hosts_and_connecting_leave_the_swipe_to_ios() {
        assert_eq!(Shown::of(&Screen::Hosts), Shown::Hosts);
        assert!(!defers_on(&Screen::Hosts));
        assert!(!defers_on(&Screen::Connecting));
    }

    #[test]
    fn pairing_leaves_the_swipe_to_ios() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let task = rt.spawn(async {});
        let screen = Screen::Pairing {
            host: "desk".into(),
            address: "10.0.0.2".into(),
            pin: None,
            pin_ready: false,
            task,
        };
        assert!(!defers_on(&screen));
    }

    #[test]
    fn asks_only_when_the_screen_changes() {
        let mut h = HomeIndicator::default();
        assert!(h.update(false), "the first screen is always told");
        assert!(!h.update(false));
        assert!(h.update(true), "a Stream starts");
        assert!(!h.update(true));
        assert!(h.update(false), "back on the Host list");
    }
}
