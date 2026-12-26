//! Keyboard, mouse and touch input of the Stream, on its way to the Host.

use std::time::Instant;

use lumen_proto::input::{self as proto_input, MouseButton as HostButton};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{ModifiersState, PhysicalKey};

use super::keys::{self, MappedKey};
use super::{LumenApp, Screen, Window_, stream_focus, touch};
use crate::host_combos;
use crate::portrait;
use crate::server_commands;

/// Touch moves the Host's pointer like a trackpad only on phones; a desktop touchscreen is left alone.
pub(super) const TOUCH_AS_TRACKPAD: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// Tells the Stream's touch handling where the picture is fitted in the window (none before a frame), for
/// pinch to zoom, Direct touch and Touch passthrough.
pub(super) fn set_picture(trackpad: &mut touch::TouchTrackpad, win: Option<&Window_>) {
    match win {
        Some(w) => {
            trackpad.set_picture(w.gpu.presenter.fit_placement(w.gpu.size()), w.gpu.size());
            // The zoom follows the pointer by how far the Host moved it, in the Stream's pixels.
            trackpad.set_stream_size(w.gpu.presenter.frame_size());
        }
        None => {
            trackpad.set_picture(None, (0, 0));
            trackpad.set_stream_size(None);
        }
    }
}

/// Slides the picture with the soft keyboard into the window above the Keyboard toolbar, drawn at `toolbar` (in
/// points of `scale` pixels) in this frame, and tells the Stream's touch handling where it went.
pub(super) fn slide_picture(
    trackpad: &mut touch::TouchTrackpad,
    win: &mut Window_,
    toolbar: Option<egui::Rect>,
    scale: f32,
) {
    set_picture(trackpad, Some(win));
    match toolbar {
        Some(toolbar) => {
            let (height, _) = crate::soft_keyboard::height(Instant::now());
            let area = (toolbar.top() * scale).round().max(0.0) as u32;
            trackpad.set_keyboard(height, crate::soft_keyboard::going_to(), area);
        }
        // No toolbar on this screen, so no soft keyboard of the Stream's.
        None => trackpad.set_keyboard(0.0, 0.0, 0),
    }
    win.gpu.presenter.slide = trackpad.slide();
}

/// The modifier a key sets, for keys the system-key grab took outside winit.
pub(super) fn modifier_state(code: winit::keyboard::KeyCode) -> Option<ModifiersState> {
    use winit::keyboard::KeyCode as K;
    Some(match code {
        K::ControlLeft | K::ControlRight => ModifiersState::CONTROL,
        K::AltLeft | K::AltRight => ModifiersState::ALT,
        K::ShiftLeft | K::ShiftRight => ModifiersState::SHIFT,
        K::SuperLeft | K::SuperRight => ModifiersState::SUPER,
        _ => return None,
    })
}

