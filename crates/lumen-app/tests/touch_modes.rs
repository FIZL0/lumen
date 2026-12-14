//! Direct touch and Touch passthrough on the phone Stream screen: synthetic winit touches give the Host the
//! absolute mouse and touch packets, on the picture's own coordinates.

use lumen_app::more_settings::TouchChoice;
use lumen_app::shell::touch::{StreamView, TouchResult, TouchTrackpad};
use lumen_input::GestureMap;
use lumen_proto::input::{self as proto_input, MouseButton, ROTATION_UNKNOWN};
use lumen_render::Rotation;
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

/// The picture is 1000 x 500 pixels, 100 pixels from the window's left (bars on both sides).
fn view() -> StreamView {
    StreamView::new(100.0, 0.0, 1000.0, 500.0)
}

fn handler(choice: TouchChoice) -> TouchTrackpad {
    let mut h = TouchTrackpad::for_choice(choice, GestureMap::default(), 1.0);
    h.set_view(Some(view()));
    h
}

fn feed(h: &mut TouchTrackpad, events: &[(u64, Touch)]) -> TouchResult {
    let mut all = TouchResult::default();
    for (t, ev) in events {
        all.packets.extend(h.touch_at(ev, *t).packets);
    }
    all
}

fn at(x: i16, y: i16) -> proto_input::InputPacket {
    proto_input::mouse_position_packet(x, y, 1000, 500)
}

#[test]
fn settings_pick_the_mode() {
    for choice in TouchChoice::ALL {
        assert_eq!(handler(choice).choice(), choice);
        assert!(choice.built());
    }
}

#[test]
fn direct_tap_clicks_on_the_picture_where_the_finger_is() {
    let mut h = handler(TouchChoice::Direct);
    let out = feed(
        &mut h,
        &[
            (0, touch(1, TouchPhase::Started, 600.0, 250.0)),
            (80, touch(1, TouchPhase::Ended, 600.0, 250.0)),
        ],
    );
    assert_eq!(
        out.packets,
        [
            at(500, 250),
            proto_input::mouse_button_packet(MouseButton::Left, true),
            proto_input::mouse_button_packet(MouseButton::Left, false),
        ]
    );
}

#[test]
fn direct_long_press_right_clicks() {
    let mut h = handler(TouchChoice::Direct);
    let mut out = feed(&mut h, &[(0, touch(1, TouchPhase::Started, 300.0, 100.0))]);
    out.packets.extend(h.tick_at(700).packets);
    out.packets
        .extend(feed(&mut h, &[(800, touch(1, TouchPhase::Ended, 300.0, 100.0))]).packets);
    assert_eq!(
        out.packets,
        [
            at(200, 100),
            proto_input::mouse_button_packet(MouseButton::Right, true),
            proto_input::mouse_button_packet(MouseButton::Right, false),
        ]
    );
}

#[test]
fn direct_drag_holds_the_left_button_and_release_lets_go() {
    let mut h = handler(TouchChoice::Direct);
    let out = feed(
        &mut h,
        &[
            (0, touch(1, TouchPhase::Started, 300.0, 100.0)),
            (30, touch(1, TouchPhase::Moved, 400.0, 100.0)),
        ],
    );
    assert_eq!(
        out.packets,
        [
            at(200, 100),
            proto_input::mouse_button_packet(MouseButton::Left, true),
            at(300, 100),
        ]
    );
    assert_eq!(
        h.release(),
        [proto_input::mouse_button_packet(MouseButton::Left, false)]
    );
    assert!(h.release().is_empty());
}

#[test]
fn direct_finger_on_the_bars_goes_to_the_picture_edge_and_turned_pictures_are_unturned() {
    let mut h = handler(TouchChoice::Direct);
    let out = feed(
        &mut h,
        &[(0, touch(1, TouchPhase::Started, 20.0 + 100.0, 900.0))],
    );
    assert_eq!(out.packets, [at(20, 499)]);

    // A picture turned a quarter clockwise (500 wide, 1000 tall on screen): its left edge is at the top.
    let mut h = TouchTrackpad::for_choice(TouchChoice::Direct, GestureMap::default(), 1.0);
    h.set_view(Some(StreamView {
        rotation: Rotation::Cw90,
        ..StreamView::new(0.0, 0.0, 500.0, 1000.0)
    }));
    let out = feed(&mut h, &[(0, touch(1, TouchPhase::Started, 100.0, 0.0))]);
    assert_eq!(out.packets, [at(0, 400)]);
}

