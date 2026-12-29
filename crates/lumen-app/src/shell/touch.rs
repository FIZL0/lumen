//! Touch on the phone Stream screen, in the Touch mode the settings pick:
//!
//! * Trackpad mode ([`lumen_input::Trackpad`]): the screen works as a laptop trackpad. One finger moving moves the Host's pointer; a quick tap left-clicks; a long
//!   press holds the left button for a drag.
//! * Direct touch ([`lumen_input::DirectTouch`]): the pointer jumps to the finger (absolute mouse packets);
//!   a tap left-clicks there, moving drags, a long press right-clicks.
//! * Touch passthrough ([`lumen_input::TouchPassthrough`]): every finger goes to the Host as a touch packet.
//!
//! In Trackpad mode and Direct touch, two fingers moving scroll, the natural way (content follows the fingers,
//! as on a phone), and two- and three-finger taps and three-finger swipes do what the gesture map says (a
//! click or a local action). In every mode, one finger swiping in from the left edge opens the edge menu
//! ([`EdgeSwipe`]); nothing of it reaches the Host.
//!
//! Direct touch and Touch passthrough need to know where the picture is in the window ([`StreamView`]): until
//! it is set, their touches are dropped, from the finger's start to its lift.
//!
//! Picture zoom: in Trackpad mode and Direct touch, two fingers spreading apart or closing in (a pinch, told
//! from a two-finger scroll by [`lumen_input::Pinch`]) zoom the picture about the fingers, and moving them
//! together while pinching pans it; nothing of a pinch reaches the Host. Taps and scrolls still do. The Fit
//! picture action goes back to the fit. Touch passthrough leaves pinches to the Host. Zoomed in, Trackpad
//! mode keeps the Host's pointer on screen: the zoom pans after it past an edge, and a pointer a pinch left off
//! screen comes back on the next move. While the soft keyboard is up all this holds at the fit too, for the part
//! of the picture above the Keyboard toolbar.
//!
//! The Host never says where its pointer is, so Trackpad mode puts it where lumen thinks it is: once when the
//! Stream shows ([`TouchTrackpad::place_pointer`]), and with every move an absolute position instead of a relative
//! move, which the Host would scale by its own desktop's size and pointer speed. The Host holds its pointer to its
//! desktop, so lumen keeps it out of the black bars around one of another shape ([`TouchTrackpad::see_frame`]).
//!
//! Soft keyboard: while it is up, the picture is slid, at the same size, into the window above the Keyboard
//! toolbar ([`TouchTrackpad::set_keyboard`]), with the Host's pointer in the middle as far as the picture's edges
//! allow. The Host is told nothing of it, and hiding the keyboard brings the earlier view back.
//!
//! Time stamps are milliseconds since the trackpad was made, so tests can drive it with their own clock.

use std::time::{Duration, Instant};

use lumen_decode::CpuFrame;
use lumen_input::{
    Action, DirectConfig, DirectTouch, GestureMap, HostTouch, HostTouchPhase, MouseButton,
    TouchEvent, TouchPassthrough, TouchPhase, Trackpad, TrackpadConfig, TrackpadOutput,
};
use lumen_proto::input::{self as proto_input, InputPacket, MouseButton as HostButton};
use lumen_input::{Pinch, PinchConfig};
use lumen_render::{Crop, Placement, Rotation, Slide, Zoom};

use crate::black_bars::BlackBars;
use crate::more_settings::TouchChoice;
use crate::portrait;

/// Wheel units per point of finger travel when scrolling: about 40 points per notch, as browsers scroll.
const WHEEL_PER_POINT: f64 = 3.0;

/// The log target of the touch debug lines (`LUMEN_LOG=debug`): one per touch update (phase, finger id,
/// position in window pixels, time_ms) and one per tick (time_ms), so a log shows how far apart the shell
/// stamped a finger's Started and Moved. Positions and times only, nothing secret.
pub const TOUCH_LOG_TARGET: &str = "touch";

/// What one touch update asks for.
#[derive(Debug, Default, PartialEq)]
pub struct TouchResult {
    /// Packets for the Host, in order.
    pub packets: Vec<InputPacket>,
    /// Local actions from gestures (end the Stream, show the stats, …).
    pub actions: Vec<Action>,
    /// A gesture asked to show the soft keyboard, or hide it when it is up.
    pub toggle_keyboard: bool,
    /// A swipe in from the left edge asked to open the edge menu.
    pub open_edge_menu: bool,
    /// A pinch zoomed or panned the picture: draw it with [`TouchTrackpad::zoom`].
    pub zoomed: bool,
}

/// How far (points) two fingers must spread apart or close in before they pinch to zoom instead of scroll.
pub const PINCH_SLOP_POINTS: f64 = 30.0;

fn pinch_config(scale: f64) -> PinchConfig {
    PinchConfig {
        slop_px: PINCH_SLOP_POINTS * scale,
    }
}

/// How wide the left edge is where a swipe can start, in points.
pub const EDGE_POINTS: f64 = 20.0;
/// How far right a finger from the edge must go to open the edge menu, in points.
pub const EDGE_OPEN_POINTS: f64 = 40.0;
/// How far a finger from the edge may go up, down or left before it is a plain trackpad touch, in points.
pub const EDGE_SLOP_POINTS: f64 = 24.0;
/// How long a finger from the edge is held back from the Host before it counts as a plain trackpad touch.
pub const EDGE_WAIT_MS: u64 = 300;

/// What [`EdgeSwipe`] did with one touch update.
#[derive(Debug, Clone, PartialEq)]
pub enum EdgeStep {
    /// Not an edge swipe: give the update to the trackpad.
    Pass(TouchEvent),
    /// Held back while it may still become an edge swipe, or the rest of a swipe that opened the menu.
    Held,
    /// The finger swiped in from the left edge: open the edge menu.
    Open,
    /// It was not an edge swipe after all: give the trackpad these updates, held back until now, in order.
    Release(Vec<TouchEvent>),
}

/// Tells a swipe in from the left edge from trackpad touches. A first finger that comes down within
/// [`EDGE_POINTS`] of the left edge is held back from the trackpad: moving [`EDGE_OPEN_POINTS`] right (more
/// sideways than up or down) opens the edge menu, and the rest of that finger's updates are dropped. Lifting
/// it, moving it another way, a second finger, or [`EDGE_WAIT_MS`] passing hands everything held back to the
/// trackpad, so a tap or a drag that starts at the edge still reaches the Host. Positions are physical pixels,
/// as winit gives them, turned into points with the scale.
#[derive(Debug, Default)]
pub struct EdgeSwipe {
    /// The finger held back and its updates so far, the first being its start.
    pending: Vec<TouchEvent>,
    /// The finger that opened the menu, whose updates are dropped until it lifts.
    swallowed: Option<u64>,
}

impl EdgeSwipe {
    pub fn new() -> Self {
        Self::default()
    }

