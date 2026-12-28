//! The Stream window losing and gaining keyboard focus, as the combo engine and the Host see it.
//!
//! Losing focus lifts every key and mouse button the Host holds and ends Input grab (the system keys go back to
//! the desktop).
//! Gaining focus puts Input grab back on when the Input grab setting wants it: without that, a window that
//! lost focus once (a click elsewhere, or a compositor that sends leave and enter when a keyboard is added)
//! kept the combo engine ungrabbed for the rest of the Stream, and Super never reached the Host (B32).

use lumen_input::{ComboEngine, Output};
use lumen_proto::input::{InputPacket, MouseButton as HostButton, mouse_button_packet};
use winit::event::{ElementState, MouseButton, WindowEvent};

use crate::keymap::HostKeyboard;
use crate::more_settings::GrabChoice;

/// The Host's button for a mouse button of the window; `None` for one the Host has no name for.
fn host_button(button: MouseButton) -> Option<HostButton> {
    Some(match button {
        MouseButton::Left => HostButton::Left,
        MouseButton::Right => HostButton::Right,
        MouseButton::Middle => HostButton::Middle,
        MouseButton::Back => HostButton::X1,
        MouseButton::Forward => HostButton::X2,
        MouseButton::Other(_) => return None,
    })
}

/// The mouse buttons the Host was told are down, in the order they were pressed. Touch keeps its own.
#[derive(Debug, Default, Clone)]
pub struct HostMouse {
    down: Vec<HostButton>,
}

impl HostMouse {
    /// The packet for a mouse button of the window, updating what the Host holds. A release is only sent for a
    /// button the Host holds (focus loss may have released it already).
    pub fn button(&mut self, button: MouseButton, state: ElementState) -> Option<InputPacket> {
        let button = host_button(button)?;
        let held = self.down.iter().position(|&b| b == button);
        match (state, held) {
            (ElementState::Pressed, None) => self.down.push(button),
            (ElementState::Pressed, Some(_)) => {}
            (ElementState::Released, Some(i)) => {
                self.down.remove(i);
            }
            (ElementState::Released, None) => return None,
        }
        Some(mouse_button_packet(button, state == ElementState::Pressed))
    }

    /// Button-ups for every button the Host still holds.
    pub fn release_all(&mut self) -> Vec<InputPacket> {
        self.down.drain(..).map(|b| mouse_button_packet(b, false)).collect()
    }

    /// True when `event` lets go of a button the Host holds. It goes to the Host wherever the pointer is by now,
    /// also over lumen's own Keyboard toolbar or Edge menu.
    pub fn is_release(&self, event: &WindowEvent) -> bool {
        matches!(
            event,
            WindowEvent::MouseInput { state: ElementState::Released, button, .. }
                if host_button(*button).is_some_and(|b| self.down.contains(&b))
        )
    }
}

/// The packets for the combo engine's Host events among `outputs` (actions are left out).
fn host_packets(outputs: Vec<Output>, keyboard: &mut HostKeyboard) -> Vec<InputPacket> {
    outputs
        .into_iter()
        .filter_map(|o| match o {
            Output::Host(e) => keyboard.engine_event(e),
            Output::Action(_) => None,
        })
        .collect()
}

/// Input grab on or off in the combo engine; the key-ups the Host must get.
pub fn set_engine_grab(
    engine: &mut ComboEngine,
    keyboard: &mut HostKeyboard,
    on: bool,
) -> Vec<InputPacket> {
    let outputs = engine.set_grabbed(on);
    host_packets(outputs, keyboard)
}

/// The window lost focus: a key-up for every key and a button-up for every mouse button the Host holds, and the
/// engine's Input grab ends with it.
pub fn lost(
    engine: &mut ComboEngine,
    keyboard: &mut HostKeyboard,
    mouse: &mut HostMouse,
) -> Vec<InputPacket> {
    let outputs = engine.focus_lost();
    let mut packets = host_packets(outputs, keyboard);
    packets.extend(keyboard.release_all());
    packets.extend(mouse.release_all());
    packets.extend(set_engine_grab(engine, keyboard, false));
    packets
}

