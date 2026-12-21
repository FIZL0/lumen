//! The local actions of Key combos, Touch gestures and the Edge menu, and Apollo's Host commands.

use lumen_input::{Action, Output};
use winit::window::Fullscreen;

use super::{LumenApp, Screen, UserEvent};
use crate::clipboard;
use crate::session::no_display_list;

impl LumenApp {
    /// Runs a local action from a Key combo.
    pub(super) fn run_action(&mut self, action: Action) {
        match action {
            Action::ToggleGrab => {
                let on = matches!(&self.screen, Screen::Stream(s) if s.engine.is_grabbed());
                self.set_grab(on);
            }
            Action::ToggleFullscreen => {
                if let Some(w) = &self.win {
                    let full = w.window.fullscreen().is_some();
                    w.window.set_fullscreen(if full {
                        None
                    } else {
                        Some(Fullscreen::Borderless(None))
                    });
                    // The window may report the new state only later (Wayland): use the one asked for.
                    self.apply_grab_choice(!full);
                }
            }
            Action::Quit => {
                if let Screen::Stream(s) = &mut self.screen
                    && let Some(session) = &s.session
                {
                    s.restart_at = None;
                    session.stop(true);
                    s.status = "Ending the Stream…".into();
                }
            }
            Action::ToggleStats => {
                if let Screen::Stream(s) = &mut self.screen {
                    s.stats_level = s.stats_level.next();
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
                    Some(Ok(packets)) => self.send(packets),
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
            // Not built yet.
            Action::SendCtrlAltDel => {
                tracing::info!("{action} is not available yet");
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
                        && let Some(session) = &s.session
                    {
                        session.send_input(packet);
                    }
                }
                Output::Action(action) => self.run_action(action),
            }
        }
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