#[test]
fn a_finger_down_before_the_picture_is_known_sends_nothing() {
    for choice in [TouchChoice::Direct, TouchChoice::Passthrough] {
        let mut h = TouchTrackpad::for_choice(choice, GestureMap::default(), 1.0);
        let mut out = feed(&mut h, &[(0, touch(1, TouchPhase::Started, 600.0, 250.0))]);
        // The picture shows up while the finger is still down: that finger stays out.
        h.set_view(Some(view()));
        out.packets.extend(
            feed(
                &mut h,
                &[
                    (40, touch(1, TouchPhase::Moved, 700.0, 250.0)),
                    (80, touch(1, TouchPhase::Ended, 700.0, 250.0)),
                ],
            )
            .packets,
        );
        assert!(out.packets.is_empty(), "{choice:?}: {:?}", out.packets);
        assert!(h.release().is_empty(), "{choice:?}: nothing to let go of");
        // The next finger goes through.
        let next = feed(
            &mut h,
            &[(500, touch(2, TouchPhase::Started, 600.0, 250.0))],
        );
        assert_eq!(next.packets.len(), 1, "{choice:?}");
    }
}

fn host_touch(phase: proto_input::TouchPhase, id: u32, x: f32, y: f32) -> proto_input::InputPacket {
    proto_input::touch_packet(&proto_input::TouchEvent {
        phase,
        pointer_id: id,
        x,
        y,
        pressure_or_distance: 0.0,
        contact_area_major: 0.0,
        contact_area_minor: 0.0,
        rotation: ROTATION_UNKNOWN,
    })
}

#[test]
fn passthrough_sends_touches_normalised_over_the_picture() {
    use proto_input::TouchPhase::*;
    let mut h = handler(TouchChoice::Passthrough);
    let out = feed(
        &mut h,
        &[
            (0, touch(77, TouchPhase::Started, 600.0, 250.0)),
            (5, touch(78, TouchPhase::Started, 350.0, 125.0)),
            (10, touch(77, TouchPhase::Moved, 850.0, 250.0)),
            (20, touch(77, TouchPhase::Ended, 850.0, 250.0)),
            (30, touch(78, TouchPhase::Cancelled, 350.0, 125.0)),
        ],
    );
    assert_eq!(
        out.packets,
        [
            host_touch(Down, 0, 0.5, 0.5),
            host_touch(Down, 1, 0.25, 0.25),
            host_touch(Move, 0, 0.75, 0.5),
            host_touch(Up, 0, 0.75, 0.5),
            host_touch(Cancel, 1, 0.25, 0.25),
        ]
    );
}

#[test]
fn passthrough_long_press_and_two_fingers_are_just_touches() {
    let mut h = handler(TouchChoice::Passthrough);
    feed(&mut h, &[(0, touch(1, TouchPhase::Started, 600.0, 250.0))]);
    assert!(h.deadline().is_none(), "no long press timer");
    assert!(h.tick_at(5000).packets.is_empty());
    let out = h.touch_at(&touch(1, TouchPhase::Ended, 600.0, 250.0), 5000);
    assert_eq!(
        out.packets,
        [host_touch(proto_input::TouchPhase::Up, 0, 0.5, 0.5)]
    );
}

#[test]
fn passthrough_release_cancels_the_hosts_touches() {
    let mut h = handler(TouchChoice::Passthrough);
    assert!(h.release().is_empty());
    feed(&mut h, &[(0, touch(1, TouchPhase::Started, 600.0, 250.0))]);
    assert_eq!(
        h.release(),
        [host_touch(proto_input::TouchPhase::CancelAll, 0, 0.0, 0.0)]
    );
    assert!(h.release().is_empty());
}