    /// True while a finger is held back.
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// When a held-back finger turns into a plain trackpad touch if nothing else happens (ms).
    pub fn deadline_ms(&self) -> Option<u64> {
        self.pending.first().map(|e| e.time_ms + EDGE_WAIT_MS)
    }

    /// One touch update. `others_down` is how many other fingers the trackpad has down; `scale` is physical
    /// pixels per point.
    pub fn touch(&mut self, ev: TouchEvent, others_down: usize, scale: f64) -> EdgeStep {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        if self.swallowed == Some(ev.id) {
            if matches!(ev.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                self.swallowed = None;
            }
            return EdgeStep::Held;
        }
        let Some(start) = self.pending.first().copied() else {
            if ev.phase == TouchPhase::Started
                && others_down == 0
                && self.swallowed.is_none()
                && ev.x / scale < EDGE_POINTS
            {
                self.pending.push(ev);
                return EdgeStep::Held;
            }
            return EdgeStep::Pass(ev);
        };
        if ev.id != start.id {
            // Another finger: a two-finger gesture, not an edge swipe.
            self.pending.push(ev);
            return EdgeStep::Release(std::mem::take(&mut self.pending));
        }
        match ev.phase {
            TouchPhase::Started => {
                // The same id starting again: the old one was lost; start over with this one.
                self.pending.clear();
                self.touch(ev, others_down, scale)
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.pending.push(ev);
                EdgeStep::Release(std::mem::take(&mut self.pending))
            }
            TouchPhase::Moved => {
                let dx = (ev.x - start.x) / scale;
                let dy = (ev.y - start.y) / scale;
                if dx >= EDGE_OPEN_POINTS && dx >= 2.0 * dy.abs() {
                    self.pending.clear();
                    self.swallowed = Some(ev.id);
                    return EdgeStep::Open;
                }
                self.pending.push(ev);
                let away = dy.abs() > EDGE_SLOP_POINTS || -dx > EDGE_SLOP_POINTS;
                if away || ev.time_ms >= start.time_ms + EDGE_WAIT_MS {
                    EdgeStep::Release(std::mem::take(&mut self.pending))
                } else {
                    EdgeStep::Held
                }
            }
        }
    }

    /// The clock moved to `time_ms` with no touch update: a finger held still at the edge past
    /// [`EDGE_WAIT_MS`] goes to the trackpad (it may be a long press), with what was held back.
    pub fn tick(&mut self, time_ms: u64) -> Vec<TouchEvent> {
        match self.deadline_ms() {
            Some(at) if time_ms >= at => std::mem::take(&mut self.pending),
            _ => Vec::new(),
        }
    }

    /// Forget every finger (the Stream lost the focus or ended).
    pub fn reset(&mut self) {
        self.pending.clear();
        self.swallowed = None;
    }
}

/// Where the Stream's picture is in the window, in physical pixels, and how it is turned: what Direct touch
/// and Touch passthrough need to put a finger on the Host's screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamView {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: Rotation,
    /// The part of the picture shown in the rectangle; all of it unless zoomed in.
    pub crop: Crop,
}

impl StreamView {
    /// A picture of `width x height` at `(x, y)`, not turned or zoomed.
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
            rotation: Rotation::None,
            crop: Crop::FULL,
        }
    }

    /// Where `point` (window pixels) is on the picture, in the Stream's own axes, and the picture's size in
    /// those axes (as large as it is drawn, zoom included). A point off the shown picture is moved to its
    /// nearest edge.
    pub fn map(&self, point: (f64, f64)) -> ((f64, f64), (f64, f64)) {
        let (w, h) = (self.width.max(1.0), self.height.max(1.0));
        let x = (point.0 - self.x).clamp(0.0, w - 1.0);
        let y = (point.1 - self.y).clamp(0.0, h - 1.0);
        let crop_w = f64::from(self.crop.width).max(1e-6);
        let crop_h = f64::from(self.crop.height).max(1e-6);
        // The whole picture as large as it is drawn, and the point on it.
        let (full_w, full_h) = (w / crop_w, h / crop_h);
        let x = f64::from(self.crop.x) * full_w + x;
        let y = f64::from(self.crop.y) * full_h + y;
        portrait::unrotate((x, y), (full_w, full_h), self.rotation)
    }

    /// Where `point` (window pixels) is on the picture as it shows in the window, turned or not, as fractions of
    /// its width and height. A point off the shown picture is moved to its nearest edge.
    fn fraction(&self, point: (f64, f64)) -> (f64, f64) {
        let axis = |at: f64, start: f64, size: f64, crop: f32, shown: f32| {
            let part = ((at - start) / size.max(1.0)).clamp(0.0, 1.0);
            f64::from(crop) + part * f64::from(shown)
        };
        (
            axis(point.0, self.x, self.width, self.crop.x, self.crop.width),
            axis(point.1, self.y, self.height, self.crop.y, self.crop.height),
        )
    }
}

impl From<Placement> for StreamView {
    fn from(p: Placement) -> Self {
        Self {
            x: f64::from(p.x),
            y: f64::from(p.y),
            width: f64::from(p.width),
            height: f64::from(p.height),
            rotation: p.rotation,
            crop: p.crop,
        }
    }
}

/// The Touch mode to use for the Touch setting `choice` on a Host that takes pen and touch packets
/// (`pen_touch`) or not: Touch passthrough needs them, and is Direct touch without them.
pub fn touch_choice_for_host(choice: TouchChoice, pen_touch: bool) -> TouchChoice {
    match choice {
        TouchChoice::Passthrough if !pen_touch => TouchChoice::Direct,
        other => other,
    }
}

/// The recogniser for the Touch mode in use.
enum Recogniser {
    Trackpad(Trackpad),
    Direct(DirectTouch),
    Passthrough(TouchPassthrough),
}

impl Recogniser {
    fn touch(&mut self, ev: TouchEvent) -> (Vec<TrackpadOutput>, Option<HostTouch>) {
        match self {
            Recogniser::Trackpad(p) => (p.touch(ev), None),
            Recogniser::Direct(d) => (d.touch(ev), None),
            Recogniser::Passthrough(p) => (Vec::new(), p.touch(ev)),
        }
    }

    fn tick(&mut self, time_ms: u64) -> Vec<TrackpadOutput> {
        match self {
            Recogniser::Trackpad(p) => p.tick(time_ms),
            Recogniser::Direct(d) => d.tick(time_ms),
            Recogniser::Passthrough(_) => Vec::new(),
        }
    }

    fn dragging(&self) -> bool {
        match self {
            Recogniser::Trackpad(p) => p.dragging(),
            Recogniser::Direct(d) => d.dragging(),
            Recogniser::Passthrough(_) => false,
        }
    }

    /// The same recogniser with no finger down.
    fn fresh(&self, map: &GestureMap) -> Self {
        match self {
            Recogniser::Trackpad(p) => {
                Recogniser::Trackpad(Trackpad::new(*p.config(), map.clone()))
            }
            Recogniser::Direct(d) => Recogniser::Direct(DirectTouch::new(*d.config(), map.clone())),
            Recogniser::Passthrough(_) => Recogniser::Passthrough(TouchPassthrough::new()),
        }
    }
}

