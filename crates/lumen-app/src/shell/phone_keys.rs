//! Phones: the soft keyboard, the keyboard toolbar and the Edge menu.

use winit::event_loop::ActiveEventLoop;

use super::{LumenApp, Screen, overlay, soft_keys};
use crate::server_commands;

impl LumenApp {
    /// What the phone's soft keyboard typed, to the Host through the extra-keys row's latches.
    pub(super) fn soft_key_typed(&mut self, typed: Vec<crate::soft_keyboard::SoftKey>) {
        if typed.is_empty() {
            return;
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let mut packets = Vec::new();
        for t in typed {
            packets.extend(s.soft_keys.typed(t, &mut s.keyboard));
        }
        self.send(packets);
        // A latch the text used up: draw the row without it.
        self.redraw();
    }

    /// A tap on the phone's keyboard toolbar.
    pub(super) fn extra_keys_tap(&mut self, tap: overlay::extra_keys::Tap) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let mut action = None;
        let packets = match tap {
            overlay::extra_keys::Tap::Toggle => {
                self.toggle_soft_keyboard();
                Vec::new()
            }
            overlay::extra_keys::Tap::Key(key) => s.soft_keys.keys.press(key, &mut s.keyboard),
            overlay::extra_keys::Tap::More => {
                s.soft_keys.keys.toggle_more();
                Vec::new()
            }
            overlay::extra_keys::Tap::MoreKey(key) => {
                let press = s.soft_keys.keys.press_more(key, &mut s.keyboard);
                action = press.action;
                press.packets
            }
            overlay::extra_keys::Tap::HostCombo(index) => {
                self.run_host_combo(index);
                Vec::new()
            }
        };
        self.send(packets);
        if let Some(action) = action {
            self.run_action(action);
        }
        self.redraw();
    }

    /// A tap in the open edge menu: close it, and run the action picked, if any.
    pub(super) fn edge_menu_tap(&mut self, tap: overlay::edge_menu::EdgeMenuTap) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        // End Stream asks first: the menu stays open under its popup until the answer.
        if let overlay::edge_menu::EdgeMenuTap::Run(action) = tap
            && s.end_confirm.edge_menu_action(action).is_none()
        {
            self.redraw();
            return;
        }
        // A Host command's row and the question's Cancel keep the menu open; Run closes it.
        let host_tap = match tap {
            overlay::edge_menu::EdgeMenuTap::HostCommand(t) => Some(t),
            _ => None,
        };
        match host_tap {
            Some(server_commands::Tap::Ask(index)) => {
                s.host_commands.asking = Some(index);
                self.redraw();
                return;
            }
            Some(server_commands::Tap::Back) => {
                s.host_commands.asking = None;
                self.redraw();
                return;
            }
            Some(server_commands::Tap::Run(_)) | None => {}
        }
        s.host_commands.asking = None;
        s.edge_menu = false;
        // Forget the finger that swiped the menu open; its updates never reached the trackpad after.
        let packets = s.trackpad.release();
        self.send(packets);
        match tap {
            overlay::edge_menu::EdgeMenuTap::Run(action) => self.run_action(action),
            overlay::edge_menu::EdgeMenuTap::HostCombo(index) => self.run_host_combo(index),
            overlay::edge_menu::EdgeMenuTap::HostCommand(server_commands::Tap::Run(index)) => {
                self.run_host_command(index)
            }
            _ => {}
        }
        self.redraw();
    }

    /// Shows the phone's soft keyboard, or hides it when it is up (the toolbar's keyboard button, the
    /// keyboard handle, or a Touch gesture).
    pub(super) fn toggle_soft_keyboard(&mut self) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let shown = s.soft_keys.toggle();
        if let Some(w) = &self.win {
            soft_keys::show(&w.window, shown);
        }
    }

    /// Takes what the soft keyboard did since the last turn of the event loop.
    pub(super) fn take_soft_keyboard(&mut self, event_loop: &ActiveEventLoop) {
        // The system hid the soft keyboard by itself (Android's back key, iOS's swipe down): the toolbar follows.
        // Reports from outside a Stream (lumen's own text fields) are drained and dropped.
        if soft_keys::PHONE {
            crate::soft_keyboard::want_hardware_keys(matches!(self.screen, Screen::Stream(_)));
            if let Some(w) = &self.win {
                soft_keys::follow_height(&w.window);
            }
            // The Keyboard toolbar sits on the soft keyboard: move it along.
            if crate::soft_keyboard::take_height_changed()
                && matches!(self.screen, Screen::Stream(_))
            {
                self.redraw();
            }
            let seen = soft_keys::take_platform_visibility(event_loop);
            if let Screen::Stream(s) = &mut self.screen {
                let mut changed = false;
                for shown in seen {
                    changed |= s.soft_keys.platform_visibility(shown);
                }
                if changed {
                    self.redraw();
                }
            }
        }
        if let Screen::Stream(s) = &self.screen
            && s.soft_keys.takes_text()
        {
            let typed = soft_keys::take_typed(event_loop);
            self.soft_key_typed(typed);
        } else if self.field_keys.shown() {
            // Typed into one of lumen's own text fields: egui takes it in the next frame.
            let typed = soft_keys::take_typed(event_loop);
            if !typed.is_empty() {
                self.field_keys.typed(typed);
                self.redraw();
            }
        } else {
            // Typed while no Stream was up (or after the keyboard was hidden): not for any Host, nor for the
            // next field that takes focus (on Android it waits in the activity's text state).
            soft_keys::take_typed(event_loop);
        }
        if self.field_keys.take_frame_wanted() {
            self.redraw();
        }
    }
}
