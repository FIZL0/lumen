//! Touch passthrough on a Host without pen and touch support (its RTSP caps lack them, as older Sunshine):
//! the Stream falls back to Direct touch, so a phone's taps still reach the Host as absolute mouse packets.

use lumen_app::more_settings::TouchChoice;
use lumen_app::shell::touch::{StreamView, TouchTrackpad, touch_choice_for_host};
use lumen_input::GestureMap;
use lumen_proto::input::{self as proto_input, InputPacket, MouseButton};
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

/// A Stream in Touch mode `choice` whose Host said `pen_touch`, picture 1000 x 500 at the window's left top.
fn stream(choice: TouchChoice, pen_touch: bool) -> TouchTrackpad {
    let mut h = TouchTrackpad::for_choice(choice, GestureMap::default(), 1.0);
    h.host_takes_touch(pen_touch);
    h.set_view(Some(StreamView::new(0.0, 0.0, 1000.0, 500.0)));
    h
}

fn tap(h: &mut TouchTrackpad, x: f64, y: f64) -> Vec<InputPacket> {
    let mut packets = h.touch_at(&touch(1, TouchPhase::Started, x, y), 0).packets;
    packets.extend(h.touch_at(&touch(1, TouchPhase::Ended, x, y), 80).packets);
    packets.extend(h.tick_at(1000).packets);
    packets
}

#[test]
fn passthrough_without_pen_touch_sends_absolute_mouse_packets() {
    let mut h = stream(TouchChoice::Passthrough, false);
    assert_eq!(h.choice(), TouchChoice::Direct);
    let packets = tap(&mut h, 500.0, 250.0);
    assert!(
        packets.contains(&proto_input::mouse_position_packet(500, 250, 1000, 500)),
        "{packets:?}"
    );
    assert!(packets.contains(&proto_input::mouse_button_packet(MouseButton::Left, true)));
    assert!(packets.contains(&proto_input::mouse_button_packet(MouseButton::Left, false)));
}

#[test]
fn passthrough_with_pen_touch_stays_passthrough() {
    let mut h = stream(TouchChoice::Passthrough, true);
    assert_eq!(h.choice(), TouchChoice::Passthrough);
    let packets = tap(&mut h, 500.0, 250.0);
    assert!(!packets.is_empty());
    assert!(!packets.contains(&proto_input::mouse_position_packet(500, 250, 1000, 500)));
}

#[test]
fn other_modes_ignore_pen_touch() {
    for choice in TouchChoice::ALL {
        for pen_touch in [false, true] {
            let want = if choice == TouchChoice::Passthrough && !pen_touch {
                TouchChoice::Direct
            } else {
                choice
            };
            assert_eq!(touch_choice_for_host(choice, pen_touch), want);
            assert_eq!(stream(choice, pen_touch).choice(), want);
        }
    }
}