/// One Stream's touch handling, in its Touch mode (Trackpad mode unless made with [`Self::for_choice`]).
pub struct TouchTrackpad {
    pad: Recogniser,
    /// The gesture map, kept to make the recogniser again after [`Self::release`].
    gestures: GestureMap,
    /// Where the picture is in the window, for Direct touch and Touch passthrough.
    view: Option<StreamView>,
    origin: Instant,
    /// Physical pixels per point, to scroll by points.
    scale: f64,
    /// Fingers down now.
    down: usize,
    /// When the first finger of the current touch went down (ms), while one is down.
    session_start: Option<u64>,
    /// Scroll not yet sent, in wheel units (vertical, horizontal).
    scroll_rest: (f64, f64),
    /// Tells a swipe in from the left edge (the edge menu) from touches for the Host.
    edge: EdgeSwipe,
    /// Fingers that came down before the picture was known (Direct touch and Touch passthrough): nothing of
    /// them reaches the Host, so no click or touch lands on a spot nobody chose.
    unplaced: Vec<u64>,
    /// Two fingers pinching zoom and pan the picture (Trackpad mode and Direct touch; Touch passthrough gives
    /// every finger to the Host, pinches too).
    pinch: Pinch,
    /// Updates of two fingers held back while the pinch recogniser decides between a pinch and a scroll.
    undecided: Vec<TouchEvent>,
    /// Picture zoom over the fit.
    zoom: Zoom,
    /// The picture slid above the soft keyboard, over the zoom.
    slide: Slide,
    /// How high the soft keyboard is once it is wholly up, for how far a hiding one has gone.
    keyboard_full: f32,
    /// The window's size the slide was worked out for: in another one (a rotation) the pointer is looked up again.
    keyboard_window: (u32, u32),
    /// The picture's fit in the window and the window's size, once known: what [`Self::zoom`] is over.
    fit: Option<(Placement, (u32, u32))>,
    /// The Stream's size in Host pixels (its own axes), once known: how far a relative move takes the
    /// Host's pointer across the picture.
    stream_size: Option<(u32, u32)>,
    /// Where the Host's pointer is thought to be, as fractions of the drawn picture's width and height (window
    /// axes); `None` until lumen first puts it somewhere. Held to the Host's desktop, as the Host holds it.
    cursor: Option<(f64, f64)>,
    /// How far past [`Self::cursor`] the moves asked the Host's pointer to go, into what looks like a black bar. The
    /// Host holds a pointer out of a real bar, so a move back starts at the desktop's edge. In a dark edge of the
    /// desktop the pointer goes on, and shows that it is no bar.
    past: (f64, f64),
    /// The black bars around the Host's desktop in the Stream (Trackpad mode).
    bars: BlackBars,
    /// The Stream's size when [`Self::place_pointer`] last put the pointer somewhere.
    placed: Option<(u32, u32)>,
    /// How the picture was turned when [`Self::cursor`] was last put in its window axes.
    cursor_turn: Rotation,
}

/// How close (a fraction of the shown part's width or height) the pointer may come to an edge of the shown
/// part of a zoomed picture before the zoom follows it in Trackpad mode.
pub const FOLLOW_MARGIN: f64 = 0.05;

impl TouchTrackpad {
    /// A trackpad with the default thresholds and this gesture map, for a window at `scale` pixels per point.
    pub fn new(map: GestureMap, scale: f64) -> Self {
        Self::with_config(TrackpadConfig::default(), map, scale)
    }

    pub fn with_config(config: TrackpadConfig, map: GestureMap, scale: f64) -> Self {
        Self::with_recogniser(
            Recogniser::Trackpad(Trackpad::new(config, map.clone())),
            map,
            scale,
        )
    }

    /// Touch handling in the Touch mode `choice`, with the default thresholds.
    pub fn for_choice(choice: TouchChoice, map: GestureMap, scale: f64) -> Self {
        let pad = match choice {
            TouchChoice::Trackpad => {
                Recogniser::Trackpad(Trackpad::new(TrackpadConfig::default(), map.clone()))
            }
            TouchChoice::Direct => {
                Recogniser::Direct(DirectTouch::new(DirectConfig::default(), map.clone()))
            }
            TouchChoice::Passthrough => Recogniser::Passthrough(TouchPassthrough::new()),
        };
        Self::with_recogniser(pad, map, scale)
    }

    /// Follows what the Host takes, once its Stream is set up: a Host without pen and touch support (an older
    /// Sunshine) would drop touch packets, so Touch passthrough falls back to Direct touch there. Other
    /// Touch modes stay. Returns the packets that let go of what the old mode held.
    pub fn host_takes_touch(&mut self, pen_touch: bool) -> Vec<InputPacket> {
        let choice = touch_choice_for_host(self.choice(), pen_touch);
        if choice == self.choice() {
            return Vec::new();
        }
        tracing::info!(
            "the Host takes no touch packets: Touch passthrough falls back to Direct touch"
        );
        let packets = self.release();
        self.pad = Recogniser::Direct(DirectTouch::new(
            DirectConfig::default(),
            self.gestures.clone(),
        ));
        packets
    }

    /// The Touch mode in use.
    pub fn choice(&self) -> TouchChoice {
        match self.pad {
            Recogniser::Trackpad(_) => TouchChoice::Trackpad,
            Recogniser::Direct(_) => TouchChoice::Direct,
            Recogniser::Passthrough(_) => TouchChoice::Passthrough,
        }
    }

    /// Where the picture is in the window now (it moves when the window or the Stream changes size). `None`
    /// before the first frame: Direct touch and Touch passthrough then send no positions.
    pub fn set_view(&mut self, view: Option<StreamView>) {
        self.view = view;
    }

    fn with_recogniser(pad: Recogniser, map: GestureMap, scale: f64) -> Self {
        Self {
            pad,
            gestures: map,
            view: None,
            origin: Instant::now(),
            scale: if scale > 0.0 { scale } else { 1.0 },
            down: 0,
            session_start: None,
            scroll_rest: (0.0, 0.0),
            edge: EdgeSwipe::new(),
            unplaced: Vec::new(),
            pinch: Pinch::new(pinch_config(if scale > 0.0 { scale } else { 1.0 })),
            undecided: Vec::new(),
            zoom: Zoom::FIT,
            slide: Slide::NONE,
            keyboard_full: 0.0,
            keyboard_window: (0, 0),
            fit: None,
            stream_size: None,
            cursor: None,
            past: (0.0, 0.0),
            bars: BlackBars::default(),
            placed: None,
            cursor_turn: Rotation::None,
        }
    }

