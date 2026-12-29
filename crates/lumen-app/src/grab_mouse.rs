//! The mouse in a Stream, with Input grab off and on: whether the pointer is locked to the window, and which of its
//! moves go to the Host. Unlocked, the Host's pointer goes where the local one is over the picture (absolute);
//! locked, it goes as far as the mouse moved (relative).

use lumen_proto::input::{InputPacket, mouse_motion_packets, mouse_position_packet};
use lumen_render::Placement;

use crate::more_settings::MouseChoice;
use crate::portrait;

/// Input grab, as the mouse sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GrabMouse {
    grabbed: bool,
    locked: bool,
}

impl GrabMouse {
    /// Input grab goes on or off, with the mouse the setting chose for it.
    pub fn set_grab(&mut self, on: bool, choice: MouseChoice) {
        self.grabbed = on;
        self.locked = on && choice == MouseChoice::Relative;
    }

    /// Input grab is on.
    pub fn grabbed(self) -> bool {
        self.grabbed
    }

    /// The pointer is locked to the window, and hidden: only its relative moves count.
    pub fn locked(self) -> bool {
        self.locked
    }

    /// The pointer is at `position` in the window, whose picture is at `picture`: the packet for the Host, `None`
    /// while the pointer is locked.
    pub fn moved_to(self, position: (f64, f64), picture: &Placement) -> Option<InputPacket> {
        if self.locked {
            return None;
        }
        let size = (f64::from(picture.width), f64::from(picture.height));
        let x = (position.0 - f64::from(picture.x)).clamp(0.0, f64::from(picture.width.max(1) - 1));
        let y = (position.1 - f64::from(picture.y)).clamp(0.0, f64::from(picture.height.max(1) - 1));
        // A turned picture (Portrait mode on a Host that cannot turn its display): the point in the Stream's own
        // axes.
        let ((x, y), (w, h)) = portrait::unrotate((x, y), size, picture.rotation);
        let clamp16 = |v: f64| v.clamp(0.0, f64::from(i16::MAX)) as i16;
        Some(mouse_position_packet(clamp16(x), clamp16(y), clamp16(w), clamp16(h)))
    }

    /// The mouse moved by this much: the packets for the Host, none unless the pointer is locked.
    pub fn moved_by(self, dx: i32, dy: i32) -> Vec<InputPacket> {
        if self.locked { mouse_motion_packets(dx, dy) } else { Vec::new() }
    }
}
