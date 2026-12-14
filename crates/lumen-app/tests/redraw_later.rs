//! B10: a redraw asked for while a frame is drawn must not be lost.
//!
//! winit 0.30 on iOS throws away `request_redraw` calls made while it delivers `RedrawRequested` or
//! `AboutToWait`. `Loop` below follows that rule, so these tests show the shell's way around it: the redraw
//! is kept by `RedrawLater` and asked for again (as `UserEvent::Redraw`) after the frame.

use lumen_app::shell::redraw::RedrawLater;

/// The iOS rule: redraws asked for in the redraw phase are dropped; ones asked for in the event phase are
/// drawn in this loop turn.
#[derive(Default)]
struct Loop {
    in_redraw_phase: bool,
    queued: bool,
    /// Events sent to the loop itself (the shell's `UserEvent::Redraw`), handled in the next event phase.
    user_events: usize,
}

impl Loop {
    fn request_redraw(&mut self) {
        if !self.in_redraw_phase {
            self.queued = true;
        }
    }
}

/// A button tapped in this frame: its action asks for a redraw (the next screen) while the frame is drawn.
/// Returns how many frames follow without any new touch.
fn frames_after_tap(later: Option<&RedrawLater>) -> usize {
    let mut lp = Loop::default();
    let mut frames = 0;
    // The frame that sees the tap's release.
    lp.in_redraw_phase = true;
    if let Some(later) = later {
        later.begin();
        if later.ask() {
            lp.request_redraw();
        }
        if later.end() {
            lp.user_events += 1;
        }
    } else {
        lp.request_redraw();
    }
    lp.in_redraw_phase = false;
    // The loop wakes only for a user event or a queued redraw.
    for _ in 0..3 {
        if lp.user_events > 0 {
            lp.user_events -= 1;
            // `UserEvent::Redraw` is handled in the event phase: the redraw is kept.
            match later {
                Some(later) if later.ask() => lp.request_redraw(),
                Some(_) => {}
                None => lp.request_redraw(),
            }
        }
        if !std::mem::take(&mut lp.queued) {
            break;
        }
        frames += 1;
        // Nothing more is asked for in this frame.
        lp.in_redraw_phase = true;
        if let Some(later) = later {
            later.begin();
            if later.end() {
                lp.user_events += 1;
            }
        }
        lp.in_redraw_phase = false;
    }
    frames
}

#[test]
fn without_redraw_later_the_next_screen_is_never_drawn() {
    assert_eq!(frames_after_tap(None), 0);
}

#[test]
fn redraw_asked_during_a_frame_is_drawn_after_it() {
    let later = RedrawLater::default();
    assert_eq!(frames_after_tap(Some(&later)), 1);
}

#[test]
fn outside_a_frame_the_window_is_asked_at_once() {
    let later = RedrawLater::default();
    assert!(later.ask());
    assert!(!later.end(), "nothing was kept");
}

#[test]
fn kept_once_per_frame() {
    let later = RedrawLater::default();
    later.begin();
    assert!(!later.ask());
    assert!(!later.ask());
    assert!(later.end());
    later.begin();
    assert!(!later.end(), "the next frame asked for nothing");
    assert!(later.ask(), "after the frame, asked at once again");
}
