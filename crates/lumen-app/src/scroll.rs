//! What the mouse wheel or a touchpad scrolls, as scroll packets for the Host.

use lumen_proto::input::{self as proto_input, InputPacket};
use winit::event::MouseScrollDelta;

/// Wheel units per point a touchpad scrolls: about 40 points per notch, as browsers scroll.
const WHEEL_PER_POINT: f32 = 3.0;

/// One Stream's wheel and touchpad scrolling. It carries what is less than a whole wheel unit to the next event, so a
/// very slow touchpad scroll adds up; each Stream starts with a new one.
#[derive(Debug, Default)]
pub struct Scroll {
    /// Scroll not yet sent, in wheel units: at most half a unit either way.
    vertical_rest: f32,
    horizontal_rest: f32,
}

impl Scroll {
    /// The scroll packets for one wheel event of the window: vertical, horizontal, both or none. `scale` is the
    /// window's scale factor: winit gives a touchpad's movement in physical pixels, and it must scroll as far on every
    /// screen.
    pub fn packets(&mut self, delta: &MouseScrollDelta, scale: f64) -> Vec<InputPacket> {
        let notch = f32::from(proto_input::WHEEL_DELTA);
        let (x, y) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (x * notch, y * notch),
            MouseScrollDelta::PixelDelta(p) => {
                let p = p.to_logical::<f32>(scale);
                (p.x * WHEEL_PER_POINT, p.y * WHEEL_PER_POINT)
            }
        };
        // winit's positive x moves the content right, which is a scroll to the left; the Host's positive scrolls right.
        let vertical = whole_units(&mut self.vertical_rest, y);
        let horizontal = whole_units(&mut self.horizontal_rest, -x);
        let mut packets = Vec::new();
        if vertical != 0 {
            packets.push(proto_input::scroll_packet(vertical));
        }
        if horizontal != 0 {
            packets.push(proto_input::horizontal_scroll_packet(horizontal));
        }
        packets
    }
}

/// The whole wheel units of `rest` and `moved` together; `rest` keeps what is left. Halves round to even, so a wheel
/// notch (an even number of units) is sent as it is whatever the rest.
fn whole_units(rest: &mut f32, moved: f32) -> i16 {
    let sum = *rest + moved;
    let whole = sum.round_ties_even();
    *rest = sum - whole;
    whole.clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16
}