    /// The Stream's size in Host pixels (`None` before the first frame): with it, a zoomed picture follows
    /// the pointer in Trackpad mode. Another size (turning the phone starts the Stream again at one) leaves the
    /// pointer at the same part of the Host's desktop, once [`Self::see_frame`] saw a picture of that size.
    pub fn set_stream_size(&mut self, size: Option<(u32, u32)>) {
        self.stream_size = size.filter(|s| s.0 > 0 && s.1 > 0);
    }

    /// Where the Host's pointer is thought to be, as fractions of the drawn picture: in Trackpad mode once
    /// [`Self::place_pointer`] or a move put it there, in Direct touch once a finger did.
    pub fn cursor(&self) -> Option<(f64, f64)> {
        self.cursor
    }

    /// Looks for the Host's black bars in a picture of the Stream (Trackpad mode), to keep the pointer out of them.
    pub fn see_frame(&mut self, frame: &CpuFrame) {
        if !matches!(self.pad, Recogniser::Trackpad(_)) {
            return;
        }
        let before = self.bars;
        self.bars.see(frame);
        if before.size() != (0, 0) && before.size() != self.bars.size() {
            self.stay_on_desktop(before.share());
        }
        if let Some(at) = self.cursor {
            self.put_cursor((at.0 + self.past.0, at.1 + self.past.1));
        }
    }

    /// The Stream came back at another size, where the desktop may have other black bars than `before` (as
    /// [`BlackBars::share`] tells them): the pointer stays at its place on the desktop, so the Host's does not move.
    /// The part of a zoomed or slid picture that shows moves with it, so it is in view after if it was before.
    fn stay_on_desktop(&mut self, before: (f64, f64)) {
        let (old, new) = (self.in_window_axes(before), self.in_window_axes(self.bars.share()));
        let axis = |at: f64, old: f64, new: f64| {
            let desktop = 1.0 - 2.0 * old;
            if desktop > 0.0 { new + (at - old) / desktop * (1.0 - 2.0 * new) } else { at }
        };
        self.past = (0.0, 0.0);
        let Some(from) = self.cursor else {
            return;
        };
        let to = (axis(from.0, old.0, new.0), axis(from.1, old.1, new.1));
        self.cursor = Some(to);
        let along = |at: (f64, f64)| (at.0 + to.0 - from.0, at.1 + to.1 - from.1);
        self.zoom = Zoom::new(self.zoom.factor(), along(self.zoom.centre()));
        self.slide.centre = along(self.slide.centre);
    }

    /// The black bars' shares of the Stream (left and right, top and bottom), as the picture is turned.
    fn in_window_axes(&self, (x, y): (f64, f64)) -> (f64, f64) {
        if self.cursor_turn.is_quarter() { (y, x) } else { (x, y) }
    }

    /// The Host was asked to put its pointer at `aim`: it is there, or at the desktop's edge.
    fn put_cursor(&mut self, aim: (f64, f64)) {
        let at = self.on_desktop(aim);
        self.past = (aim.0 - at.0, aim.1 - at.1);
        self.cursor = Some(at);
    }

    /// The point of the drawn picture nearest to `at` (fractions, window axes) that is on the Host's desktop.
    fn on_desktop(&self, at: (f64, f64)) -> (f64, f64) {
        let (bar_x, bar_y) = self.in_window_axes(self.bars.share());
        (at.0.clamp(bar_x, 1.0 - bar_x), at.1.clamp(bar_y, 1.0 - bar_y))
    }

    /// Trackpad mode, once the Stream shows: the packet that puts the Host's pointer in the middle of what is
    /// shown, as lumen cannot know where it was. Again when the Stream comes back at another size, where the
    /// pointer stays at its place on the Host's desktop. `None` when there is nothing to do; call it as often as you like,
    /// after [`Self::set_picture`] and [`Self::set_stream_size`].
    pub fn place_pointer(&mut self) -> Option<InputPacket> {
        if self.stream_size.is_none() || self.placed == self.stream_size {
            return None;
        }
        if self.cursor.is_none() {
            // A move by nothing starts in the middle.
            self.follow_cursor(0, 0);
        }
        let (x, y, w, h) = self.cursor_position(self.cursor?)?;
        self.placed = self.stream_size;
        Some(proto_input::mouse_position_packet(x, y, w, h))
    }

    /// Trackpad mode moved the Host's pointer by `(dx, dy)` Host pixels: follow it, and when it goes past the
    /// edge of the shown part of a picture that is zoomed or slid above the soft keyboard,
    /// pan the picture by as much as it went past, so it stays in view (as macOS zoom does). The pan is never more than this move went that way, so the picture glides with the
    /// pointer and never jumps. A pointer a pinch left off the shown part is first brought back to its
    /// nearest edge, so it is on screen again from the next move. True when it panned.
    fn follow_cursor(&mut self, dx: i32, dy: i32) -> bool {
        if !matches!(self.pad, Recogniser::Trackpad(_)) {
            return false;
        }
        let (Some((fit, window)), Some((sw, sh))) = (self.fit, self.stream_size) else {
            return false;
        };
        if fit.width == 0 || fit.height == 0 {
            return false;
        }
        self.move_cursor(fit, window, (sw, sh), dx, dy)
    }

    /// The absolute pointer position that puts the Host's pointer at `(u, v)` of the drawn picture (Trackpad
    /// mode), as (x, y, width, height) on the Stream, in its own axes, on a reference size as large as the picture
    /// is drawn, or as the Stream when that is larger. Sent instead of a relative move, it puts the Host's pointer
    /// where lumen thinks it is, whatever the Host's desktop size and pointer speed do to relative moves. `None`
    /// outside Trackpad mode, or before the Stream's size is known: then moves stay relative.
    fn cursor_position(&self, (u, v): (f64, f64)) -> Option<(i16, i16, i16, i16)> {
        if !matches!(self.pad, Recogniser::Trackpad(_)) {
            return None;
        }
        let (sw, sh) = self.stream_size?;
        let (fit, window) = self.fit?;
        if fit.width == 0 || fit.height == 0 {
            return None;
        }
        let (_, _, w, h) = self.zoom.rect(&fit, window);
        // The pointer in the Stream's own axes, as fractions of it (the turn [`Self::move_cursor`] makes,
        // undone).
        let ((s, t), (rw, rh)) = match fit.rotation {
            Rotation::None => ((u, v), (w, h)),
            Rotation::Cw90 => ((v, 1.0 - u), (h, w)),
            Rotation::Half => ((1.0 - u, 1.0 - v), (w, h)),
            Rotation::Ccw90 => ((1.0 - v, u), (h, w)),
        };
        // Drawn smaller than the Stream, the picture's own pixels are too coarse to reach every spot of it.
        let (rw, rh) = if rw < f64::from(sw) { (f64::from(sw), f64::from(sh)) } else { (rw, rh) };
        let size = |v: f64| v.round().clamp(1.0, f64::from(i16::MAX));
        let (rw, rh) = (size(rw), size(rh));
        let at = |f: f64, r: f64| (f * r).round().clamp(0.0, r - 1.0) as i16;
        Some((at(s, rw), at(t, rh), rw as i16, rh as i16))
    }

