//! The edge menu of option A (docs/ux.md): a swipe in from the left edge of the phone Stream screen opens it,
//! and nothing of that swipe reaches the Host; taps and drags that only start at the edge still do.

use lumen_app::keymap::HostKeyboard;
use lumen_app::shell::actions::ctrl_alt_del;
use lumen_app::shell::phone_shots;
use lumen_app::shell::touch::{EDGE_WAIT_MS, EdgeStep, EdgeSwipe, TouchResult, TouchTrackpad};
use lumen_input::{
    Action, Bindings, ComboEngine, Gesture, GestureMap, Key, KeyEvent, Output, TouchCommand,
    TouchEvent, TouchPhase as Phase, TrackpadConfig,
};
use lumen_proto::input::{
    self as proto_input, InputPacket, Key as HostKey, Modifiers, MouseButton, key_packet,
};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

/// A phone at 2 pixels per point: the 20-point edge is 40 pixels wide.
const SCALE: f64 = 2.0;

fn ev(id: u64, phase: Phase, x: f64, y: f64, t: u64) -> TouchEvent {
    TouchEvent::new(id, phase, x, y, t)
}

fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
    Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    }
}

fn trackpad() -> TouchTrackpad {
    let config = TrackpadConfig {
        sensitivity: 1.0,
        ..TrackpadConfig::default()
    };
    TouchTrackpad::with_config(config, GestureMap::default(), SCALE)
}

fn feed(pad: &mut TouchTrackpad, events: &[(u64, Touch)]) -> TouchResult {
    let mut all = TouchResult::default();
    for (t, e) in events {
        let r = pad.touch_at(e, *t);
        all.packets.extend(r.packets);
        all.actions.extend(r.actions);
        all.open_edge_menu |= r.open_edge_menu;
    }
    all
}

#[test]
fn a_swipe_right_from_the_left_edge_opens_the_menu() {
    let mut edge = EdgeSwipe::new();
    assert_eq!(
        edge.touch(ev(1, Phase::Started, 10.0, 400.0, 0), 0, SCALE),
        EdgeStep::Held
    );
    assert_eq!(
        edge.touch(ev(1, Phase::Moved, 40.0, 404.0, 30), 0, SCALE),
        EdgeStep::Held
    );
    // 45 points right of where it started, hardly up or down.
    assert_eq!(
        edge.touch(ev(1, Phase::Moved, 100.0, 410.0, 60), 0, SCALE),
        EdgeStep::Open
    );
    // The rest of that finger is dropped, its end too.
    assert_eq!(
        edge.touch(ev(1, Phase::Moved, 200.0, 410.0, 90), 0, SCALE),
        EdgeStep::Held
    );
    assert_eq!(
        edge.touch(ev(1, Phase::Ended, 200.0, 410.0, 120), 0, SCALE),
        EdgeStep::Held
    );
    // The next touch away from the edge is the trackpad's again.
    let next = ev(2, Phase::Started, 300.0, 400.0, 500);
    assert_eq!(edge.touch(next, 0, SCALE), EdgeStep::Pass(next));
}

#[test]
fn touches_away_from_the_edge_pass_straight_through() {
    let mut edge = EdgeSwipe::new();
    // 25 points in: past the 20-point edge.
    for e in [
        ev(1, Phase::Started, 50.0, 400.0, 0),
        ev(1, Phase::Moved, 200.0, 400.0, 20),
        ev(1, Phase::Ended, 200.0, 400.0, 40),
    ] {
        assert_eq!(edge.touch(e, 0, SCALE), EdgeStep::Pass(e));
    }
}

#[test]
fn a_tap_at_the_edge_is_handed_back_when_the_finger_lifts() {
    let mut edge = EdgeSwipe::new();
    let down = ev(1, Phase::Started, 6.0, 300.0, 0);
    let up = ev(1, Phase::Ended, 8.0, 302.0, 80);
    assert_eq!(edge.touch(down, 0, SCALE), EdgeStep::Held);
    assert_eq!(edge.touch(up, 0, SCALE), EdgeStep::Release(vec![down, up]));
    assert!(!edge.pending());
}

