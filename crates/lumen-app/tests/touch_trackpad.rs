//! Touch as trackpad on the phone Stream screen: synthetic winit touch sequences give the Host the relative
//! mouse, button and scroll packets a laptop trackpad would send.

use lumen_app::shell::touch::{TouchResult, TouchTrackpad};
use lumen_input::{Action, Gesture, GestureMap, TouchCommand, TrackpadConfig};
use lumen_proto::input::{self as proto_input, MouseButton};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

fn touch(id: u64, phase: TouchPhase, x: f64, y: f64) -> Touch {
    Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    }
}

/// Sensitivity 1 so finger pixels are pointer pixels; a phone at 2 pixels per point.
fn trackpad(map: GestureMap) -> TouchTrackpad {
    let config = TrackpadConfig {
        sensitivity: 1.0,
        ..TrackpadConfig::default()
    };
    TouchTrackpad::with_config(config, map, 2.0)
}

/// Feeds `(time_ms, touch)` in order and joins what comes out.
fn feed(pad: &mut TouchTrackpad, events: &[(u64, Touch)]) -> TouchResult {
    let mut all = TouchResult::default();
    for (t, ev) in events {
        let r = pad.touch_at(ev, *t);
        all.packets.extend(r.packets);
        all.actions.extend(r.actions);
    }
    all
}

#[test]
fn one_finger_drag_moves_the_pointer() {
    let mut pad = trackpad(GestureMap::default());
    let out = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 100.0, 100.0)),
            // Past the 12 px slop: the pointer moves by the whole way from the start.
            (20, touch(1, TouchPhase::Moved, 130.0, 100.0)),
            (40, touch(1, TouchPhase::Moved, 140.0, 90.0)),
            (60, touch(1, TouchPhase::Ended, 140.0, 90.0)),
        ],
    );
    let mut expected = proto_input::mouse_motion_packets(30, 0);
    expected.extend(proto_input::mouse_motion_packets(10, -10));
    assert_eq!(out.packets, expected);
    assert!(out.actions.is_empty());
}

#[test]
fn tap_clicks_the_left_button() {
    let mut pad = trackpad(GestureMap::default());
    let out = feed(
        &mut pad,
        &[
            (0, touch(7, TouchPhase::Started, 200.0, 300.0)),
            (30, touch(7, TouchPhase::Moved, 202.0, 301.0)),
            (90, touch(7, TouchPhase::Ended, 202.0, 301.0)),
        ],
    );
    assert_eq!(
        out.packets,
        vec![
            proto_input::mouse_button_packet(MouseButton::Left, true),
            proto_input::mouse_button_packet(MouseButton::Left, false),
        ]
    );
}

#[test]
fn two_finger_drag_scrolls_naturally() {
    let mut pad = trackpad(GestureMap::default());
    let out = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 100.0, 400.0)),
            (5, touch(2, TouchPhase::Started, 200.0, 400.0)),
            // Both fingers 80 px (40 points) down: the content follows, so the page scrolls up one notch.
            (30, touch(1, TouchPhase::Moved, 100.0, 480.0)),
            (30, touch(2, TouchPhase::Moved, 200.0, 480.0)),
            (60, touch(1, TouchPhase::Ended, 100.0, 480.0)),
            (60, touch(2, TouchPhase::Ended, 200.0, 480.0)),
        ],
    );
    let wheel: i32 = out
        .packets
        .iter()
        .map(|p| {
            assert_eq!(p.channel, proto_input::scroll_packet(1).channel);
            // Every packet is a vertical scroll; add up the amounts.
            let amount = |n: i16| proto_input::scroll_packet(n);
            (1..=i16::MAX)
                .find(|n| amount(*n) == *p)
                .map(i32::from)
                .expect("a vertical scroll up")
        })
        .sum();
    assert_eq!(wheel, i32::from(proto_input::WHEEL_DELTA));
    assert!(out.actions.is_empty());
}

#[test]
fn sideways_two_finger_drag_scrolls_horizontally() {
    let mut pad = trackpad(GestureMap::default());
    let out = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 100.0, 400.0)),
            (5, touch(2, TouchPhase::Started, 100.0, 500.0)),
            // Fingers 80 px to the right: what is on the left comes into view.
            (30, touch(1, TouchPhase::Moved, 180.0, 400.0)),
            (30, touch(2, TouchPhase::Moved, 180.0, 500.0)),
        ],
    );
    let left: i32 = (i16::MIN..0)
        .filter(|n| {
            out.packets
                .contains(&proto_input::horizontal_scroll_packet(*n))
        })
        .map(i32::from)
        .sum();
    assert!(left < 0, "{:?}", out.packets);
}

#[test]
fn long_press_holds_the_button_for_a_drag() {
    let mut pad = trackpad(GestureMap::default());
    let mut out = feed(&mut pad, &[(0, touch(1, TouchPhase::Started, 50.0, 50.0))]);
    out.packets.extend(pad.tick_at(600).packets);
    out.packets.extend(
        feed(
            &mut pad,
            &[
                (700, touch(1, TouchPhase::Moved, 80.0, 50.0)),
                (800, touch(1, TouchPhase::Ended, 80.0, 50.0)),
            ],
        )
        .packets,
    );
    let mut expected = vec![proto_input::mouse_button_packet(MouseButton::Left, true)];
    expected.extend(proto_input::mouse_motion_packets(30, 0));
    expected.push(proto_input::mouse_button_packet(MouseButton::Left, false));
    assert_eq!(out.packets, expected);
}

#[test]
fn losing_focus_mid_drag_lets_go_of_the_button() {
    let mut pad = trackpad(GestureMap::default());
    feed(&mut pad, &[(0, touch(1, TouchPhase::Started, 50.0, 50.0))]);
    pad.tick_at(600);
    assert_eq!(
        pad.release(),
        vec![proto_input::mouse_button_packet(MouseButton::Left, false)]
    );
    // Nothing is held any more.
    assert!(pad.release().is_empty());
}

#[test]
fn gestures_follow_the_map() {
    let mut map = GestureMap::empty();
    map.set(
        Gesture::TwoFingerTap,
        Some(TouchCommand::Click(lumen_input::MouseButton::Right)),
    );
    map.set(
        Gesture::ThreeFingerTap,
        Some(TouchCommand::Action(Action::ToggleStats)),
    );
    let mut pad = trackpad(map);
    let two = feed(
        &mut pad,
        &[
            (0, touch(1, TouchPhase::Started, 100.0, 100.0)),
            (10, touch(2, TouchPhase::Started, 200.0, 100.0)),
            (80, touch(1, TouchPhase::Ended, 100.0, 100.0)),
            (90, touch(2, TouchPhase::Ended, 200.0, 100.0)),
        ],
    );
    assert_eq!(
        two.packets,
        vec![
            proto_input::mouse_button_packet(MouseButton::Right, true),
            proto_input::mouse_button_packet(MouseButton::Right, false),
        ]
    );
    let three = feed(
        &mut pad,
        &[
            (1000, touch(1, TouchPhase::Started, 100.0, 100.0)),
            (1005, touch(2, TouchPhase::Started, 200.0, 100.0)),
            (1010, touch(3, TouchPhase::Started, 300.0, 100.0)),
            (1080, touch(1, TouchPhase::Ended, 100.0, 100.0)),
            (1085, touch(2, TouchPhase::Ended, 200.0, 100.0)),
            (1090, touch(3, TouchPhase::Ended, 300.0, 100.0)),
        ],
    );
    assert!(three.packets.is_empty());
    assert_eq!(three.actions, vec![Action::ToggleStats]);
}
