//! Which way a wheel or touchpad scroll of the window goes on the Host.
//!
//! winit's positive x moves the content right, which is a scroll to the left; the Host's positive horizontal
//! amount scrolls right. Vertical has the same sign on both sides.

use lumen_app::scroll::Scroll;
use lumen_proto::input::{InputPacket, WHEEL_DELTA, horizontal_scroll_packet, scroll_packet};
use winit::dpi::{LogicalPosition, PhysicalPosition};
use winit::event::MouseScrollDelta::{self, LineDelta, PixelDelta};

/// The packets for the first wheel event of a Stream.
fn packets(delta: &MouseScrollDelta, scale: f64) -> Vec<InputPacket> {
    Scroll::default().packets(delta, scale)
}

#[test]
fn a_wheel_notch_left_scrolls_the_host_left() {
    assert_eq!(packets(&LineDelta(1.0, 0.0), 1.0), [horizontal_scroll_packet(-WHEEL_DELTA)]);
    assert_eq!(packets(&LineDelta(-1.0, 0.0), 1.0), [horizontal_scroll_packet(WHEEL_DELTA)]);
}

#[test]
fn a_touchpad_scroll_left_scrolls_the_host_left() {
    let pixels = |x, y| PixelDelta(PhysicalPosition::new(x, y));
    assert_eq!(packets(&pixels(10.0, 0.0), 1.0), [horizontal_scroll_packet(-30)]);
    assert_eq!(packets(&pixels(-10.0, 0.0), 1.0), [horizontal_scroll_packet(30)]);
}

#[test]
fn vertical_keeps_its_sign() {
    assert_eq!(packets(&LineDelta(0.0, 1.0), 1.0), [scroll_packet(WHEEL_DELTA)]);
    assert_eq!(packets(&LineDelta(0.0, -1.0), 1.0), [scroll_packet(-WHEEL_DELTA)]);
    assert_eq!(packets(&PixelDelta(PhysicalPosition::new(0.0, 10.0)), 1.0), [scroll_packet(30)]);
}

/// winit reports a touchpad's movement in physical pixels: the logical movement times the window's scale.
#[test]
fn a_touchpad_scrolls_as_far_at_every_scale() {
    for scale in [1.0, 1.5, 2.0] {
        let moved = |x, y| PixelDelta(LogicalPosition::new(x, y).to_physical(scale));
        assert_eq!(packets(&moved(0.0, 10.0), scale), [scroll_packet(30)], "vertical at scale {scale}");
        assert_eq!(packets(&moved(10.0, 0.0), scale), [horizontal_scroll_packet(-30)], "horizontal at scale {scale}");
    }
}

#[test]
fn a_wheel_notch_is_the_same_at_every_scale() {
    for scale in [1.0, 1.5, 2.0] {
        assert_eq!(packets(&LineDelta(0.0, 1.0), scale), [scroll_packet(WHEEL_DELTA)], "vertical at scale {scale}");
        assert_eq!(packets(&LineDelta(1.0, 0.0), scale), [horizontal_scroll_packet(-WHEEL_DELTA)], "horizontal at scale {scale}");
    }
}

/// Ten movements of 0.1 points are one point: 3 wheel units, though each alone is less than half a unit.
#[test]
fn slow_touchpad_movements_add_up() {
    for (dx, dy, unit) in [
        (0.0, 0.1, scroll_packet(1)),
        (0.0, -0.1, scroll_packet(-1)),
        (0.1, 0.0, horizontal_scroll_packet(-1)),
        (-0.1, 0.0, horizontal_scroll_packet(1)),
    ] {
        let mut scroll = Scroll::default();
        let sent: Vec<_> = (0..10).flat_map(|_| scroll.packets(&PixelDelta(PhysicalPosition::new(dx, dy)), 1.0)).collect();
        assert_eq!(sent, vec![unit; 3], "ten movements of {dx}, {dy}");
    }
}

/// What a touchpad left over (up to half a wheel unit) never makes a notch longer or shorter.
#[test]
fn a_wheel_notch_after_a_slow_touchpad_movement_is_unchanged() {
    for left_over in [0.1, -0.1, 0.5 / 3.0, -0.5 / 3.0] {
        for (lines, units) in [(1.0, WHEEL_DELTA), (-1.0, -WHEEL_DELTA)] {
            let mut scroll = Scroll::default();
            assert_eq!(scroll.packets(&PixelDelta(PhysicalPosition::new(left_over, left_over)), 1.0), []);
            let sent = scroll.packets(&LineDelta(lines, lines), 1.0);
            assert_eq!(sent, [scroll_packet(units), horizontal_scroll_packet(-units)], "{lines} after {left_over}");
        }
    }
}

#[test]
fn no_movement_sends_nothing() {
    assert_eq!(packets(&LineDelta(0.0, 0.0), 1.0), []);
}