#[test]
fn moving_up_or_down_from_the_edge_is_a_trackpad_drag() {
    let mut edge = EdgeSwipe::new();
    let down = ev(1, Phase::Started, 10.0, 300.0, 0);
    let small = ev(1, Phase::Moved, 14.0, 330.0, 20);
    let far = ev(1, Phase::Moved, 30.0, 400.0, 40);
    assert_eq!(edge.touch(down, 0, SCALE), EdgeStep::Held);
    assert_eq!(edge.touch(small, 0, SCALE), EdgeStep::Held);
    // 50 points down: past the slop.
    assert_eq!(
        edge.touch(far, 0, SCALE),
        EdgeStep::Release(vec![down, small, far])
    );
    // A move right after that is the trackpad's, not a swipe.
    let right = ev(1, Phase::Moved, 200.0, 400.0, 60);
    assert_eq!(edge.touch(right, 0, SCALE), EdgeStep::Pass(right));
}

#[test]
fn a_diagonal_more_up_than_across_does_not_open_it() {
    let mut edge = EdgeSwipe::new();
    let down = ev(1, Phase::Started, 10.0, 300.0, 0);
    // 45 points right but 30 points down: steeper than one in two, and past the slop.
    let diag = ev(1, Phase::Moved, 100.0, 360.0, 40);
    edge.touch(down, 0, SCALE);
    assert_eq!(
        edge.touch(diag, 0, SCALE),
        EdgeStep::Release(vec![down, diag])
    );
}

#[test]
fn a_second_finger_or_one_already_down_is_never_an_edge_swipe() {
    let mut edge = EdgeSwipe::new();
    // Another finger already on the trackpad: two-finger scroll that starts at the edge.
    let e = ev(2, Phase::Started, 10.0, 300.0, 0);
    assert_eq!(edge.touch(e, 1, SCALE), EdgeStep::Pass(e));

    let mut edge = EdgeSwipe::new();
    let first = ev(1, Phase::Started, 10.0, 300.0, 0);
    let second = ev(2, Phase::Started, 300.0, 300.0, 30);
    assert_eq!(edge.touch(first, 0, SCALE), EdgeStep::Held);
    assert_eq!(
        edge.touch(second, 0, SCALE),
        EdgeStep::Release(vec![first, second])
    );
}

#[test]
fn a_finger_held_still_at_the_edge_goes_to_the_trackpad_in_time() {
    let mut edge = EdgeSwipe::new();
    let down = ev(1, Phase::Started, 10.0, 300.0, 100);
    edge.touch(down, 0, SCALE);
    assert_eq!(edge.deadline_ms(), Some(100 + EDGE_WAIT_MS));
    assert!(edge.tick(100 + EDGE_WAIT_MS - 1).is_empty());
    assert_eq!(edge.tick(100 + EDGE_WAIT_MS), vec![down]);
    assert_eq!(edge.deadline_ms(), None);
    // A slow swipe after that is the trackpad's.
    let late = ev(1, Phase::Moved, 120.0, 300.0, 600);
    assert_eq!(edge.touch(late, 0, SCALE), EdgeStep::Pass(late));
}

#[test]
fn the_trackpad_opens_the_menu_and_sends_the_host_nothing() {
    let mut pad = trackpad();
    let out = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 10.0, 400.0)),
            (20, touch(1, TouchPhase::Moved, 60.0, 402.0)),
            (40, touch(1, TouchPhase::Moved, 120.0, 404.0)),
            (60, touch(1, TouchPhase::Moved, 300.0, 404.0)),
            (80, touch(1, TouchPhase::Ended, 300.0, 404.0)),
        ],
    );
    assert!(out.open_edge_menu);
    assert!(out.packets.is_empty(), "{:?}", out.packets);
}

