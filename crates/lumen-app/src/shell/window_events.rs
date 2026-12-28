//! What winit says about the window: close, cover, resize, redraw, and its input.

use std::time::Instant;

use winit::event::{ElementState, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::PhysicalKey;

use super::actions::is_fullscreen_combo;
use super::pacing::Pacer;
use super::{LumenApp, Screen, UserEvent, pacing, screen_time};
use crate::more_settings::with_prefix;
use crate::portrait::PortraitChoice;

impl LumenApp {
    pub(super) fn on_window_event(&mut self, event_loop: &ActiveEventLoop, event: WindowEvent) {
        self.local_cursor.window_event(&event);
        match &event {
            WindowEvent::CloseRequested => {
                self.save_window_state();
                if let Screen::Stream(s) = &self.screen
                    && let Some(session) = &s.session
                {
                    // Leave the Host's app running, as closing a window should; the session's Drop also
                    // stops it, but the runtime must get the chance to tear down before the process exits.
                    session.stop(false);
                    std::thread::sleep(std::time::Duration::from_millis(300));
                }
                event_loop.exit();
                return;
            }
            WindowEvent::Touch(t) => {
                if let Some(w) = &mut self.win {
                    w.refresh_rate.wanted.touch(t.id, t.phase);
                    w.refresh_rate.follow(&w.window);
                }
            }
            WindowEvent::Occluded(covered) => {
                self.keep_awake_for_window(!covered);
                // iOS says so when another app takes the screen or the phone is locked, and when lumen is back; a
                // desktop's covered window streams on.
                if cfg!(target_os = "ios") {
                    if *covered {
                        self.stream_to_back();
                    } else {
                        self.stream_to_front();
                        self.redraw();
                    }
                }
            }
            WindowEvent::Resized(size) => {
                // Windows sends no `Occluded`, but gives a minimized window no size.
                if cfg!(windows) {
                    self.keep_awake_for_window(size.width > 0 && size.height > 0);
                }
                if let Some(w) = &mut self.win {
                    w.gpu.resize(size.width, size.height);
                }
                self.see_window();
                let turned = self
                    .orientation_watch
                    .window_resized((size.width, size.height));
                if matches!(self.screen, Screen::Stream(_)) {
                    self.resize
                        .window_resized((size.width, size.height), Instant::now());
                    // A phone turned with a fixed resolution: the window-size tracker ignores it, so the
                    // Stream follows the device here (a following resolution restarts through the tracker).
                    if turned.is_some()
                        && matches!(&self.screen, Screen::Stream(s) if s.portrait == PortraitChoice::FollowDevice)
                        && matches!(
                            self.config.settings.resolution,
                            crate::resolution::ResolutionChoice::Fixed { .. }
                        )
                        && let Some(base) = self.resize.current()
                    {
                        self.follow_stream(base, "Following the device's turn…".into());
                    }
                }
            }
            // Any change of Android's configuration comes as this, light and dark mode too (`system_theme`).
            WindowEvent::ScaleFactorChanged { .. } if cfg!(target_os = "android") => self.redraw(),
            WindowEvent::RedrawRequested => {
                // A Stream's redraw waits, as its frames do, while a picture waits for the screen.
                if pacing::DRAW_ON_ARRIVAL
                    && matches!(self.screen, Screen::Stream(_))
                    && !screen_time::may_draw(Pacer::redraw)
                {
                    let _ = self.proxy.send_event(UserEvent::Held);
                    return;
                }
                self.redraw_later.begin();
                self.draw();
                self.redraw_after_frame();
                return;
            }
            _ => {}
        }
        // Until the first picture the connecting HUD has the input, not the Host.
        if matches!(self.screen, Screen::Stream(_)) && !self.connecting() {
            // Phones: taps and touches reach the keyboard toolbar first; one on it is not for the Host.
            let pointer = matches!(
                event,
                WindowEvent::Touch(_)
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::CursorMoved { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::MouseWheel { .. }
            );
            if super::phone_layout()
                && pointer
                && let Some(w) = &mut self.win
            {
                let response = w.egui.on_window_event(&w.window, &event);
                let on_toolbar = match (&event, &mut self.screen) {
                    (WindowEvent::Touch(t), Screen::Stream(s)) => {
                        let ppp = egui_winit::pixels_per_point(&self.egui_ctx, &w.window);
                        let at = egui::pos2(
                            (t.location.x / f64::from(ppp)) as f32,
                            (t.location.y / f64::from(ppp)) as f32,
                        );
                        s.soft_keys.touch_on_toolbar(t.id, t.phase, at)
                    }
                    _ => false,
                };
                let lumens = response.consumed
                    || on_toolbar
                    || matches!(&self.screen, Screen::Stream(s) if s.edge_menu);
                // A touch for the Host changes nothing lumen draws: a redraw for each would only make the
                // Stream's frames wait. egui asks for one at every touch.
                if response.repaint && (lumens || !matches!(event, WindowEvent::Touch(_))) {
                    w.window.request_redraw();
                }
                // Letting go of a button pressed on the picture is the Host's, or it would hold it on.
                let hosts_release =
                    matches!(&self.screen, Screen::Stream(s) if s.mouse.is_release(&event));
                if (response.consumed || on_toolbar) && !hosts_release {
                    return;
                }
            }
            self.stream_input(&event);
        } else if self.fullscreen_key(&event) {
            // Not for the text field with the keyboard focus.
        } else if let Some(w) = &mut self.win {
            let response = w.egui.on_window_event(&w.window, &event);
            if response.repaint {
                w.window.request_redraw();
            }
        }
    }

    /// The fullscreen Key combo outside a Stream (the Host list, pairing, connecting): true when `event` is it.
    fn fullscreen_key(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                false
            }
            WindowEvent::KeyboardInput { event, .. } if !super::phone_layout() => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return false;
                };
                let bindings =
                    with_prefix(&self.input.combos, self.config.settings.combo_prefix);
                if !is_fullscreen_combo(&bindings, self.modifiers, code) {
                    return false;
                }
                // Input grab waits for the Stream's first picture, which looks at the window itself.
                if event.state == ElementState::Pressed && !event.repeat {
                    self.toggle_fullscreen();
                    self.redraw();
                }
                true
            }
            _ => false,
        }
    }
}
