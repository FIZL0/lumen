//! Which way a wheel or touchpad scroll of the window goes on the Host.
//!
//! winit's positive x moves the content right, which is a scroll to the left; the Host's positive horizontal
//! amount scrolls right. Vertical has the same sign on both sides.

use lumen_app::scroll::packets;
use lumen_proto::input::{WHEEL_DELTA, horizontal_scroll_packet, scroll_packet};
use winit::dpi::PhysicalPosition;
use winit::event::MouseScrollDelta::{LineDelta, PixelDelta};

#[test]
fn a_wheel_notch_left_scrolls_the_host_left() {
    assert_eq!(packets(&LineDelta(1.0, 0.0)), [horizontal_scroll_packet(-WHEEL_DELTA)]);
    assert_eq!(packets(&LineDelta(-1.0, 0.0)), [horizontal_scroll_packet(WHEEL_DELTA)]);
}

#[test]
fn a_touchpad_scroll_left_scrolls_the_host_left() {
    let pixels = |x, y| PixelDelta(PhysicalPosition::new(x, y));
    assert_eq!(packets(&pixels(10.0, 0.0)), [horizontal_scroll_packet(-30)]);
    assert_eq!(packets(&pixels(-10.0, 0.0)), [horizontal_scroll_packet(30)]);
}

#[test]
fn vertical_keeps_its_sign() {
    assert_eq!(packets(&LineDelta(0.0, 1.0)), [scroll_packet(WHEEL_DELTA)]);
    assert_eq!(packets(&LineDelta(0.0, -1.0)), [scroll_packet(-WHEEL_DELTA)]);
    assert_eq!(packets(&PixelDelta(PhysicalPosition::new(0.0, 10.0))), [scroll_packet(30)]);
}

#[test]
fn no_movement_sends_nothing() {
    assert_eq!(packets(&LineDelta(0.0, 0.0)), []);
}
