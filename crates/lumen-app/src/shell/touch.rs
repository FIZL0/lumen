//! Touch as trackpad on the phone Stream screen: winit's touch points go through Trackpad mode
//! ([`lumen_input::Trackpad`]) and come out as the relative mouse, button and scroll packets a laptop trackpad
//! would send the Host.
//!
//! * One finger moving moves the Host's pointer; a quick tap left-clicks; a long press holds the left button
//!   for a drag.
//! * Two fingers moving scroll, the natural way (content follows the fingers, as on a phone).
//! * Two- and three-finger taps and three-finger swipes do what the gesture map says (a click or a local
//!   action).
//!
//! Time stamps are milliseconds since the trackpad was made, so tests can drive it with their own clock.

use std::time::{Duration, Instant};

use lumen_input::{
    Action, GestureMap, MouseButton, TouchEvent, TouchPhase, Trackpad, TrackpadConfig,
    TrackpadOutput,
};
use lumen_proto::input::{self as proto_input, InputPacket, MouseButton as HostButton};

/// Wheel units per point of finger travel when scrolling: about 40 points per notch, as browsers scroll.
const WHEEL_PER_POINT: f64 = 3.0;

/// What one touch update asks for.
#[derive(Debug, Default, PartialEq)]
pub struct TouchResult {
    /// Packets for the Host, in order.
    pub packets: Vec<InputPacket>,
    /// Local actions from gestures (end the Stream, show the stats, …).
    pub actions: Vec<Action>,
    /// A gesture asked to show the soft keyboard, or hide it when it is up.
    pub toggle_keyboard: bool,
}

/// One Stream's Trackpad mode.
pub struct TouchTrackpad {
    pad: Trackpad,
    /// The gesture map, kept to make the recogniser again after [`Self::release`].
    gestures: GestureMap,
    origin: Instant,
    /// Physical pixels per point, to scroll by points.
    scale: f64,
    /// Fingers down now.
    down: usize,
    /// When the first finger of the current touch went down (ms), while one is down.
    session_start: Option<u64>,
    /// Scroll not yet sent, in wheel units (vertical, horizontal).
    scroll_rest: (f64, f64),
}

impl TouchTrackpad {
    /// A trackpad with the default thresholds and this gesture map, for a window at `scale` pixels per point.
    pub fn new(map: GestureMap, scale: f64) -> Self {
        Self::with_config(TrackpadConfig::default(), map, scale)
    }

    pub fn with_config(config: TrackpadConfig, map: GestureMap, scale: f64) -> Self {
        Self {
            pad: Trackpad::new(config, map.clone()),
            gestures: map,
            origin: Instant::now(),
            scale: if scale > 0.0 { scale } else { 1.0 },
            down: 0,
            session_start: None,
            scroll_rest: (0.0, 0.0),
        }
    }

    /// The window moved to a screen with another scale.
    pub fn set_scale(&mut self, scale: f64) {
        if scale > 0.0 {
            self.scale = scale;
        }
    }