    /// [`Self::follow_cursor`] once the picture and the Stream's size are known.
    fn move_cursor(
        &mut self,
        fit: Placement,
        window: (u32, u32),
        (sw, sh): (u32, u32),
        dx: i32,
        dy: i32,
    ) -> bool {
        // Slid above the soft keyboard, the shown part ends at the Keyboard toolbar. While the picture still
        // slides, this goes by where it is going, so the pointer ends up in that part and does not jump.
        let slid = !self.slide.is_none();
        let (x, y, w, h) = self.wholly_slid().rect(self.zoom, &fit, window);
        let rows = if slid { self.slide.rows(&fit, window) } else { fit.clear_rows(window) };
        let columns = fit.clear_columns(window);
        // The picture stands still at the fit, unless it is slid.
        let moves = !self.zoom.is_fit() || slid;
        // The shown part of the picture, in window pixels: what is under Android's bars is not.
        let (left, right) = (x.max(columns.0), (x + w).min(columns.1));
        let (top, bottom) = (y.max(rows.0), (y + h).min(rows.1));
        let mut before = self.cursor.unwrap_or_else(|| {
            // Nothing known yet: start in the middle of what is shown.
            (((left + right) / 2.0 - x) / w, ((top + bottom) / 2.0 - y) / h)
        });
        if moves {
            // A pinch may have panned the pointer off the shown part: bring it back to the nearest edge, so
            // it never stays off screen (then the Host's pointer is put where this says).
            before = (
                before.0.clamp((left - x) / w, (right - x) / w),
                before.1.clamp((top - y) / h, (bottom - y) / h),
            );
        }
        // The move in the Stream's axes, as fractions of the Stream, turned into the picture's window axes.
        let (a, b) = (f64::from(dx) / f64::from(sw), f64::from(dy) / f64::from(sh));
        let (du, dv) = match fit.rotation {
            Rotation::None => (a, b),
            Rotation::Cw90 => (-b, a),
            Rotation::Half => (-a, -b),
            Rotation::Ccw90 => (b, -a),
        };
        // Pushed on past the desktop's edge, it goes on from there; pulled back, from the edge.
        let axis = |from: f64, past: f64, by: f64| {
            (if past * by >= 0.0 { from + past + by } else { from + by }).clamp(0.0, 1.0)
        };
        self.put_cursor((axis(before.0, self.past.0, du), axis(before.1, self.past.1, dv)));
        let after = self.cursor.unwrap_or(before);
        if !moves {
            return false;
        }
        // How far to move the picture along one axis: the pointer's overshoot past the margin, no more than
        // this move went that way.
        let axis = |start: f64, size: f64, lo: f64, hi: f64, from: f64, to: f64| -> f64 {
            let margin = (hi - lo) * FOLLOW_MARGIN;
            let (p0, p1) = (start + from * size, start + to * size);
            let moved = p1 - p0;
            if p1 > hi - margin && moved > 0.0 {
                -(p1 - (hi - margin)).min(moved)
            } else if p1 < lo + margin && moved < 0.0 {
                (lo + margin - p1).min(-moved)
            } else {
                0.0
            }
        };
        let pan = (
            axis(x, w, left, right, before.0, after.0),
            axis(y, h, top, bottom, before.1, after.1),
        );
        if pan == (0.0, 0.0) {
            return false;
        }
        let zoom = self.zoom.pan(&fit, window, pan);
        self.move_picture(fit, window, zoom, (0.0, 0.0), pan)
    }

    /// Where the picture is fitted in a `window` (width, height) with no zoom, as the presenter places it
    /// (`None` before the first frame). Pinch to zoom works from it, and Direct touch and Touch passthrough
    /// put fingers on the picture as it is zoomed. Replaces [`Self::set_view`].
    pub fn set_picture(&mut self, fit: Option<Placement>, window: (u32, u32)) {
        self.fit = fit.map(|f| (f, window));
        if let Some((fit, window)) = self.fit {
            if fit.rotation != self.cursor_turn {
                // The picture is turned another way (Portrait mode): the pointer stays at its place in the Stream.
                self.cursor = self
                    .cursor
                    .map(|at| from_stream_axes(fit.rotation, to_stream_axes(self.cursor_turn, at)));
                self.past = (0.0, 0.0);
                self.cursor_turn = fit.rotation;
            }
            self.view = Some(StreamView::from(self.slide.apply(self.zoom, fit, window)));
        } else {
            self.view = None;
        }
    }

    /// The picture zoom to draw with.
    pub fn zoom(&self) -> Zoom {
        self.zoom
    }

    /// Show the whole picture fitted again (the Fit picture action).
    pub fn fit_picture(&mut self) {
        self.zoom = Zoom::FIT;
        if let Some((fit, window)) = self.fit {
            self.view = Some(StreamView::from(self.slide.apply(self.zoom, fit, window)));
        }
    }

    /// The soft keyboard is `height` high now, on its way to `goes_to` (the same unit), and leaves the top
    /// `area` pixels of the window free above the Keyboard toolbar. The picture slides along with it, from its
    /// place in the full window until the Host's pointer is in the middle of that area, as far as the
    /// picture's edges allow; where the pointer is not known, the middle of what was shown goes there. The
    /// pointer is looked up when the keyboard comes up and when the window turns, so the picture does not run
    /// after it. Height 0 (hidden,
    /// floating, or a hardware keyboard) is the earlier view, or the one a zoom or pan made meanwhile left
    /// ([`Self::move_picture`]). Call it after [`Self::set_picture`].
    pub fn set_keyboard(&mut self, height: f32, goes_to: f32, area: u32) {
        let Some((fit, window)) = self.fit.filter(|(f, _)| f.width > 0 && f.height > 0) else {
            self.slide = Slide::NONE;
            return;
        };
        let mut slide = Slide::NONE;
        if height > 0.0 {
            let before = self.slide.share;
            // Up only goes further up and down only further down, so a keyboard that turns round halfway, or
            // changes its height, never makes the picture jump.
            let share = if goes_to > 0.0 {
                self.keyboard_full = goes_to;
                f64::from(height / goes_to).max(before)
            } else {
                f64::from(height / self.keyboard_full.max(height)).min(before)
            };
            let centre = if self.slide.is_none() {
                self.cursor.unwrap_or_else(|| {
                    let (x, y, w, h) = self.zoom.rect(&fit, window);
                    let (ww, wh) = (f64::from(window.0), f64::from(window.1));
                    ((ww / 2.0 - x) / w, (wh / 2.0 - y) / h)
                })
            } else if window != self.keyboard_window {
                self.cursor.unwrap_or(self.slide.centre)
            } else {
                self.slide.centre
            };
            slide = Slide {
                area,
                centre,
                share: share.min(1.0),
            };
            if !self.slide.is_none() && window == self.keyboard_window && area < self.slide.area {
                slide = self.pointer_held(fit, window, slide);
            }
            self.keyboard_window = window;
        }
        self.show(fit, window, self.zoom, slide);
    }

