//! What the mouse wheel or a touchpad scrolls, as scroll packets for the Host.

use lumen_proto::input::{self as proto_input, InputPacket};
use winit::event::MouseScrollDelta;

/// Wheel units per point a touchpad scrolls: about 40 points per notch, as browsers scroll.
const WHEEL_PER_POINT: f32 = 3.0;

/// The scroll packets for one wheel event of the window: vertical, horizontal, both or none. `scale` is the window's
/// scale factor: winit gives a touchpad's movement in physical pixels, and it must scroll as far on every screen.
pub fn packets(delta: &MouseScrollDelta, scale: f64) -> Vec<InputPacket> {
    let notch = f32::from(proto_input::WHEEL_DELTA);
    let (x, y) = match delta {
        MouseScrollDelta::LineDelta(x, y) => (x * notch, y * notch),
        MouseScrollDelta::PixelDelta(p) => {
            let p = p.to_logical::<f32>(scale);
            (p.x * WHEEL_PER_POINT, p.y * WHEEL_PER_POINT)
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
