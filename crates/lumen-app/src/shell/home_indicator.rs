//! The iPhone home indicator: hidden while a Stream is up, shown on every other screen.
//!
//! During a Stream the picture runs edge to edge, so the indicator would sit over the Host's taskbar. lumen asks
//! iOS to hide it and to defer the bottom edge's system gesture, so the first swipe up goes to the Stream (and a
//! stray trackpad drag near the bottom does not leave lumen); a second swipe up still reaches the system. The Edge
//! menu, opened from the left edge, stays the way out of a Stream. On other platforms this does nothing.

use super::Screen;

/// What lumen last asked of the home indicator, so the system is only told when that changes.
#[derive(Debug, Default)]
pub struct HomeIndicator {
    hidden: Option<bool>,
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
            Screen::Connecting { .. } => Shown::Connecting,
            Screen::Stream(_) => Shown::Stream,
        }
    }

    /// Whether the home indicator should be hidden on this screen: only on the Stream.
    fn hides_indicator(self) -> bool {
        match self {
            Shown::Stream => true,
            Shown::Hosts | Shown::Pairing | Shown::Connecting => false,
        }
    }
}

/// Whether the home indicator should be hidden on `screen`.
pub(super) fn hidden_on(screen: &Screen) -> bool {
    Shown::of(screen).hides_indicator()
}

impl HomeIndicator {
    /// Asks the system to hide or show the indicator for `screen`, when that differs from the last request.
    /// Returns whether it asked.
    pub(super) fn follow(&mut self, window: &winit::window::Window, screen: &Screen) -> bool {
        let hidden = hidden_on(screen);
        if !self.update(hidden) {
            return false;
        }
        apply(window, hidden);
        true
    }

    /// Records `hidden`; true when it differs from the last one recorded.
    fn update(&mut self, hidden: bool) -> bool {
        if self.hidden == Some(hidden) {
            return false;
        }
        self.hidden = Some(hidden);
        true
    }
}

#[cfg(target_os = "ios")]
fn apply(window: &winit::window::Window, hidden: bool) {
    use winit::platform::ios::{ScreenEdge, WindowExtIOS};
    window.set_prefers_home_indicator_hidden(hidden);
    window.set_preferred_screen_edges_deferring_system_gestures(if hidden {
        ScreenEdge::BOTTOM
    } else {
        ScreenEdge::NONE
    });
}

#[cfg(not(target_os = "ios"))]
fn apply(_window: &winit::window::Window, _hidden: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_stream_hides_the_indicator() {
        assert!(Shown::Stream.hides_indicator());
        assert!(!Shown::Hosts.hides_indicator());
        assert!(!Shown::Pairing.hides_indicator());
        assert!(!Shown::Connecting.hides_indicator());
    }

    #[test]
    fn hosts_and_connecting_keep_the_indicator() {
        assert_eq!(Shown::of(&Screen::Hosts), Shown::Hosts);
        assert!(!hidden_on(&Screen::Hosts));
        assert!(!hidden_on(&Screen::Connecting {
            host: "desk".into()
        }));
    }

    #[test]
    fn pairing_keeps_the_indicator() {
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
        assert!(!hidden_on(&screen));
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