    /// The slide as it is once the keyboard is wholly up; none without a keyboard.
    fn wholly_slid(&self) -> Slide {
        if self.slide.is_none() {
            return self.slide;
        }
        Slide { share: 1.0, ..self.slide }
    }

    /// `slide`, whose area is smaller than the one now (the keyboard still comes up, or the More keys panel
    /// opened), moved so that a pointer that was in the area stays in it. One a pinch left outside stays there.
    fn pointer_held(&self, fit: Placement, window: (u32, u32), slide: Slide) -> Slide {
        let Some((u, v)) = self.cursor else {
            return slide;
        };
        let (_, y, _, h) = self.wholly_slid().rect(self.zoom, &fit, window);
        // A pixel of play: at the picture's own edge the sum may come out a hair past the area.
        let (top, end) = self.slide.rows(&fit, window);
        if !(top - 1.0..=end + 1.0).contains(&(y + v * h)) {
            return slide;
        }
        let up = Slide { share: 1.0, ..slide };
        let (x, y, w, h) = up.rect(self.zoom, &fit, window);
        let ((top, end), at) = (slide.rows(&fit, window), y + v * h);
        let margin = (end - top) * FOLLOW_MARGIN;
        let held = at.clamp(top + margin, end - margin);
        if held == at {
            return slide;
        }
        slide.anchored(&fit, (w, h), window, (u, v), (x + u * w, held))
    }

    /// How the picture is slid above the soft keyboard, to draw with.
    pub fn slide(&self) -> Slide {
        self.slide
    }

    /// Shows the picture zoomed to `zoom` and moved so that what is at `from` (window pixels) goes to `to`; true
    /// when that is another view. With the picture slid above the soft keyboard, the zoom becomes the view as it
    /// is drawn there, held to the full window's edges, so hiding the keyboard keeps it.
    fn move_picture(
        &mut self,
        fit: Placement,
        window: (u32, u32),
        zoom: Zoom,
        from: (f64, f64),
        to: (f64, f64),
    ) -> bool {
        let slide = self.slid_along(fit, window, zoom, from, to);
        let mut kept = zoom;
        // While it still slides, taking the drawn view over would make the picture jump.
        if slide.share >= 1.0 && !zoom.is_fit() {
            let (x, y, w, h) = slide.rect(zoom, &fit, window);
            let middle = (f64::from(window.0) / 2.0, f64::from(window.1) / 2.0);
            kept = Zoom::new(zoom.factor(), ((middle.0 - x) / w, (middle.1 - y) / h));
        }
        self.show(fit, window, kept, slide)
    }

    /// The slide once the drawn picture is zoomed to `zoom` and moved so that what is at `from` (window pixels)
    /// goes to `to`.
    fn slid_along(
        &self,
        fit: Placement,
        window: (u32, u32),
        zoom: Zoom,
        from: (f64, f64),
        to: (f64, f64),
    ) -> Slide {
        if self.slide.is_none() {
            return self.slide;
        }
        // Worked out as if the keyboard were wholly up, so a move while it still slides is no jump.
        let (x, y, w, h) = self.wholly_slid().rect(self.zoom, &fit, window);
        let (_, _, new_w, new_h) = zoom.rect(&fit, window);
        let at = ((from.0 - x) / w, (from.1 - y) / h);
        self.slide.anchored(&fit, (new_w, new_h), window, at, to)
    }

    /// Shows the picture with this zoom and slide; true when that is another view.
    fn show(&mut self, fit: Placement, window: (u32, u32), zoom: Zoom, slide: Slide) -> bool {
        let changed = zoom != self.zoom || slide != self.slide;
        self.zoom = zoom;
        self.slide = slide;
        self.view = Some(StreamView::from(slide.apply(zoom, fit, window)));
        changed
    }

    /// Pinch to zoom is on: the picture's fit is known and the Touch mode reads gestures.
    fn pinch_allowed(&self) -> bool {
        self.fit.is_some() && !matches!(self.pad, Recogniser::Passthrough(_))
    }

