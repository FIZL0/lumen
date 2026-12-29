//! The window's size and fullscreen are remembered from one run to the next (F84).

use std::time::{Duration, Instant};

use lumen_app::shell::window_state::{FullscreenOnceOpen, WindowState};

fn written(text: &str) -> WindowState {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("window.toml"), text).unwrap();
    WindowState::load(dir.path())
}

#[test]
fn the_saved_state_is_read_back() {
    let dir = tempfile::tempdir().unwrap();
    // The config dir may not be there yet.
    let dir = dir.path().join("lumen");
    let mut state = WindowState::load(&dir);
    assert_eq!(state, WindowState::default());

    state.seen((1500, 900), 1.0, false, false);
    state.save(&dir).unwrap();
    let read = WindowState::load(&dir);
    assert_eq!(
        read,
        WindowState {
            size: Some((1500, 900)),
            fullscreen: false,
            maximized: false
        }
    );

    state.seen((2560, 1440), 1.0, true, false);
    state.save(&dir).unwrap();
    let read = WindowState::load(&dir);
    assert_eq!(
        read,
        WindowState {
            size: Some((1500, 900)),
            fullscreen: true,
            maximized: false
        }
    );
}

#[test]
fn nonsense_sizes_are_ignored() {
    for size in [
        "[0, 0]",
        "[1280, 3]",
        "[10, 800]",
        "[4000000000, 800]",
        "[1280, 16385]",
    ] {
        let state = written(&format!("size = {size}\nfullscreen = true\n"));
        assert_eq!(state.size, None, "{size}");
        assert!(
            state.fullscreen,
            "{size}: the rest of the file still counts"
        );
    }
    for text in [
        "",
        "size = [-5, 800]",
        "size = \"big\"",
        "size = [1280]",
        "not toml at all [",
    ] {
        assert_eq!(written(text), WindowState::default(), "{text}");
    }
}

#[test]
fn a_fullscreen_or_maximized_window_keeps_the_size_to_go_back_to() {
    let mut state = WindowState::default();
    state.seen((1500, 900), 1.0, false, false);
    state.seen((1920, 1040), 1.0, false, true);
    assert_eq!(
        state,
        WindowState {
            size: Some((1500, 900)),
            fullscreen: false,
            maximized: true
        }
    );
    state.seen((1920, 1080), 1.0, true, false);
    assert_eq!(
        state,
        WindowState {
            size: Some((1500, 900)),
            fullscreen: true,
            maximized: true
        }
    );
    state.seen((1400, 800), 1.0, false, false);
    assert_eq!(
        state,
        WindowState {
            size: Some((1400, 800)),
            fullscreen: false,
            maximized: false
        }
    );
}

#[test]
fn a_minimized_window_changes_nothing() {
    let mut state = WindowState::default();
    state.seen((1500, 900), 1.0, false, true);
    let before = state;
    state.seen((0, 0), 1.0, false, false);
    assert_eq!(state, before);
}

#[test]
fn the_size_is_kept_in_logical_points() {
    let mut state = WindowState::default();
    state.seen((3000, 1800), 2.0, false, false);
    assert_eq!(state.size, Some((1500, 900)));
}

#[test]
fn the_window_opens_no_larger_than_the_screen() {
    let state = WindowState {
        size: Some((3000, 900)),
        ..WindowState::default()
    };
    assert_eq!(state.opening_size(Some((1920, 1080))), Some((1920, 900)));
    assert_eq!(state.opening_size(Some((3840, 2160))), Some((3000, 900)));
    // No screen named, or one with no size.
    assert_eq!(state.opening_size(None), Some((3000, 900)));
    assert_eq!(state.opening_size(Some((0, 0))), Some((3000, 900)));
    assert_eq!(
        WindowState::default().opening_size(Some((1920, 1080))),
        None
    );
}

#[test]
fn fullscreen_waits_for_the_focus_and_settles() {
    let start = Instant::now();
    let mut once_open = FullscreenOnceOpen::WaitsForFocus;
    assert!(!once_open.ask(start, false, false));
    assert_eq!(once_open.deadline(false), None);
    assert!(once_open.ask(start, true, false));
    // Asked for once, not again while it is fullscreen.
    let settled = start + FullscreenOnceOpen::SETTLES;
    assert_eq!(once_open.deadline(true), Some(settled));
    assert!(!once_open.ask(settled - Duration::from_millis(1), true, true));
    assert_ne!(once_open, FullscreenOnceOpen::Settled);
    assert!(!once_open.ask(settled, true, true));
    assert_eq!(once_open, FullscreenOnceOpen::Settled);
    // Leaving fullscreen later is the person's choice.
    assert!(!once_open.ask(settled + FullscreenOnceOpen::RETRY, true, false));
}

#[test]
fn a_try_after_a_refusal_settles_too() {
    let start = Instant::now();
    let mut once_open = FullscreenOnceOpen::WaitsForFocus;
    assert!(once_open.ask(start, true, false));
    let again = start + FullscreenOnceOpen::RETRY;
    assert!(once_open.ask(again, true, false));
    assert!(!once_open.ask(again + FullscreenOnceOpen::SETTLES, true, true));
    assert_eq!(once_open, FullscreenOnceOpen::Settled);
}

#[test]
fn refused_fullscreen_is_asked_for_again_but_not_for_ever() {
    let mut now = Instant::now();
    let mut once_open = FullscreenOnceOpen::WaitsForFocus;
    assert!(once_open.ask(now, true, false));
    assert!(!once_open.ask(now, true, false), "not before the retry time");
    for _ in 1..FullscreenOnceOpen::TRIES {
        now = once_open.deadline(false).unwrap();
        // The other app may have the focus back by now.
        assert!(once_open.ask(now, false, false));
    }
    now = once_open.deadline(false).unwrap();
    assert!(!once_open.ask(now, true, false));
    assert_eq!(once_open, FullscreenOnceOpen::Settled);
}
