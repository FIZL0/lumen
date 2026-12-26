//! The UI lab in the shell (`lumen --lab`, [`super::run_lab`]): the Lab window beside the app window, the switch
//! between the phone and the desktop layout, the mouse acting as a finger in the phone layout, and the prompt box's
//! picture of the app window. The fake Hosts, the panel and the filing are in [`crate::lab`].
//!
//! The phone layout makes the app window iPhone-sized (393 by 852 points, a fixed size, so a tiling window manager
//! floats it), gives it the phone's safe area (status bar and home indicator), and turns on what the app does only on
//! phones: touch as trackpad, the keyboard toolbar and the Edge menu.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;

use egui::epaint::MarginF32;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{DeviceId, ElementState, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use super::gpu::Gpu;
use super::{LumenApp, PHONE_LAYOUT, Screen, UserEvent};
use crate::lab::panel::{self, Panel, PanelAction};
use crate::lab::prompt::{self, Filing, TaskKind};
use crate::lab::{Lab, LabStore, Layout};

/// The phone layout's screen, in points: an iPhone 16 in portrait.
pub const PHONE_SIZE: LogicalSize<f64> = LogicalSize::new(393.0, 852.0);
/// Its status bar with the Dynamic Island, and the home indicator.
pub const PHONE_INSETS: MarginF32 = MarginF32 {
    top: 59.0,
    left: 0.0,
    right: 0.0,
    bottom: 34.0,
};
/// The desktop layout's window, as the app opens it.
pub const DESKTOP_SIZE: PhysicalSize<u32> = PhysicalSize::new(1280, 800);
/// The finger the mouse plays in the phone layout.
const FINGER: u64 = 1;

/// The Lab window: a second window with its own GPU side and egui.
struct LabWindow {
    window: Arc<Window>,
    gpu: Gpu,
    egui: egui_winit::State,
    ctx: egui::Context,
}

/// The lab's state in the shell.
pub(super) struct LabShell {
    lab: Lab,
    panel: Panel,
    proxy: EventLoopProxy<UserEvent>,
    window: Option<LabWindow>,
    /// A prompt to file once the app window's next frame is pictured.
    waiting_picture: Option<(TaskKind, String)>,
    /// What filing the last prompt came to.
    filed: Option<mpsc::Receiver<Result<String, String>>>,
    /// A size the app window took at once on a layout switch, handled as its `Resized` event ([`LumenApp::lab_resize`]).
    resized: Option<PhysicalSize<u32>>,
    /// The phone layout's finger, played by the mouse.
    finger: Finger,
}

/// The phone layout's finger: the mouse's left button holds it down and moving the mouse drags it, so the app gets
/// the same touches a phone sends.
#[derive(Debug, Default)]
pub struct Finger {
    cursor: PhysicalPosition<f64>,
    down: bool,
}

impl Finger {
    /// The touches a window event of the mouse makes; other events pass through as they are.
    pub fn event(&mut self, event: WindowEvent) -> Vec<WindowEvent> {
        let touch = |device_id: DeviceId, phase: TouchPhase, location: PhysicalPosition<f64>| {
            WindowEvent::Touch(Touch {
                device_id,
                phase,
                location,
                force: None,
                id: FINGER,
            })
        };
        match event {
            WindowEvent::CursorMoved { device_id, position } => {
                self.cursor = position;
                if self.down {
                    vec![touch(device_id, TouchPhase::Moved, position)]
                } else {
                    Vec::new()
                }
            }
            WindowEvent::MouseInput {
                device_id,
                state,
                button: MouseButton::Left,
            } => {
                let down = state == ElementState::Pressed;
                if down == self.down {
                    return Vec::new();
                }
                self.down = down;
                let phase = if down { TouchPhase::Started } else { TouchPhase::Ended };
                vec![touch(device_id, phase, self.cursor)]
            }
            WindowEvent::CursorLeft { device_id } if self.down => {
                self.down = false;
                vec![touch(device_id, TouchPhase::Cancelled, self.cursor)]
            }
            WindowEvent::MouseInput { .. } | WindowEvent::CursorEntered { .. } | WindowEvent::CursorLeft { .. } => {
                Vec::new()
            }
            other => vec![other],
        }
    }
}

impl LabShell {
    pub(super) fn open(store: LabStore, proxy: EventLoopProxy<UserEvent>) -> Result<LabShell, String> {
        let wake = proxy.clone();
        let lab = Lab::open(
            store,
            Arc::new(move || {
                let _ = wake.send_event(UserEvent::Lab);
            }),
        )?;
        PHONE_LAYOUT.store(lab.config.layout == Layout::Phone, Ordering::Relaxed);
        Ok(LabShell {
            lab,
            panel: Panel::default(),
            proxy,
            window: None,
            waiting_picture: None,
            filed: None,
            resized: None,
            finger: Finger::default(),
        })
    }

    pub(super) fn lab(&self) -> &Lab {
        &self.lab
    }

    fn layout(&self) -> Layout {
        self.lab.config.layout
    }

    fn redraw(&self) {
        if let Some(w) = &self.window {
            w.window.request_redraw();
        }
    }
}

/// Sizes the app window for `layout`. The phone's is fixed (a tiling window manager floats a window that cannot
/// be resized); the desktop's can be resized again.
/// Returns the new size when the platform applied it at once: then no `Resized` event comes for it.
fn apply_layout(window: &Window, layout: Layout) -> Option<PhysicalSize<u32>> {
    let applied = match layout {
        Layout::Phone => {
            window.set_min_inner_size(Some(PHONE_SIZE));
            window.set_max_inner_size(Some(PHONE_SIZE));
            window.set_resizable(false);
            window.request_inner_size(PHONE_SIZE)
        }
        Layout::Desktop => {
            window.set_resizable(true);
            window.set_min_inner_size(None::<LogicalSize<f64>>);
            window.set_max_inner_size(None::<LogicalSize<f64>>);
            window.request_inner_size(DESKTOP_SIZE)
        }
    };
    window.set_title(match layout {
        Layout::Phone => "lumen (UI lab, phone layout)",
        Layout::Desktop => "lumen (UI lab, desktop layout)",
    });
    applied
}

/// The phone layout's safe area insets, for the app window's egui input.
pub fn phone_insets() -> Option<egui::SafeAreaInsets> {
    (PHONE_LAYOUT.load(Ordering::Relaxed) && !super::soft_keys::PHONE).then_some(egui::SafeAreaInsets(PHONE_INSETS))
}

impl LumenApp {
    /// The app window is open: give it the lab's layout and open the Lab window beside it.
    pub(super) fn lab_resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(lab) = &mut self.lab else { return };
        if lab.window.is_some() {
            return;
        }
        if let Some(w) = &self.win {
            lab.resized = apply_layout(&w.window, lab.layout());
        }
        let attrs = Window::default_attributes()
            .with_title("lumen UI lab")
            .with_inner_size(LogicalSize::new(440.0, 820.0));
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                eprintln!("lumen: could not open the Lab window: {e}");
                return;
            }
        };
        let gpu = match Gpu::new(window.clone()) {
            Ok(g) => g,
            Err(e) => {
                eprintln!("lumen: the Lab window: {e}");
                return;
            }
        };
        let ctx = egui::Context::default();
        let egui = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        lab.window = Some(LabWindow {
            window,
            gpu,
            egui,
            ctx,
        });
        lab.redraw();
    }

    /// Handles `event` when it is the Lab window's; false when it is the app window's.
    pub(super) fn lab_window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: &WindowEvent) -> bool {
        let Some(lab) = &mut self.lab else { return false };
        let Some(w) = &mut lab.window else { return false };
        if w.window.id() != id {
            return false;
        }
        match event {
            // Closing the Lab window ends the lab, as closing the app window does.
            WindowEvent::CloseRequested => {
                self.on_window_event(event_loop, WindowEvent::CloseRequested);
            }
            WindowEvent::Resized(size) => {
                w.gpu.resize(size.width, size.height);
                w.window.request_redraw();
            }
            WindowEvent::RedrawRequested => self.lab_draw(),
            _ => {
                let response = w.egui.on_window_event(&w.window, event);
                if response.repaint {
                    w.window.request_redraw();
                }
            }
        }
        true
    }

    /// Before the event loop waits: a size the app window took at once on a layout switch is handled as winit's
    /// `Resized` would be (the GPU surface, the Stream's size).
    pub(super) fn lab_resize(&mut self, event_loop: &ActiveEventLoop) {
        let Some(size) = self.lab.as_mut().and_then(|l| l.resized.take()) else {
            return;
        };
        self.on_window_event(event_loop, WindowEvent::Resized(size));
        self.redraw();
    }

    /// A fake Host's state changed, or a prompt was filed.
    pub(super) fn lab_wake(&mut self) {
        let Some(lab) = &mut self.lab else { return };
        // A fake Host paired or forgot a Client: lab.toml keeps it at once, not only when the lab ends.
        if let Err(e) = lab.lab.save() {
            lab.panel.status = Some(e);
        }
        if let Some(rx) = &lab.filed
            && let Ok(result) = rx.try_recv()
        {
            lab.filed = None;
            lab.panel.filing = false;
            lab.panel.status = Some(match result {
                Ok(said) => {
                    lab.panel.prompt.clear();
                    format!("Filed. {said}")
                }
                Err(e) => format!("Not filed: {e}"),
            });
        }
        lab.redraw();
    }

    fn lab_draw(&mut self) {
        let app_pin = match &self.screen {
            Screen::Pairing { pin: Some(pin), .. } => Some(pin.clone()),
            _ => None,
        };
        let Some(lab) = &mut self.lab else { return };
        let Some(w) = &mut lab.window else { return };
        let raw = w.egui.take_egui_input(&w.window);
        let layout = lab.lab.config.layout;
        let mut actions = Vec::new();
        let output = w.ctx.run_ui(raw, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                actions = panel::show(ui, &mut lab.panel, &lab.lab, layout, app_pin.as_deref());
            });
        });
        w.egui.handle_platform_output(&w.window, output.platform_output.clone());
        let ppp = output.pixels_per_point;
        let repaint = output.viewport_output.values().any(|v| v.repaint_delay.is_zero());
        w.gpu.render(false, &w.ctx, output, ppp);
        if repaint {
            w.window.request_redraw();
        }
        for action in actions {
            self.lab_action(action);
        }
    }

    fn lab_action(&mut self, action: PanelAction) {
        let Some(lab) = &mut self.lab else { return };
        let result = match action {
            PanelAction::Layout(layout) => {
                lab.lab.config.layout = layout;
                PHONE_LAYOUT.store(layout == Layout::Phone, Ordering::Relaxed);
                if let Some(w) = &self.win {
                    lab.resized = apply_layout(&w.window, layout);
                }
                lab.lab.save()
            }
            PanelAction::Add(new) => lab.lab.add(&new, &self.store, &mut self.config).map(|_| ()),
            PanelAction::Remove(id) => lab.lab.remove(&id, &self.store, &mut self.config),
            PanelAction::Online(id, on) => lab.lab.set_online(&id, on),
            PanelAction::Slow(id, slow) => lab.lab.set_slow(&id, slow),
            PanelAction::TypePin(id, pin) => {
                if let Some(fake) = lab.lab.fake(&id) {
                    fake.type_pin(&pin);
                }
                Ok(())
            }
            PanelAction::OneTimePin(id, passphrase) => {
                if let Some(fake) = lab.lab.fake(&id) {
                    fake.one_time_pin(&passphrase);
                }
                Ok(())
            }
            PanelAction::UnpairAll(id) => {
                if let Some(fake) = lab.lab.fake(&id) {
                    fake.unpair_all();
                }
                lab.lab.save()
            }
            PanelAction::File(kind, text) => {
                // The app window's next frame is pictured, then filed with the prompt (`lab_after_draw`).
                lab.waiting_picture = Some((kind, text));
                lab.panel.filing = true;
                lab.panel.status = None;
                if let Some(w) = &mut self.win {
                    w.gpu.capture_next = true;
                    w.window.request_redraw();
                }
                Ok(())
            }
        };
        if let Err(e) = result {
            lab.panel.status = Some(e);
        }
        lab.redraw();
        // The Host list shows the fake Hosts as they are now.
        self.rows = crate::hosts::merge_hosts(&self.config, &self.discovered);
        self.refresh();
        self.redraw();
    }

    /// The screen the app window shows, in words, for a filed prompt.
    fn lab_screen_name(&self) -> String {
        match &self.screen {
            _ if self.connect.as_ref().is_some_and(|c| c.waiting()) => "Connecting".into(),
            Screen::Hosts => "Host list".into(),
            Screen::Pairing { pin: None, .. } => "Pairing (one-time PIN)".into(),
            Screen::Pairing { .. } => "Pairing".into(),
            Screen::Connecting => "Connecting".into(),
            Screen::Stream(s) if s.edge_menu => "Stream, Edge menu open".into(),
            Screen::Stream(_) => "Stream".into(),
        }
    }

    /// After the app window drew: the picture a prompt waits for is saved, and the prompt filed with it.
    pub(super) fn lab_after_draw(&mut self) {
        let screen = self.lab_screen_name();
        let Some(lab) = &mut self.lab else { return };
        if lab.waiting_picture.is_none() {
            return;
        }
        let Some(w) = &mut self.win else { return };
        let Some(picture) = w.gpu.take_picture() else {
            // No surface texture came this time: picture the next frame.
            w.gpu.capture_next = true;
            w.window.request_redraw();
            return;
        };
        let Some((kind, text)) = lab.waiting_picture.take() else { return };
        let layout = lab.layout().label();
        let dir = lab.lab.store().pictures_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path: PathBuf = dir.join(format!("{stamp}-{layout}.png"));
        let saved = std::fs::create_dir_all(&dir)
            .map_err(|e| e.to_string())
            .and_then(|()| crate::snapshot::write_png(&picture, &path));
        let filing = Filing {
            kind,
            text,
            layout,
            screen,
            size: (picture.width, picture.height),
            picture: match saved {
                Ok(()) => Some(path),
                Err(e) => {
                    tracing::warn!("lab: the picture was not saved: {e}");
                    None
                }
            },
        };
        let (tx, rx) = mpsc::channel();
        lab.filed = Some(rx);
        let proxy = lab.proxy.clone();
        std::thread::spawn(move || {
            let _ = tx.send(prompt::file(&filing));
            let _ = proxy.send_event(UserEvent::Lab);
        });
    }

    /// The phone layout: the mouse is a finger. Its left button puts the finger down and lifts it, a move with it
    /// held moves the finger, and a move without it is nothing (a phone has no pointer hovering). Other events,
    /// and every event in the desktop layout, are handed on as they are.
    pub(super) fn lab_touch(&mut self, event: WindowEvent) -> Vec<WindowEvent> {
        let Some(lab) = &mut self.lab else {
            return vec![event];
        };
        if lab.layout() != Layout::Phone {
            return vec![event];
        }
        lab.finger.event(event)
    }
}