impl LumenApp {
    pub(super) fn stream_key(&mut self, code: winit::keyboard::KeyCode, pressed: bool) {
        if let Some(g) = &mut self.system_grab {
            g.key(code, pressed);
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        // A modifier latched in the phone's extra-keys row: the key goes with it as one chord.
        let engine_key = match keys::map(code) {
            Some(MappedKey::Engine(key)) => Some(key),
            _ => None,
        };
        if let Some(packets) = s
            .soft_keys
            .latched_key(code, engine_key, pressed, &mut s.keyboard)
        {
            self.send(packets);
            return;
        }
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        match keys::map(code) {
            Some(MappedKey::Engine(key)) => {
                let prefix_held = s.prefix_since.is_some();
                match s
                    .host_commands
                    .key(key, pressed, prefix_held, s.engine.bindings())
                {
                    server_commands::KeyUse::Run(index) => {
                        // As for a Key combo: the Host must not keep the prefix modifiers held.
                        let outputs = s.engine.release_host_keys();
                        self.engine_outputs(outputs);
                        self.run_host_command(index);
                        return;
                    }
                    server_commands::KeyUse::Swallow => return,
                    server_commands::KeyUse::Pass => {}
                }
                let Screen::Stream(s) = &mut self.screen else {
                    return;
                };
                if pressed && prefix_held {
                    let combos = &self.config.settings.host_combos;
                    let digits =
                        host_combos::chord_keys(combos.len(), s.engine.bindings(), &s.host_commands);
                    if let Some(i) = digits.iter().position(|&d| d == Some(key))
                        && let Some(outputs) = s.engine.key_for_chord(key, &combos[i].keys())
                    {
                        self.engine_outputs(outputs);
                        return;
                    }
                }
                let event = if pressed {
                    lumen_input::KeyEvent::down(key)
                } else {
                    lumen_input::KeyEvent::up(key)
                };
                let outputs = s.engine.key(event);
                self.engine_outputs(outputs);
            }
            // A release is only sent for a key the Host holds (focus loss may have released it already).
            Some(MappedKey::Direct(key)) if pressed || s.keyboard.is_down(key) => {
                let packet = s.keyboard.packet(key, pressed);
                self.send([packet]);
            }
            Some(MappedKey::Direct(_)) => {}
            None => {}
        }
    }

    pub(super) fn update_prefix(&mut self) {
        let Screen::Stream(s) = &mut self.screen else {
            return;
        };
        let held: Vec<lumen_input::Modifier> = [
            (ModifiersState::CONTROL, lumen_input::Modifier::Ctrl),
            (ModifiersState::ALT, lumen_input::Modifier::Alt),
            (ModifiersState::SHIFT, lumen_input::Modifier::Shift),
            (ModifiersState::SUPER, lumen_input::Modifier::Super),
        ]
        .into_iter()
        .filter(|(state, _)| self.modifiers.contains(*state))
        .map(|(_, m)| m)
        .collect();
        let prefix: Vec<lumen_input::Modifier> =
            s.engine.bindings().prefix().iter().copied().collect();
        let exact = held.len() == prefix.len() && prefix.iter().all(|m| held.contains(m));
        s.prefix_since = match (exact, s.prefix_since) {
            (true, Some(t)) => Some(t),
            (true, None) => Some(Instant::now()),
            (false, _) => None,
        };
    }

    /// Handles a window event while streaming; true when it was input for the Host.
    pub(super) fn stream_input(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.stream_key(code, event.state == ElementState::Pressed);
                }
                true
            }
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => {
                self.soft_key_typed(vec![crate::soft_keyboard::SoftKey::Text(text.clone())]);
                true
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                self.update_prefix();
                self.redraw();
                true
            }
            WindowEvent::Focused(false) => {
                if let Screen::Stream(s) = &mut self.screen {
                    // The input grab ends with focus (below): the engine stops sending Super too.
                    let mut packets = stream_focus::lost(&mut s.engine, &mut s.keyboard);
                    packets.extend(s.trackpad.release());
                    s.prefix_since = None;
                    s.sheet_visible = false;
                    s.soft_keys.focus_lost();
                    self.send(packets);
                }
                self.set_grab(false);
                // The person may have copied something on the Host to paste elsewhere: fetch it.
                if let Screen::Stream(s) = &mut self.screen
                    && let Some(request) = s.clipboard.focus_lost()
                {
                    self.host_clipboard(request);
                }
                true
            }
            WindowEvent::Focused(true) => {
                // Input grab ended with focus: put it back as the setting wants (Always, or Fullscreen in a
                // fullscreen window), or Super stays local for the rest of the Stream.
                let fullscreen = self
                    .win
                    .as_ref()
                    .is_some_and(|w| w.window.fullscreen().is_some());
                self.apply_grab_choice(fullscreen);
                self.send_local_clipboard();
                false
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.grabbed {
                    return true;
                }
                let Screen::Stream(s) = &self.screen else {
                    return false;
                };
                if !s.started {
                    return true;
                }
                let Some(gpu) = self.win.as_ref().map(|w| &w.gpu) else {
                    return true;
                };
                if let Some(p) = gpu.presenter.placement(gpu.size()) {
                    let x = (position.x - f64::from(p.x)).clamp(0.0, f64::from(p.width.max(1) - 1));
                    let y =
                        (position.y - f64::from(p.y)).clamp(0.0, f64::from(p.height.max(1) - 1));
                    // A turned picture (Portrait mode on a Host that cannot turn its display): the point
                    // in the Stream's own axes.
                    let ((x, y), (w, h)) = portrait::unrotate(
                        (x, y),
                        (f64::from(p.width), f64::from(p.height)),
                        p.rotation,
                    );
                    let clamp16 = |v: f64| v.clamp(0.0, f64::from(i16::MAX)) as i16;
                    self.send([proto_input::mouse_position_packet(
                        clamp16(x),
                        clamp16(y),
                        clamp16(w),
                        clamp16(h),
                    )]);
                }
                true
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => HostButton::Left,
                    MouseButton::Right => HostButton::Right,
                    MouseButton::Middle => HostButton::Middle,
                    MouseButton::Back => HostButton::X1,
                    MouseButton::Forward => HostButton::X2,
                    MouseButton::Other(_) => return true,
                };
                self.send([proto_input::mouse_button_packet(
                    button,
                    *state == ElementState::Pressed,
                )]);
                true
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (
                        x * f32::from(proto_input::WHEEL_DELTA),
                        y * f32::from(proto_input::WHEEL_DELTA),
                    ),
                    // About 40 pixels per notch, as browsers scroll.
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32 * 3.0, p.y as f32 * 3.0),
                };
                let to16 =
                    |v: f32| v.round().clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
                let mut packets = Vec::new();
                if to16(dy) != 0 {
                    packets.push(proto_input::scroll_packet(to16(dy)));
                }
                if to16(dx) != 0 {
                    packets.push(proto_input::horizontal_scroll_packet(to16(dx)));
                }
                self.send(packets);
                true
            }
            WindowEvent::Touch(t) if TOUCH_AS_TRACKPAD || super::phone_layout() => {
                if let Screen::Stream(s) = &mut self.screen {
                    if s.edge_menu {
                        // The open edge menu has the touches (egui saw them before this).
                        return true;
                    }
                    set_picture(&mut s.trackpad, self.win.as_ref());
                    let result = s.trackpad.touch(t, Instant::now());
                    let zoom = s.trackpad.zoom();
                    if result.open_edge_menu {
                        // Only a lone finger opens it, so the Host has no button held down.
                        s.edge_menu = true;
                        self.redraw();
                        return true;
                    }
                    if result.zoomed {
                        // A pinch zoomed or panned the picture.
                        if let Some(w) = &mut self.win {
                            w.gpu.presenter.zoom = zoom;
                        }
                        self.redraw();
                    }
                    self.send(result.packets);
                    let acted = !result.actions.is_empty();
                    for action in result.actions {
                        self.run_action(action);
                    }
                    if acted {
                        // An action may change an overlay (Stats), and a touch alone asks for no redraw.
                        self.redraw();
                    }
                    if result.toggle_keyboard && super::phone_layout() {
                        self.toggle_soft_keyboard();
                        self.redraw();
                    }
                }
                true
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Screen::Stream(s) = &mut self.screen {
                    s.trackpad.set_scale(*scale_factor);
                }
                false
            }
            _ => false,
        }
    }
}