#[test]
fn a_tap_at_the_edge_still_clicks_on_the_host() {
    let mut pad = trackpad();
    let out = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 10.0, 400.0)),
            (60, touch(1, TouchPhase::Ended, 10.0, 400.0)),
        ],
    );
    assert!(!out.open_edge_menu);
    assert_eq!(
        out.packets,
        vec![
            proto_input::mouse_button_packet(MouseButton::Left, true),
            proto_input::mouse_button_packet(MouseButton::Left, false),
        ]
    );
}

#[test]
fn a_drag_down_from_the_edge_moves_the_pointer() {
    let mut pad = trackpad();
    let out = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 10.0, 300.0)),
            (40, touch(1, TouchPhase::Moved, 10.0, 400.0)),
            (60, touch(1, TouchPhase::Ended, 10.0, 400.0)),
        ],
    );
    assert!(!out.open_edge_menu);
    assert_eq!(out.packets, proto_input::mouse_motion_packets(0, 100));
}

/// Ctrl, Alt and Delete down, then up in the opposite order.
fn ctrl_alt_del_keys() -> Vec<InputPacket> {
    let both = Modifiers::CTRL | Modifiers::ALT;
    vec![
        key_packet(HostKey::LeftCtrl, true, Modifiers::CTRL),
        key_packet(HostKey::LeftAlt, true, both),
        key_packet(HostKey::Delete, true, both),
        key_packet(HostKey::Delete, false, both),
        key_packet(HostKey::LeftAlt, false, Modifiers::CTRL),
        key_packet(HostKey::LeftCtrl, false, Modifiers::NONE),
    ]
}

/// The packets the shell sends for `action` when nothing is held.
fn sent_for(action: Action) -> Vec<InputPacket> {
    assert_eq!(action, Action::SendCtrlAltDel);
    let mut engine = ComboEngine::new(Bindings::default());
    ctrl_alt_del(&mut engine, &mut HostKeyboard::default())
}

#[test]
fn a_gesture_bound_to_ctrl_alt_del_sends_its_keys() {
    let mut map = GestureMap::empty();
    map.set(
        Gesture::TwoFingerTap,
        Some(TouchCommand::Action(Action::SendCtrlAltDel)),
    );
    let mut pad = TouchTrackpad::with_config(TrackpadConfig::default(), map, SCALE);
    let out = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 300.0, 300.0)),
            (10, touch(2, TouchPhase::Started, 400.0, 300.0)),
            (80, touch(1, TouchPhase::Ended, 300.0, 300.0)),
            (90, touch(2, TouchPhase::Ended, 400.0, 300.0)),
        ],
    );
    assert!(out.packets.is_empty(), "{:?}", out.packets);
    assert_eq!(out.actions, [Action::SendCtrlAltDel]);
    assert_eq!(sent_for(out.actions[0]), ctrl_alt_del_keys());
}

#[test]
fn the_menus_ctrl_alt_del_sends_its_keys() {
    let action = phone_shots::edge_menu_action(egui::vec2(393.0, 852.0), "Ctrl+Alt+Del");
    assert_eq!(action, Some(Action::SendCtrlAltDel));
    assert_eq!(sent_for(action.unwrap()), ctrl_alt_del_keys());
}

/// A key the Host still holds is let go first, as by the Key combo.
#[test]
fn ctrl_alt_del_lets_go_of_a_held_key_first() {
    let mut engine = ComboEngine::new(Bindings::default());
    let mut keyboard = HostKeyboard::default();
    for output in engine.key(KeyEvent::down(Key::A)) {
        let Output::Host(event) = output else {
            panic!("{output:?}")
        };
        keyboard.engine_event(event);
    }
    let mut want = vec![key_packet(HostKey::A, false, Modifiers::NONE)];
    want.extend(ctrl_alt_del_keys());
    assert_eq!(ctrl_alt_del(&mut engine, &mut keyboard), want);
    assert_eq!(keyboard.modifiers(), Modifiers::NONE);
}