    /// The window moved to a screen with another scale.
    pub fn set_scale(&mut self, scale: f64) {
        if scale > 0.0 {
            self.scale = scale;
            self.pinch.config = pinch_config(scale);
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
        tracing::debug!(
            target: TOUCH_LOG_TARGET,
            "touch phase={:?} id={} x={:.1} y={:.1} time_ms={}",
            phase,
            touch.id,
            touch.location.x,
            touch.location.y,
            time_ms
        );
        let ev = TouchEvent::new(touch.id, phase, touch.location.x, touch.location.y, time_ms);
        let events = match self.edge.touch(ev, self.down, self.scale) {
            EdgeStep::Pass(ev) => vec![ev],
            EdgeStep::Release(events) => events,
            EdgeStep::Held => Vec::new(),
            EdgeStep::Open => {
                return TouchResult {
                    open_edge_menu: true,
                    ..TouchResult::default()
                };
            }
        };
        self.feed(events)
    }

    /// Gives the trackpad these updates, counting the fingers down.
    fn feed(&mut self, events: Vec<TouchEvent>) -> TouchResult {
        let mut result = TouchResult::default();
        for ev in events {
            if self.unplaced.contains(&ev.id) {
                if matches!(ev.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    self.unplaced.retain(|&id| id != ev.id);
                }
                continue;
            }
            let needs_view = !matches!(self.pad, Recogniser::Trackpad(_));
            if ev.phase == TouchPhase::Started && needs_view && self.view.is_none() {
                self.unplaced.push(ev.id);
                continue;
            }
            match ev.phase {
                TouchPhase::Started => {
                    if self.down == 0 {
                        self.session_start = Some(ev.time_ms);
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
            if self.pinch_allowed() {
                let was_pinching = self.pinch.active();
                let step = self.pinch.touch(ev);
                if self.pinch.active() {
                    if !was_pinching {
                        // The touch is the pinch's from now on: what was held back is dropped, the Host
                        // lets go of whatever it began (a drag), and its recogniser forgets the fingers,
                        // so no tap or click follows.
                        self.undecided.clear();
                        result.packets.extend(self.drop_fingers());
                    }
                    if let (Some(m), Some((fit, window))) = (step, self.fit) {
                        let pan = (m.to.0 - m.from.0, m.to.1 - m.from.1);
                        let zoom = self
                            .zoom
                            .zoom_at(&fit, window, m.from, m.ratio)
                            .pan(&fit, window, pan);
                        result.zoomed |= self.move_picture(fit, window, zoom, m.from, m.to);
                    }
                    continue;
                }
                if self.pinch.deciding() {
                    // Two fingers that may yet pinch: nothing of them reaches the Host until that is known.
                    self.undecided.push(ev);
                    continue;
                }
            }
            let mut ready = std::mem::take(&mut self.undecided);
            ready.push(ev);
            for ev in ready {
                self.give_recogniser(ev, &mut result);
            }
        }
        result
    }

    /// Gives one update to the Touch mode's recogniser, adding what it sends to `result`.
    fn give_recogniser(&mut self, ev: TouchEvent, result: &mut TouchResult) {
        let (outputs, host_touch) = self.pad.touch(ev);
        let more = self.convert(outputs);
        result.packets.extend(more.packets);
        result.actions.extend(more.actions);
        result.toggle_keyboard ^= more.toggle_keyboard;
        result.zoomed |= more.zoomed;
        if let Some(t) = host_touch {
            result.packets.extend(self.host_touch_packet(t));
        }
    }

    /// The touch packet for a passed-through finger, on the picture. None before the view is known.
    fn host_touch_packet(&self, t: HostTouch) -> Option<InputPacket> {
        let ((x, y), (w, h)) = self.view?.map((t.x, t.y));
        let phase = match t.phase {
            HostTouchPhase::Down => proto_input::TouchPhase::Down,
            HostTouchPhase::Move => proto_input::TouchPhase::Move,
            HostTouchPhase::Up => proto_input::TouchPhase::Up,
            HostTouchPhase::Cancel => proto_input::TouchPhase::Cancel,
        };
        Some(proto_input::touch_packet(&proto_input::TouchEvent {
            phase,
            pointer_id: t.pointer_id,
            x: (x / w) as f32,
            y: (y / h) as f32,
            // winit gives no pressure or contact size the Host needs; it takes 0 as unknown.
            pressure_or_distance: 0.0,
            contact_area_major: 0.0,
            contact_area_minor: 0.0,
            rotation: proto_input::ROTATION_UNKNOWN,
        }))
    }

    /// Call when [`Self::deadline`] comes: a finger held still that long starts a drag.
    pub fn tick(&mut self, now: Instant) -> TouchResult {
        let t = self.now_ms(now);
        self.tick_at(t)
    }

    pub fn tick_at(&mut self, time_ms: u64) -> TouchResult {
        tracing::debug!(target: TOUCH_LOG_TARGET, "tick time_ms={}", time_ms);
        let held = self.edge.tick(time_ms);
        let mut result = self.feed(held);
        if !self.undecided.is_empty() || self.pinch.active() {
            // A second finger is held back (or pinching): the recogniser must not take the first for a
            // long press.
            return result;
        }
        let outputs = self.pad.tick(time_ms);
        let more = self.convert(outputs);
        result.packets.extend(more.packets);
        result.actions.extend(more.actions);
        result.toggle_keyboard ^= more.toggle_keyboard;
        result.zoomed |= more.zoomed;
        result
    }

    /// When to call [`Self::tick`] next: the moment a finger held at the left edge goes to the trackpad, or a
    /// still finger turns into a long press. None when no finger is down or that moment has passed.
    pub fn deadline(&self) -> Option<Instant> {
        if let Some(at) = self.edge.deadline_ms() {
            // Held back: the trackpad has no finger yet. Past due, tick now.
            let at = self.origin + Duration::from_millis(at);
            return Some(at.max(Instant::now()));
        }
        let start = self.session_start?;
        if self.down != 1 || self.pad.dragging() {
            return None;
        }
        let at_ms = match &self.pad {
            Recogniser::Trackpad(p) => start + p.config().long_press_ms,
            Recogniser::Direct(d) => d.long_press_at()?,
            Recogniser::Passthrough(_) => return None,
        };
        let at = self.origin + Duration::from_millis(at_ms);
        (at > Instant::now()).then_some(at)
    }

    /// The window lost the focus or the Stream ends: let go of a held drag, and forget the fingers.
    pub fn release(&mut self) -> Vec<InputPacket> {
        let packets = self.drop_fingers();
        self.edge.reset();
        self.unplaced.clear();
        self.pinch.reset();
        self.undecided.clear();
        self.down = 0;
        self.session_start = None;
        self.scroll_rest = (0.0, 0.0);
        packets
    }

    /// The packets that let go of what the recogniser has the Host hold (a drag, passed-through fingers), and
    /// a recogniser that has no finger down.
    fn drop_fingers(&mut self) -> Vec<InputPacket> {
        let mut packets = Vec::new();
        if self.pad.dragging() {
            packets.push(proto_input::mouse_button_packet(HostButton::Left, false));
        }
        if let Recogniser::Passthrough(p) = &mut self.pad
            && p.release()
        {
            // The Host lifts every finger it still has down.
            packets.push(proto_input::touch_packet(&proto_input::TouchEvent {
                phase: proto_input::TouchPhase::CancelAll,
                pointer_id: 0,
                x: 0.0,
                y: 0.0,
                pressure_or_distance: 0.0,
                contact_area_major: 0.0,
                contact_area_minor: 0.0,
                rotation: proto_input::ROTATION_UNKNOWN,
            }));
        }
        // A new recogniser forgets the fingers.
        self.pad = self.pad.fresh(&self.gestures);
        packets
    }

    fn convert(&mut self, outputs: Vec<TrackpadOutput>) -> TouchResult {
        let mut result = TouchResult::default();
        for output in outputs {
            match output {
                TrackpadOutput::MouseMove { dx, dy } => {
                    result.zoomed |= self.follow_cursor(dx, dy);
                    match self
                        .cursor
                        .and_then(|(u, v)| self.cursor_position((u + self.past.0, v + self.past.1)))
                    {
                        Some((x, y, w, h)) => result
                            .packets
                            .push(proto_input::mouse_position_packet(x, y, w, h)),
                        None => result
                            .packets
                            .extend(proto_input::mouse_motion_packets(dx, dy)),
                    }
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
                TrackpadOutput::PointerAt { x, y } => {
                    // No picture yet: nowhere to put the pointer.
                    if let Some(view) = self.view {
                        self.cursor = Some(view.fraction((x, y)));
                        let ((x, y), (w, h)) = view.map((x, y));
                        let to16 = |v: f64| v.clamp(0.0, f64::from(i16::MAX)) as i16;
                        result.packets.push(proto_input::mouse_position_packet(
                            to16(x),
                            to16(y),
                            to16(w),
                            to16(h),
                        ));
                    }
                }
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

/// A point of the drawn picture (fractions, window axes), turned by `rotation`, in the Stream's own axes.
fn to_stream_axes(rotation: Rotation, (u, v): (f64, f64)) -> (f64, f64) {
    match rotation {
        Rotation::None => (u, v),
        Rotation::Cw90 => (v, 1.0 - u),
        Rotation::Half => (1.0 - u, 1.0 - v),
        Rotation::Ccw90 => (1.0 - v, u),
    }
}

/// The reverse of [`to_stream_axes`].
fn from_stream_axes(rotation: Rotation, (s, t): (f64, f64)) -> (f64, f64) {
    match rotation {
        Rotation::None => (s, t),
        Rotation::Cw90 => (1.0 - t, s),
        Rotation::Half => (1.0 - s, 1.0 - t),
        Rotation::Ccw90 => (t, 1.0 - s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_render::ScalingMode;
    use winit::dpi::PhysicalPosition;
    use winit::event::{DeviceId, Touch, TouchPhase as WinitPhase};

    /// A landscape phone window, 1 pixel per point, showing a 1920x1080 Stream fitted (no turn).
    const WINDOW: (u32, u32) = (2556, 1179);
    const STREAM: (u32, u32) = (1920, 1080);

    fn finger(phase: WinitPhase, x: f64, y: f64) -> Touch {
        Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: PhysicalPosition::new(x, y),
            force: None,
            id: 1,
        }
    }

    /// Trackpad mode on that window, zoomed 2x about the window's centre.
    fn zoomed_pad() -> (TouchTrackpad, Placement) {
        let fit = Placement::compute(STREAM, WINDOW, ScalingMode::Linear, Rotation::None);
        let mut pad = TouchTrackpad::new(GestureMap::default(), 1.0);
        pad.set_picture(Some(fit), WINDOW);
        pad.set_stream_size(Some(STREAM));
        pad.zoom = Zoom::new(2.0, (0.5, 0.5));
        pad.view = Some(StreamView::from(pad.zoom.apply(fit, WINDOW)));
        (pad, fit)
    }

    /// One finger sliding right from x 200 in steps of 20 pixels, `steps` times, then lifting.
    fn slide_right(pad: &mut TouchTrackpad, steps: u32) -> bool {
        let mut zoomed = pad.touch_at(&finger(WinitPhase::Started, 200.0, 600.0), 0).zoomed;
        let mut x = 200.0;
        for step in 1..=steps {
            x += 20.0;
            let r = pad.touch_at(&finger(WinitPhase::Moved, x, 600.0), u64::from(step) * 8);
            zoomed |= r.zoomed;
        }
        let end = u64::from(steps) * 8 + 8;
        zoomed |= pad.touch_at(&finger(WinitPhase::Ended, x, 600.0), end).zoomed;
        zoomed
    }

    #[test]
    fn the_zoom_follows_the_pointer_past_the_shown_parts_right_edge() {
        let (mut pad, fit) = zoomed_pad();
        let crop_before = pad.zoom.apply(fit, WINDOW).crop;
        // Zoomed 2x about the centre, the shown part is the middle of the picture.
        let old_right = f64::from(crop_before.x + crop_before.width);
        assert!(crop_before.x > 0.0 && old_right < 1.0, "{crop_before:?}");
        // Far enough right to leave the shown part (25 x 20 finger pixels at 1.5 is 750 Host pixels, from
        // the middle to about 0.89 of the picture), but not to its end.
        let panned = slide_right(&mut pad, 25);
        assert!(panned, "the zoom should have followed the pointer");
        let crop = pad.zoom.apply(fit, WINDOW).crop;
        let cursor = pad.cursor().expect("the pointer was followed");
        assert!(
            cursor.0 > old_right,
            "the pointer went past the old shown part's right edge {old_right}: {cursor:?}"
        );
        assert!(crop.x > crop_before.x, "the crop moved right: {crop:?}");
        let (lo, hi) = (f64::from(crop.x), f64::from(crop.x + crop.width));
        assert!(
            lo < cursor.0 && cursor.0 < hi,
            "the pointer {cursor:?} is inside the shown part {lo}..{hi}"
        );
        // Up and down the pointer did not move, nor did the crop.
        assert_eq!(crop.y, crop_before.y);
    }

    #[test]
    fn the_zoom_glides_with_the_pointer_and_never_jumps() {
        let (mut pad, fit) = zoomed_pad();
        let mut last = pad.zoom.apply(fit, WINDOW).crop.x;
        pad.touch_at(&finger(WinitPhase::Started, 200.0, 600.0), 0);
        let mut x = 200.0;
        for step in 1..=60u64 {
            x += 20.0;
            pad.touch_at(&finger(WinitPhase::Moved, x, 600.0), step * 8);
            let now = pad.zoom.apply(fit, WINDOW).crop.x;
            // One move of at most a few dozen Host pixels pans by no more than that: a small step.
            assert!(now >= last && now - last < 0.03, "step {step}: {last} -> {now}");
            last = now;
        }
    }

    #[test]
    fn moving_inside_the_shown_part_leaves_the_zoom_alone() {
        let (mut pad, _) = zoomed_pad();
        let before = pad.zoom;
        assert!(!slide_right(&mut pad, 5));
        assert_eq!(pad.zoom, before);
    }

    #[test]
    fn direct_touch_does_not_follow() {
        let fit = Placement::compute(STREAM, WINDOW, ScalingMode::Linear, Rotation::None);
        let mut pad = TouchTrackpad::for_choice(TouchChoice::Direct, GestureMap::default(), 1.0);
        pad.set_picture(Some(fit), WINDOW);
        pad.set_stream_size(Some(STREAM));
        pad.zoom = Zoom::new(2.0, (0.5, 0.5));
        pad.view = Some(StreamView::from(pad.zoom.apply(fit, WINDOW)));
        let before = pad.zoom;
        slide_right(&mut pad, 60);
        assert_eq!(pad.zoom, before);
        // The pointer is where the finger put it (the Picture slide looks it up); the zoom leaves it be.
        assert!(pad.cursor().is_some());
    }

    #[test]
    fn the_zoomed_pointer_position_lands_where_the_turned_picture_shows_it() {
        // A wide Stream in an upright window, drawn turned each way and zoomed 3x.
        for rotation in [
            Rotation::None,
            Rotation::Cw90,
            Rotation::Half,
            Rotation::Ccw90,
        ] {
            let fit = Placement::compute(STREAM, (1000, 1600), ScalingMode::Linear, rotation);
            let mut pad = TouchTrackpad::new(GestureMap::default(), 1.0);
            pad.set_picture(Some(fit), (1000, 1600));
            pad.set_stream_size(Some(STREAM));
            pad.zoom = Zoom::new(3.0, (0.5, 0.5));
            let (x, y, w, h) = pad.cursor_position((0.45, 0.6)).expect("zoomed in Trackpad mode");
            // The same spot as the picture's own mapping of that window point gives.
            let (rx, ry, rw, rh) = pad.zoom.rect(&fit, (1000, 1600));
            let view = StreamView::from(pad.zoom.apply(fit, (1000, 1600)));
            let ((sx, sy), (fw, fh)) = view.map((rx + 0.45 * rw, ry + 0.6 * rh));
            let near = |a: i16, ra: i16, b: f64, rb: f64| {
                (f64::from(a) / f64::from(ra) - b / rb).abs() < 0.002
            };
            assert!(
                near(x, w, sx, fw) && near(y, h, sy, fh),
                "{rotation:?}: {x},{y} of {w}x{h}, want {sx:.0},{sy:.0} of {fw:.0}x{fh:.0}"
            );
        }
    }
}
