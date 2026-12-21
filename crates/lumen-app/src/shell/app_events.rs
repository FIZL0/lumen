//! What winit tells the app: the window's life, its input and the background work's events.

use std::sync::Arc;
use std::time::Instant;

use lumen_proto::input as proto_input;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{Window, WindowId};

use super::gpu::Gpu;
use super::host_list::find_saved;
use super::pacing::Pacer;
use super::stream_input::{modifier_state, set_picture};
use super::{LumenApp, Screen, UserEvent, Window_, home_indicator, overlay, pacing, screen_time, soft_keys, system_theme};
use crate::portrait::PortraitChoice;
use crate::stats::StatusNotice;

impl ApplicationHandler<UserEvent> for LumenApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.win.is_some() {
            // In the front again (iOS): after the Local Network prompt, or back from another app.
            let on_host_list = matches!(self.screen, Screen::Hosts);
            let searching = self.hosts_screen.searching;
            if self.look_again.on_return(on_host_list, searching) {
                self.refresh();
                self.redraw();
            }
            return;
        }
        let attrs = Window::default_attributes().with_title("lumen");
        // A phone's window is the whole screen; only a desktop window gets a starting size.
        let attrs = if cfg!(any(target_os = "ios", target_os = "android")) {
            attrs
        } else {
            attrs.with_inner_size(PhysicalSize::new(1280, 800))
        };
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("lumen: could not open a window: {e}");
                event_loop.exit();
                return;
            }
        };
        let gpu = match Gpu::new(window.clone()) {
            Ok(g) => g,
            Err(e) => {
                eprintln!("lumen: {e}");
                event_loop.exit();
                return;
            }
        };
        let egui = egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            system_theme::of(&window),
            None,
        );
        let proxy = self.proxy.clone();
        system_theme::watch(&window, move || {
            let _ = proxy.send_event(UserEvent::SystemTheme);
        });
        self.win = Some(Window_ {
            window,
            gpu,
            egui,
            home_indicator: home_indicator::HomeIndicator::default(),
        });
        if soft_keys::PHONE {
            soft_keys::setup(event_loop);
            let proxy = self.proxy.clone();
            crate::soft_keyboard::set_waker(move || {
                let _ = proxy.send_event(UserEvent::SoftKeys);
            });
        }
        if let Some(target) = self.connect_on_start.take() {
            match find_saved(&self.config, &target) {
                Some(key) => self.start_connect(key),
                None => {
                    self.hosts_screen.message =
                        Some(format!("No paired Host called {target}: pair it first"))
                }
            }
        }
        self.redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::CloseRequested => {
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
            if soft_keys::PHONE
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
                if response.consumed || on_toolbar {
                    return;
                }
            }
            self.stream_input(&event);
        } else if let Some(w) = &mut self.win {
            let response = w.egui.on_window_event(&w.window, &event);
            if response.repaint {
                w.window.request_redraw();
            }
        }
    }

    /// The system-key grab and the keep-awake hold raw handles into the window and the event loop's display: let
    /// them go first.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.system_grab = None;
        self.keep_awake_for_stream(false);
    }

    /// Android takes the native window away when the app goes to the background; drop the surface with it, and
    /// `resumed` opens a new one when the app comes back. Other platforms keep their window.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if cfg!(target_os = "android") {
            self.system_grab = None;
            self.win = None;
            // The soft keyboard goes with the window.
            crate::soft_keyboard::report_height(
                0.0,
                std::time::Duration::ZERO,
                crate::soft_keyboard::Curve::LINEAR,
            );
            if let Screen::Stream(s) = &mut self.screen {
                s.soft_keys.keys.set_soft_keyboard(false);
                s.soft_keys.focus_lost();
            }
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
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

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Frame => self.draw_now(Pacer::frame),
            UserEvent::Redraw => self.redraw(),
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
            UserEvent::Woke(name, result) => self.on_woke(name, result),
            UserEvent::Connected(generation, result) => self.on_connected(generation, result),
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // iOS delivers this in its redraw phase too: a redraw asked for here would be dropped.
        self.redraw_later.begin();
        self.take_soft_keyboard(event_loop);
        let now = Instant::now();
        // A window that kept its new size long enough: set the Stream up again at that size.
        if let Some(size) = self.resize.poll(now)
            && matches!(self.screen, Screen::Stream(_))
        {
            self.follow_stream(size, format!("Resizing to {}x{}…", size.0, size.1));
        }
        let mut deadline = self.resize.deadline();
        // A held redraw that no newer frame has replaced.
        if screen_time::retry_at().is_some_and(|t| t <= now) {
            self.draw_now(Pacer::ask);
        }
        // Still held, or held again: the screen can be later than it was thought to be.
        if let Some(t) = screen_time::retry_at() {
            deadline = Some(deadline.map_or(t, |d| d.min(t)));
        }
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s.prefix_since
        {
            let show_at = t + overlay::combo_sheet::HOLD;
            if show_at > now {
                deadline = Some(deadline.map_or(show_at, |d| d.min(show_at)));
            } else if !s.sheet_visible {
                self.redraw();
            }
        }
        // The one-time prefix hint: redraw when its time is up, so it goes.
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s.hint_until
        {
            if t > now {
                deadline = Some(deadline.map_or(t, |d| d.min(t)));
            } else {
                self.redraw();
            }
        }
        // The busy-restart, Portrait and refusal notices: redraw when their time is up, so they go.
        if let Screen::Stream(s) = &self.screen
            && let Some(t) = s
                .notice
                .as_ref()
                .and_then(StatusNotice::until)
                .or(s.portrait_notice.until())
                .or(s.refused_notice.until())
        {
            if t > now {
                deadline = Some(deadline.map_or(t, |d| d.min(t)));
            } else {
                self.redraw();
            }
        }
        // A finger held still on the Stream: once it has been long enough, Trackpad mode starts a drag.
        if let Screen::Stream(s) = &mut self.screen {
            set_picture(&mut s.trackpad, self.win.as_ref());
            let result = s.trackpad.tick(now);
            if let Some(at) = s.trackpad.deadline() {
                deadline = Some(deadline.map_or(at, |d| d.min(at)));
            }
            self.send(result.packets);
        }
        event_loop.set_control_flow(match deadline {
            Some(d) => ControlFlow::WaitUntil(d),
            None => ControlFlow::Wait,
        });
        self.redraw_after_frame();
    }
}
