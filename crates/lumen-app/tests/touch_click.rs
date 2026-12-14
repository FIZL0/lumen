//! A quick tap on a lumen button clicks it, whether its press and release reach egui in one frame or two.
//!
//! B10 first suspected egui lost a tap whose release came with egui-winit's PointerGone in the same frame.
//! These tests show egui clicks the button either way; the lost taps were lost redraws on iOS (see
//! `redraw_later.rs`). The events are the ones egui-winit 0.38 makes from a winit Touch Started and Ended (`State::on_touch`):
//! Touch, PointerMoved, PointerButton pressed; then Touch, PointerButton released, PointerGone.

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, TouchDeviceId, TouchId, TouchPhase};

const BUTTON_AT: Pos2 = Pos2::new(40.0, 20.0);

fn touch(phase: TouchPhase) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(1),
        id: TouchId(7),
        phase,
        pos: BUTTON_AT,
        force: None,
    }
}

fn button(pressed: bool) -> Event {
    Event::PointerButton {
        pos: BUTTON_AT,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// What egui-winit sends for a tap whose Started and Ended came before one redraw.
fn quick_tap() -> Vec<Event> {
    vec![
        touch(TouchPhase::Start),
        Event::PointerMoved(BUTTON_AT),
        button(true),
        touch(TouchPhase::End),
        button(false),
        Event::PointerGone,
    ]
}

/// Runs one frame with a "Connect" button in the top left; true when it was clicked.
fn frame(ctx: &egui::Context, events: Vec<Event>, time: f64) -> bool {
    let raw = RawInput {
        events,
        time: Some(time),
        screen_rect: Some(egui::Rect::from_min_size(
            Pos2::ZERO,
            egui::vec2(400.0, 300.0),
        )),
        ..RawInput::default()
    };
    let mut clicked = false;
    let mut output = ctx.run_ui(raw, |ui| {
        clicked = ui
            .put(
                egui::Rect::from_center_size(BUTTON_AT, egui::vec2(60.0, 30.0)),
                egui::Button::new("Connect"),
            )
            .clicked();
    });
    // No renderer here: the font texture is dropped on purpose.
    output.textures_delta.clear();
    clicked
}

fn new_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    // A first frame lays the button out, as the Host list is on screen before the tap.
    frame(&ctx, Vec::new(), 0.0);
    ctx
}

#[test]
fn tap_over_two_frames_clicks_the_button() {
    for dt in [0.016, 0.08, 0.25] {
        let ctx = new_ctx();
        let mut tap = quick_tap();
        let release = tap.split_off(3);
        let a = frame(&ctx, tap, 0.1);
        let b = frame(&ctx, release, 0.1 + dt);
        assert!(!a && b, "dt {dt}: press frame {a}, release frame {b}");
    }
}

#[test]
fn quick_tap_in_one_frame_clicks_the_button() {
    let ctx = new_ctx();
    let clicked = frame(&ctx, quick_tap(), 0.1);
    assert!(
        clicked,
        "a tap whose press and release came in one frame was lost"
    );
}
