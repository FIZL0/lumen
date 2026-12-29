//! Opening the window: what the app does when winit says it may (`resumed`).

use std::sync::Arc;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use super::gpu::Gpu;
use super::host_list::find_saved;
use super::{
    LumenApp, Screen, UserEvent, Window_, home_indicator, refresh_rate, soft_keys, status_bar, system_theme,
    window_icon,
};

impl LumenApp {
    pub(super) fn on_resumed(&mut self, event_loop: &ActiveEventLoop) {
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
        let attrs = window_icon::with_app_identity(Window::default_attributes().with_title("lumen"));
        // A phone's window is the whole screen; only a desktop window gets a starting size and fullscreen.
        let attrs = if cfg!(any(target_os = "ios", target_os = "android")) {
            attrs
        } else {
            self.as_window_was_left(event_loop, attrs)
        };
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("lumen: could not open a window: {e}");
                event_loop.exit();
                return;
            }
        };
        // Back from the background (Android): the kept GPU side gets a surface for the new window.
        let kept = self
            .kept_gpu
            .take()
            .and_then(|mut gpu| match gpu.reopen(window.clone()) {
                Ok(()) => Some(gpu),
                Err(e) => {
                    tracing::warn!("{e}: starting the GPU side again");
                    None
                }
            });
        let gpu = match kept.map_or_else(|| Gpu::new(window.clone()), Ok) {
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
            status_bar: status_bar::StatusBar::default(),
            refresh_rate: refresh_rate::RefreshRate::default(),
        });
        if soft_keys::PHONE {
            soft_keys::setup(event_loop);
            let proxy = self.proxy.clone();
            crate::soft_keyboard::set_waker(move || {
                let _ = proxy.send_event(UserEvent::SoftKeys);
            });
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.lab_resumed(event_loop);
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

    /// Android takes the native window away when the app goes to the background; drop the surface with it, and
    /// `resumed` opens a new one when the app comes back. Other platforms keep their window.
    pub(super) fn on_suspended(&mut self) {
        if cfg!(target_os = "android") {
            self.system_grab = None;
            // The surface goes with the native window; the rest of the GPU side stays for `resumed` (B74).
            if let Some(mut win) = self.win.take() {
                win.gpu.close_surface();
                self.kept_gpu = Some(win.gpu);
            }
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
}
