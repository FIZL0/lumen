//! What the mouse wheel or a touchpad scrolls, as scroll packets for the Host.

use lumen_proto::input::{self as proto_input, InputPacket};
use winit::event::MouseScrollDelta;

/// Wheel units per pixel a touchpad scrolls: about 40 pixels per notch, as browsers scroll.
const WHEEL_PER_PIXEL: f32 = 3.0;

/// The scroll packets for one wheel event of the window: vertical, horizontal, both or none.
pub fn packets(delta: &MouseScrollDelta) -> Vec<InputPacket> {
    let notch = f32::from(proto_input::WHEEL_DELTA);
    let (x, y) = match delta {
        MouseScrollDelta::LineDelta(x, y) => (x * notch, y * notch),
        MouseScrollDelta::PixelDelta(p) => {
            (p.x as f32 * WHEEL_PER_PIXEL, p.y as f32 * WHEEL_PER_PIXEL)
        }
    };
    let to16 = |v: f32| v.round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
    // winit's positive x moves the content right, which is a scroll to the left; the Host's positive scrolls right.
    let (vertical, horizontal) = (to16(y), to16(-x));
    let mut packets = Vec::new();
    if vertical != 0 {
        packets.push(proto_input::scroll_packet(vertical));
    }
    if horizontal != 0 {
        packets.push(proto_input::horizontal_scroll_packet(horizontal));
    }
    packets
}
