//! What the background work and the platform's hooks tell the app (`UserEvent`), and raw device motion.

use lumen_proto::input as proto_input;
use winit::event::DeviceEvent;

use super::pacing::Pacer;
use super::stream_input::modifier_state;
use super::{LumenApp, UserEvent};

impl LumenApp {
    pub(super) fn on_device_event(&mut self, event: DeviceEvent) {
        // On X11 the moves come from `raw_motion` instead: winit gets each one twice while it grabs the pointer.
        if let DeviceEvent::MouseMotion { delta } = event
            && self.grabbed
            && self.raw_motion.is_none()
        {
            self.send(proto_input::mouse_motion_packets(
                delta.0.round() as i32,
                delta.1.round() as i32,
            ));
        }
    }

    pub(super) fn on_user_event(&mut self, event: UserEvent) {
        match event {
            UserEvent::Frame => self.draw_now(Pacer::frame),
            UserEvent::Redraw => self.redraw(),
            UserEvent::Lab => {
                #[cfg(not(any(target_os = "ios", target_os = "android")))]
                self.lab_wake();
            }
            // In the back iOS changes it to and fro for its app switcher pictures; the way back redraws.
            UserEvent::SystemTheme => {
                if !self.background.is_away() {
                    self.redraw();
                }
            }
            UserEvent::Held => {}
            UserEvent::SoftKeys => {}
            UserEvent::RawMotion(dx, dy) => {
                if self.grabbed {
                    self.send(proto_input::mouse_motion_packets(dx, dy));
                }
            }
            UserEvent::GrabKeys => {
                let keys = self
                    .system_grab
                    .as_mut()
                    .map(|g| g.take_captured())
                    .unwrap_or_default();
                for k in keys {
                    // The hook or tap swallowed the key, so winit sends no ModifiersChanged for it: keep
                    // the modifier state (the Key combo cheat sheet's prefix hold) here instead.
                    if let Some(m) = modifier_state(k.code) {
                        self.modifiers.set(m, k.pressed);
                        self.update_prefix();
                        self.redraw();
                    }
                    self.stream_key(k.code, k.pressed);
                }
            }
            UserEvent::Clipboard(reply) => self.on_clipboard_reply(reply),
            UserEvent::Session(generation, e) => self.on_session_event(generation, *e),
            UserEvent::DecodedBy(generation, decoder) => self.on_decoded_by(generation, decoder),
            UserEvent::Displays(generation, result) => self.switch_display(generation, result),
            UserEvent::Discovered(found) => self.on_discovered(found),
            UserEvent::LookAgain => self.on_look_wait_ended(),
            UserEvent::PinReady(pin, address) => self.on_pin_ready(&pin, address),
            UserEvent::Paired(result) => self.on_paired(result),
            UserEvent::Woke(unique_id, name, result) => self.on_woke(&unique_id, name, result),
            UserEvent::Apps(unique_id, result) => self.on_apps(unique_id, result),
            UserEvent::Connected(generation, result) => self.on_connected(generation, result),
        }
    }
}
