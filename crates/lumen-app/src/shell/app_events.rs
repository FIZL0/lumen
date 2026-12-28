//! What winit tells the app. Only the callbacks are here; each area has a file of its own: [`window_open`]
//! (`resumed`, `suspended`), [`window_events`] (the window's life and input), [`user_events`] (background work and
//! device motion) and [`idle_wait`] (`about_to_wait`).
//!
//! [`window_open`]: super::window_open
//! [`window_events`]: super::window_events
//! [`user_events`]: super::user_events
//! [`idle_wait`]: super::idle_wait

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::{LumenApp, UserEvent};

impl ApplicationHandler<UserEvent> for LumenApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.on_resumed(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // The UI lab: the Lab window's events are its own, and in the phone layout the mouse is a finger.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        if self.lab.is_some() {
            if self.lab_window_event(event_loop, _id, &event) {
                return;
            }
            for event in self.lab_touch(event) {
                self.on_window_event(event_loop, event);
            }
            return;
        }
        self.on_window_event(event_loop, event);
    }

    /// The system-key grab and the keep-awake hold raw handles into the window and the event loop's display: let
    /// them go first.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // Not every way out asks the window to close first (Cmd+Q on macOS).
        self.save_window_state();
        self.system_grab = None;
        self.keep_awake_for_stream(false);
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.on_suspended();
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        self.on_device_event(event);
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        self.on_user_event(event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        self.lab_resize(event_loop);
        self.on_about_to_wait(event_loop);
    }
}
