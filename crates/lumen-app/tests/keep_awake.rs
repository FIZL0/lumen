//! F67: when the platform's keep-awake is held and given back. Offline: the hold is a counter, not the platform's.

use std::cell::Cell;
use std::rc::Rc;

use lumen_app::shell::keep_awake::KeepAwake;

/// Counts the holds taken and the ones still held.
#[derive(Clone, Default)]
struct Platform {
    taken: Rc<Cell<u32>>,
    held: Rc<Cell<u32>>,
}

struct Hold(Rc<Cell<u32>>);

impl Platform {
    fn hold(&self) -> Option<Hold> {
        self.taken.set(self.taken.get() + 1);
        self.held.set(self.held.get() + 1);
        Some(Hold(self.held.clone()))
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

#[test]
fn held_from_the_first_picture_until_the_stream_is_left() {
    let platform = Platform::default();
    let mut awake = KeepAwake::default();
    assert!(!awake.is_held(), "nothing is held on the Host list");
    awake.stream_shows(true, || platform.hold());
    assert_eq!((platform.held.get(), awake.is_held()), (1, true));
    awake.stream_shows(false, || platform.hold());
    assert_eq!((platform.held.get(), awake.is_held()), (0, false));
    // The next Stream takes it again.
    awake.stream_shows(true, || platform.hold());
    assert_eq!((platform.held.get(), platform.taken.get()), (1, 2));
}

#[test]
fn one_hold_however_often_it_is_asked_for() {
    let platform = Platform::default();
    let mut awake = KeepAwake::default();
    for _ in 0..3 {
        awake.stream_shows(true, || platform.hold());
        awake.window_visible(true, || platform.hold());
    }
    assert_eq!((platform.held.get(), platform.taken.get()), (1, 1));
}

#[test]
fn a_window_nobody_sees_holds_nothing() {
    let platform = Platform::default();
    let mut awake = KeepAwake::default();
    // Minimized during a Stream, and back.
    awake.stream_shows(true, || platform.hold());
    awake.window_visible(false, || platform.hold());
    assert_eq!(platform.held.get(), 0);
    awake.window_visible(true, || platform.hold());
    assert_eq!(platform.held.get(), 1);
    // Left while minimized: the window coming back holds nothing.
    awake.window_visible(false, || platform.hold());
    awake.stream_shows(false, || platform.hold());
    awake.window_visible(true, || platform.hold());
    assert_eq!(platform.held.get(), 0);
    // A Stream that starts in a covered window waits until it can be seen.
    awake.window_visible(false, || platform.hold());
    awake.stream_shows(true, || platform.hold());
    assert_eq!(platform.held.get(), 0);
    awake.window_visible(true, || platform.hold());
    assert_eq!(platform.held.get(), 1);
}

#[test]
fn given_back_when_lumen_quits() {
    let platform = Platform::default();
    let mut awake = KeepAwake::default();
    awake.stream_shows(true, || platform.hold());
    drop(awake);
    assert_eq!(platform.held.get(), 0);
}

#[test]
fn a_platform_that_refuses_is_asked_again_by_the_next_stream() {
    let platform = Platform::default();
    let mut awake = KeepAwake::default();
    awake.stream_shows(true, || None);
    assert!(!awake.is_held());
    awake.stream_shows(false, || platform.hold());
    awake.stream_shows(true, || platform.hold());
    assert_eq!(platform.held.get(), 1);
}
