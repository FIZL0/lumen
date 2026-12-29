//! The local actions of Key combos, Touch gestures and the Edge menu, and Apollo's Host commands.

use std::time::Instant;

use lumen_input::{Action, Bindings, ComboEngine, Modifier, Output};
use lumen_proto::input::InputPacket;
use winit::keyboard::{KeyCode, ModifiersState};
use winit::window::Fullscreen;

use super::keys::{self, MappedKey};
use super::{LumenApp, Screen, UserEvent};
use crate::clipboard;
use crate::host_combos::HostCombo;
use crate::keymap::HostKeyboard;
use crate::leave::Leave;
use crate::session::no_display_list;
use crate::stats::StatusNotice;

/// The packets of Send Ctrl+Alt+Del for a Touch gesture or the Edge menu: the keys the Key combo sends, after a
/// key-up for each key the engine still holds down on the Host.
pub fn ctrl_alt_del(engine: &mut ComboEngine, keyboard: &mut HostKeyboard) -> Vec<InputPacket> {
    host_packets(engine.run_action(Action::SendCtrlAltDel), keyboard)
}

/// The packets of a Host key combo chosen in the More keys panel or the Edge menu: its keys down in order and up in
/// reverse, after a key-up for each key the engine still holds down on the Host.
pub fn host_combo(
    combo: &HostCombo,
    engine: &mut ComboEngine,
    keyboard: &mut HostKeyboard,
) -> Vec<InputPacket> {
    host_packets(engine.send_chord(&combo.keys()), keyboard)
}

fn host_packets(outputs: Vec<Output>, keyboard: &mut HostKeyboard) -> Vec<InputPacket> {
    outputs
        .into_iter()
        .filter_map(|output| match output {
            Output::Host(event) => keyboard.engine_event(event),
            Output::Action(_) => None,
        })
        .collect()
}

/// Whether `code`, with exactly the modifiers `held`, is the fullscreen Key combo of `bindings`. The Host list and
/// lumen's other screens outside a Stream have no [`ComboEngine`], and this is the only Key combo they take.
pub fn is_fullscreen_combo(bindings: &Bindings, held: ModifiersState, code: KeyCode) -> bool {
    let prefix = bindings
        .prefix()
        .iter()
        .map(|modifier| match modifier {
            Modifier::Ctrl => ModifiersState::CONTROL,
            Modifier::Alt => ModifiersState::ALT,
            Modifier::Shift => ModifiersState::SHIFT,
            Modifier::Super => ModifiersState::SUPER,
        })
        .collect::<ModifiersState>();
    held == prefix
        && matches!(
            keys::map(code),
            Some(MappedKey::Engine(key)) if bindings.action_for(key) == Some(Action::ToggleFullscreen)
        )
}

impl LumenApp {
    /// Takes the window into or out of fullscreen: whether it is fullscreen now, `None` with no window. The window
    /// may report the new state only later (Wayland).
    pub(super) fn toggle_fullscreen(&mut self) -> Option<bool> {
        self.fullscreen_chosen();
        let window = &self.win.as_ref()?.window;
        let on = window.fullscreen().is_none();
        tracing::debug!("fullscreen toggled: {on}");
        window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        Some(on)
    }

