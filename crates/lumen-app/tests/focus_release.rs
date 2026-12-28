//! A mouse button held when the lumen window loses focus is let go on the Host (B109).

use lumen_app::keymap::HostKeyboard;
use lumen_app::shell::stream_focus::{self, HostMouse};
use lumen_input::{Bindings, ComboEngine};
use lumen_proto::input::{InputPacket, MouseButton as HostButton, mouse_button_packet};
use winit::event::{DeviceId, ElementState, MouseButton, WindowEvent};

fn lose_focus(mouse: &mut HostMouse) -> Vec<InputPacket> {
    let mut engine = ComboEngine::new(Bindings::default());
    stream_focus::lost(&mut engine, &mut HostKeyboard::default(), mouse)
}

fn mouse_input(button: MouseButton, state: ElementState) -> WindowEvent {
    WindowEvent::MouseInput {
        device_id: DeviceId::dummy(),
        state,
        button,
    }
}

#[test]
fn losing_focus_releases_a_held_button() {
    for (button, host) in [
        (MouseButton::Left, HostButton::Left),
        (MouseButton::Middle, HostButton::Middle),
        (MouseButton::Right, HostButton::Right),
        (MouseButton::Back, HostButton::X1),
        (MouseButton::Forward, HostButton::X2),
    ] {
        let mut mouse = HostMouse::default();
        let sent = mouse.button(button, ElementState::Pressed);
        assert_eq!(sent, Some(mouse_button_packet(host, true)));
        assert_eq!(lose_focus(&mut mouse), [mouse_button_packet(host, false)], "{button:?}");
        assert!(lose_focus(&mut mouse).is_empty(), "{button:?} is let go once");
    }
}

#[test]
fn losing_focus_releases_every_held_button_and_no_other() {
    let mut mouse = HostMouse::default();
    mouse.button(MouseButton::Right, ElementState::Pressed);
    mouse.button(MouseButton::Middle, ElementState::Pressed);
    mouse.button(MouseButton::Left, ElementState::Pressed);
    let up = mouse.button(MouseButton::Middle, ElementState::Released);
    assert_eq!(up, Some(mouse_button_packet(HostButton::Middle, false)));
    assert_eq!(
        lose_focus(&mut mouse),
        [
            mouse_button_packet(HostButton::Right, false),
            mouse_button_packet(HostButton::Left, false),
        ]
    );
}

/// The person lets go after the focus went: the Host has had that release already.
#[test]
fn a_release_after_focus_loss_is_not_sent_again() {
    let mut mouse = HostMouse::default();
    mouse.button(MouseButton::Left, ElementState::Pressed);
    lose_focus(&mut mouse);
    assert_eq!(mouse.button(MouseButton::Left, ElementState::Released), None);
    // The next click is a whole one.
    assert!(mouse.button(MouseButton::Left, ElementState::Pressed).is_some());
    assert!(mouse.button(MouseButton::Left, ElementState::Released).is_some());
}

/// A drag from the picture that ends over the Keyboard toolbar or Edge menu: its release is still the Host's, and
/// a click on lumen's own buttons is not.
#[test]
fn only_a_held_buttons_release_is_the_hosts_over_lumens_own_buttons() {
    let mut mouse = HostMouse::default();
    let release = mouse_input(MouseButton::Left, ElementState::Released);
    assert!(!mouse.is_release(&release), "a click on the toolbar");
    mouse.button(MouseButton::Left, ElementState::Pressed);
    assert!(mouse.is_release(&release));
    assert!(!mouse.is_release(&mouse_input(MouseButton::Left, ElementState::Pressed)));
    assert!(!mouse.is_release(&mouse_input(MouseButton::Right, ElementState::Released)));
}