    /// Milliseconds since this trackpad was made.
    pub fn now_ms(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.origin).as_millis() as u64
    }

    /// Feeds one winit touch update that came at `now`.
    pub fn touch(&mut self, touch: &winit::event::Touch, now: Instant) -> TouchResult {
        let t = self.now_ms(now);
        self.touch_at(touch, t)
    }

    /// Feeds one winit touch update at `time_ms` (milliseconds since this trackpad was made).
    pub fn touch_at(&mut self, touch: &winit::event::Touch, time_ms: u64) -> TouchResult {
        let phase = match touch.phase {
            winit::event::TouchPhase::Started => TouchPhase::Started,
            winit::event::TouchPhase::Moved => TouchPhase::Moved,
            winit::event::TouchPhase::Ended => TouchPhase::Ended,
            winit::event::TouchPhase::Cancelled => TouchPhase::Cancelled,
        };
        match phase {
            TouchPhase::Started => {
                if self.down == 0 {
                    self.session_start = Some(time_ms);
                    self.scroll_rest = (0.0, 0.0);
                }
                self.down += 1;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.down = self.down.saturating_sub(1);
                if self.down == 0 {
                    self.session_start = None;
                }
            }
            TouchPhase::Moved => {}
        }
        let outputs = self.pad.touch(TouchEvent::new(
            touch.id,
            phase,
            touch.location.x,
            touch.location.y,
            time_ms,
        ));
        self.convert(outputs)
    }

    /// Call when [`Self::deadline`] comes: a finger held still that long starts a drag.
    pub fn tick(&mut self, now: Instant) -> TouchResult {
        let t = self.now_ms(now);
        self.tick_at(t)
    }

    pub fn tick_at(&mut self, time_ms: u64) -> TouchResult {
        let outputs = self.pad.tick(time_ms);
        self.convert(outputs)
    }

    /// When to call [`Self::tick`] next: the moment a still finger turns into a long press. None when no
    /// finger is down or that moment has passed.
    pub fn deadline(&self) -> Option<Instant> {
        let start = self.session_start?;
        if self.down != 1 || self.pad.dragging() {
            return None;
        }
        let at = self.origin + Duration::from_millis(start + self.pad.config().long_press_ms);
        (at > Instant::now()).then_some(at)
    }

    /// The window lost the focus or the Stream ends: let go of a held drag, and forget the fingers.
    pub fn release(&mut self) -> Vec<InputPacket> {
        let mut packets = Vec::new();
        if self.pad.dragging() {
            packets.push(proto_input::mouse_button_packet(HostButton::Left, false));
        }
        // A new recogniser forgets the fingers.
        self.pad = Trackpad::new(*self.pad.config(), self.gestures.clone());
        self.down = 0;
        self.session_start = None;
        self.scroll_rest = (0.0, 0.0);
        packets
    }

    fn convert(&mut self, outputs: Vec<TrackpadOutput>) -> TouchResult {
        let mut result = TouchResult::default();
        for output in outputs {
            match output {
                TrackpadOutput::MouseMove { dx, dy } => {
                    result
                        .packets
                        .extend(proto_input::mouse_motion_packets(dx, dy));
                }
                TrackpadOutput::ButtonDown(b) => result
                    .packets
                    .push(proto_input::mouse_button_packet(host_button(b), true)),
                TrackpadOutput::ButtonUp(b) => result
                    .packets
                    .push(proto_input::mouse_button_packet(host_button(b), false)),
                TrackpadOutput::Scroll { dx, dy } => self.scroll(dx, dy, &mut result.packets),
                TrackpadOutput::Action(a) => result.actions.push(a),
                TrackpadOutput::ToggleKeyboard => result.toggle_keyboard = !result.toggle_keyboard,
            }
        }
        result
    }

    /// Natural scrolling: fingers moving down show what is above (scroll up, a positive wheel amount); fingers
    /// moving right show what is to the left (a negative horizontal amount).
    fn scroll(&mut self, dx: f64, dy: f64, packets: &mut Vec<InputPacket>) {
        let v = self.scroll_rest.0 + dy / self.scale * WHEEL_PER_POINT;
        let h = self.scroll_rest.1 - dx / self.scale * WHEEL_PER_POINT;
        let to16 = |x: f64| x.trunc().clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        let (sv, sh) = (to16(v), to16(h));
        self.scroll_rest = (v - f64::from(sv), h - f64::from(sh));
        if sv != 0 {
            packets.push(proto_input::scroll_packet(sv));
        }
        if sh != 0 {
            packets.push(proto_input::horizontal_scroll_packet(sh));
        }
    }
}

fn host_button(b: MouseButton) -> HostButton {
    match b {
        MouseButton::Left => HostButton::Left,
        MouseButton::Middle => HostButton::Middle,
        MouseButton::Right => HostButton::Right,
    }
}