    /// Runs a local action from a Key combo, a Touch gesture or the Edge menu.
    pub(super) fn run_action(&mut self, action: Action) {
        match action {
            Action::ToggleGrab => {
                let on = matches!(&self.screen, Screen::Stream(s) if s.engine.is_grabbed());
                self.set_grab(on);
            }
            Action::ToggleFullscreen => {
                if let Some(on) = self.toggle_fullscreen() {
                    self.apply_grab_choice(on);
                }
            }
            Action::Quit | Action::Disconnect => {
                // Its session takes the first way out only: a second changes nothing.
                if let Screen::Stream(s) = &mut self.screen
                    && let Some(session) = &s.session
                    && let (None, Some(leave)) = (s.leaving, Leave::by(action))
                {
                    s.restart_at = None;
                    s.leaving = Some(leave);
                    session.stop(leave.quits_app());
                    s.status = leave.status().into();
                }
            }
            Action::ToggleStats => {
                if let Screen::Stream(s) = &mut self.screen {
                    s.stats_level = s.stats_level.next();
                }
            }
            // Its button is grey, but a Touch gesture (and Paste as typing's Key combo) still gets here: say why
            // nothing happens.
            _ if matches!(&self.screen, Screen::Stream(s) if s.refused.refuses(action)) => {
                if let Screen::Stream(s) = &mut self.screen
                    && s.notice.is_none()
                    && let Some(why) = s.refused.why_not(action)
                {
                    let mut notice = StatusNotice::new(why);
                    notice.picture_back(Instant::now());
                    s.notice = Some(notice);
                }
            }
            Action::PasteAsTyping => {
                let typed = match (&mut self.win, &mut self.screen) {
                    (Some(w), Screen::Stream(s)) => Some(clipboard::paste_as_typing(
                        &mut clipboard::system_clipboard(&mut w.egui),
                        &mut s.keyboard,
                    )),
                    _ => None,
                };
                match typed {
                    // Paced, so a Linux Host's uinput keyboard keeps up (B79).
                    Some(Ok(packets)) => {
                        if let Screen::Stream(s) = &self.screen
                            && let Some(session) = &s.session
                        {
                            session.type_packets(packets);
                        }
                    }
                    Some(Err(why)) => tracing::info!("Paste as typing: {why}"),
                    None => {}
                }
            }
            Action::TogglePortrait => self.toggle_portrait(),
            Action::FitPicture => {
                if let Screen::Stream(s) = &mut self.screen {
                    s.trackpad.fit_picture();
                }
                if let Some(w) = &mut self.win {
                    w.gpu.presenter.zoom = lumen_render::Zoom::FIT;
                }
                self.redraw();
            }
            Action::NextDisplay => {
                if let Screen::Stream(s) = &mut self.screen {
                    // Ask the Host for its display list; `switch_display` picks the next one when it comes.
                    s.status = "Asking the Host for its displays…".into();
                    let (client, generation, proxy) =
                        (s.connected.client.clone(), s.generation, self.proxy.clone());
                    self.runtime.spawn(async move {
                        let result = match client.displays().await {
                            Ok(d) => Ok(Some(d)),
                            Err(e) if no_display_list(&e) => {
                                tracing::info!("the Host has no display list: {e}");
                                Ok(None)
                            }
                            Err(e) => Err(e.to_string()),
                        };
                        let _ = proxy.send_event(UserEvent::Displays(generation, result));
                    });
                }
            }
            // A Key combo never gets here (the engine sends its keys); a Touch gesture and the Edge menu do.
            Action::SendCtrlAltDel => {
                let packets = match &mut self.screen {
                    Screen::Stream(s) => ctrl_alt_del(&mut s.engine, &mut s.keyboard),
                    _ => Vec::new(),
                };
                self.send(packets);
            }
        }
        self.redraw();
    }

    pub(super) fn engine_outputs(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Host(event) => {
                    if let Screen::Stream(s) = &mut self.screen
                        && let Some(packet) = s.keyboard.engine_event(event)
                    {
                        self.send([packet]);
                    }
                }
                Output::Action(action) => self.run_action(action),
            }
        }
    }

    /// Sends the person's Host key combo number `index`. It goes alone: modifiers latched in the Extra-keys row are
    /// dropped, as Ctrl+Alt+Del drops them.
    pub(super) fn run_host_combo(&mut self, index: usize) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let Some(combo) = self.config.settings.host_combos.get(index) else {
            return;
        };
        s.soft_keys.keys.clear_latched();
        let packets = host_combo(combo, &mut s.engine, &mut s.keyboard);
        self.send(packets);
    }

    /// The answer to the End confirm (End Stream in the Edge menu): either closes the popup and the menu under it,
    /// back to the Stream; End then ends the Stream.
    pub(super) fn end_confirm_answer(&mut self, answer: super::overlay::end_confirm::Answer) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let action = s.end_confirm.answer(answer);
        s.edge_menu = false;
        // Forget the finger that swiped the menu open; its updates never reached the trackpad after.
        let packets = s.trackpad.release();
        self.send(packets);
        if let Some(action) = action {
            self.run_action(action);
            if let Screen::Stream(s) = &mut self.screen {
                let ended = s.leaving == Some(Leave::End);
                s.end_confirm.after_end(ended);
            }
        }
        self.redraw();
    }

    /// Asks the Host to run its command `index` (Apollo's Host commands).
    pub(super) fn run_host_command(&mut self, index: u8) {
        if let Screen::Stream(s) = &self.screen
            && let Some(session) = &s.session
        {
            session.run_host_command(index);
        }
    }
}