/// The Input grab the setting wants for a window that is `fullscreen` (`None`: leave it, the setting is Off
/// and only the Key combo turns it on), set in the combo engine; the key-ups the Host must get. Used at the
/// start of a Stream, after the fullscreen Key combo, and when the window gets focus back.
pub fn gained(
    engine: &mut ComboEngine,
    keyboard: &mut HostKeyboard,
    choice: GrabChoice,
    fullscreen: bool,
) -> (Option<bool>, Vec<InputPacket>) {
    let Some(on) = choice.wanted(fullscreen) else {
        return (None, Vec::new());
    };
    (Some(on), set_engine_grab(engine, keyboard, on))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_input::{Bindings, Key, KeyEvent};
    use lumen_proto::input::{Key as HostKey, Modifiers, key_packet};

    fn press(engine: &mut ComboEngine, keyboard: &mut HostKeyboard, key: Key, down: bool) -> Vec<InputPacket> {
        let event = if down { KeyEvent::down(key) } else { KeyEvent::up(key) };
        host_packets(engine.key(event), keyboard)
    }

    /// Input grab Always, the window loses focus and gets it back (sway does this when a keyboard is added):
    /// Super and Super+T still reach the Host.
    #[test]
    fn super_reaches_the_host_after_focus_comes_back() {
        let mut engine = ComboEngine::new(Bindings::default());
        let mut keyboard = HostKeyboard::default();
        let wanted = GrabChoice::Always.wanted(false).expect("Always wants the grab");
        set_engine_grab(&mut engine, &mut keyboard, wanted);
        lost(&mut engine, &mut keyboard, &mut HostMouse::default());
        assert!(!engine.is_grabbed(), "the grab ends with focus");
        // While unfocused-and-ungrabbed, Super stays local: this is what the Host saw for the rest of the Stream.
        assert!(press(&mut engine, &mut keyboard, Key::LeftSuper, true).is_empty());
        press(&mut engine, &mut keyboard, Key::LeftSuper, false);

        gained(&mut engine, &mut keyboard, GrabChoice::Always, false);
        assert!(engine.is_grabbed(), "focus back: Input grab Always is on again");
        let sent = press(&mut engine, &mut keyboard, Key::LeftSuper, true);
        assert_eq!(sent, vec![key_packet(HostKey::LeftSuper, true, Modifiers::NONE)]);
        let sent = press(&mut engine, &mut keyboard, Key::T, true);
        assert_eq!(sent, vec![key_packet(HostKey::T, true, Modifiers::META)]);
    }

    #[test]
    fn focus_back_follows_the_setting() {
        let mut engine = ComboEngine::new(Bindings::default());
        let mut keyboard = HostKeyboard::default();
        assert_eq!(gained(&mut engine, &mut keyboard, GrabChoice::Off, true).0, None);
        assert!(!engine.is_grabbed(), "Off: only the Key combo turns the grab on");
        assert_eq!(gained(&mut engine, &mut keyboard, GrabChoice::Fullscreen, false).0, Some(false));
        assert!(!engine.is_grabbed());
        assert_eq!(gained(&mut engine, &mut keyboard, GrabChoice::Fullscreen, true).0, Some(true));
        assert!(engine.is_grabbed());
    }

    #[test]
    fn focus_lost_lifts_held_keys() {
        let mut engine = ComboEngine::new(Bindings::default());
        let mut keyboard = HostKeyboard::default();
        set_engine_grab(&mut engine, &mut keyboard, true);
        press(&mut engine, &mut keyboard, Key::LeftSuper, true);
        let ups = lost(&mut engine, &mut keyboard, &mut HostMouse::default());
        assert_eq!(ups, vec![key_packet(HostKey::LeftSuper, false, Modifiers::NONE)]);
        assert_eq!(keyboard.modifiers(), Modifiers::NONE);
    }

}
