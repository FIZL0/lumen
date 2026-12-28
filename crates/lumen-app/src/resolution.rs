//! Resolution negotiation: which Stream size to ask the Host for, and when a window resize asks for a new one.
//!
//! The protocol has no way to change the size of a running Stream: the size is the `mode` of `/launch` or
//! `/resume`. So when the window settles at a new size, the Stream is set up again at that size
//! ([`SizeChange`] says how). [`ResizeTracker`] waits for the window to stop changing (a drag sends dozens of
//! sizes) before it asks.

use std::fmt;
use std::str::FromStr;
use std::time::{Duration, Instant};

use lumen_proto::http::{App, HostKind};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::launch_or_resume::HostApp;

/// How long the window must keep one size before the Stream follows it.
pub const SETTLE: Duration = Duration::from_millis(750);

/// The smallest Stream side lumen asks for: encoders refuse tiny frames.
pub const MIN_SIDE: u32 = 256;

/// The Stream resolution the person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ResolutionChoice {
    /// The Stream is the window's size in physical pixels, so the desktop shows 1:1.
    #[default]
    FollowWindow,
    /// Always this size; the presenter scales it into the window.
    Fixed { width: u32, height: u32 },
}

impl fmt::Display for ResolutionChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolutionChoice::FollowWindow => f.write_str("follow-window"),
            ResolutionChoice::Fixed { width, height } => write!(f, "{width}x{height}"),
        }
    }
}

impl FromStr for ResolutionChoice {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("follow-window") {
            return Ok(ResolutionChoice::FollowWindow);
        }
        let bad =
            || format!("resolution \"{s}\": use follow-window or WIDTHxHEIGHT, such as 1920x1080");
        let (w, h) = s.split_once(['x', 'X']).ok_or_else(bad)?;
        let width: u32 = w.trim().parse().map_err(|_| bad())?;
        let height: u32 = h.trim().parse().map_err(|_| bad())?;
        let max = Limits::DEFAULT.max_width.min(Limits::DEFAULT.max_height);
        if !(MIN_SIDE..=max).contains(&width) || !(MIN_SIDE..=max).contains(&height) {
            return Err(format!(
                "resolution \"{s}\": each side must be between {MIN_SIDE} and {max}"
            ));
        }
        Ok(ResolutionChoice::Fixed { width, height })
    }
}

impl Serialize for ResolutionChoice {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ResolutionChoice {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// The largest Stream lumen asks for. Hosts cap the size again themselves (Apollo's
/// `cap_stream_resolution`); these bounds only keep a huge window from asking for nonsense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_width: u32,
    pub max_height: u32,
}

impl Limits {
    pub const DEFAULT: Limits = Limits {
        max_width: 8192,
        max_height: 8192,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Limits::DEFAULT
    }
}

/// The Stream size for `choice` in a window of `window` physical pixels: the window's size (or the fixed size),
/// scaled down evenly to fit `limits`, each side at least [`MIN_SIDE`] and rounded down to an even number
/// (4:2:0 video needs even sides).
pub fn stream_size(choice: ResolutionChoice, window: (u32, u32), limits: Limits) -> (u32, u32) {
    let (w, h) = match choice {
        ResolutionChoice::FollowWindow => window,
        ResolutionChoice::Fixed { width, height } => (width, height),
    };
    let (mut w, mut h) = (w.max(1) as f64, h.max(1) as f64);
    let scale = (limits.max_width as f64 / w)
        .min(limits.max_height as f64 / h)
        .min(1.0);
    w *= scale;
    h *= scale;
    let even = |v: f64, max: u32| ((v.floor() as u32).clamp(MIN_SIDE, max.max(MIN_SIDE))) & !1;
    (even(w, limits.max_width), even(h, limits.max_height))
}

/// Whether a Stream set up again at a new size must end the Host's app first (`/cancel`, then `/launch`) rather
/// than `/resume` it. Apollo makes its virtual display when the app starts and keeps that size on `/resume`;
/// Sunshine (and Apollo without a virtual display) takes the new `mode` on `/resume`.
pub fn restart_needs_relaunch(host: HostKind, virtual_display: bool) -> bool {
    host == HostKind::Apollo && virtual_display
}

/// Apollo's stand-in Desktop entry, listed when its own app list cannot be read.
const APOLLO_FALLBACK_DESKTOP: &str = "Desktop (fallback)";

/// The UUID of Apollo's built-in "Virtual Display" app, the same on every Host.
const APOLLO_VIRTUAL_DISPLAY_UUID: &str = "8902CB19-674A-403D-A587-41B092E900BA";

/// How a Stream is set up again at a new size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeChange {
    /// `/resume` at the new size: the Host's display takes it.
    Resume,
    /// `/cancel`, then `/launch`: Apollo makes a Virtual display of the new size. Only for Desktop (and
    /// Apollo's built-in Virtual Display app), which has nothing of its own to close.
    Relaunch,
    /// `/resume`, and the Virtual display keeps its shape: `/cancel` would close the app and lose its unsaved
    /// work. The picture has black bars until the app is closed and opened again.
    KeepApp,
}

impl SizeChange {
    /// For a Host with lumen's Virtual display setting on or off, `app` being the one the Stream asked for and
    /// `running` the one that runs. An app that is not `app` runs since before the Stream, or is another Client's:
    /// it is kept too, whatever it is. Apollo makes a Virtual display for its built-in Virtual Display app even
    /// with the setting off.
    pub fn choose(host: HostKind, virtual_display: bool, app: &App, running: Option<&HostApp>) -> SizeChange {
        let app_runs = running.is_some_and(|r| r.id == app.id);
        let virtual_display = virtual_display
            || runs_virtual_display_app(app, running)
            || running.is_some_and(|r| is_virtual_display_uuid(r.uuid.as_deref()));
        if !restart_needs_relaunch(host, virtual_display) {
            SizeChange::Resume
        } else if app_runs && is_desktop(app) {
            SizeChange::Relaunch
        } else {
            SizeChange::KeepApp
        }
    }

    /// The line to show over the Stream, if there is something to say.
    pub fn notice(self, app: &App, running: Option<u32>) -> Option<String> {
        (self == SizeChange::KeepApp).then(|| {
            let name = if running == Some(app.id) { app.title.as_str() } else { "the app" };
            format!("To get the new shape, close {name} and open it again.")
        })
    }
}

/// Desktop, or what Apollo lists in its place: its fallback entry, or the placeholder a Client without the list
/// permission sees. Apollo's built-in Virtual Display app counts too: it runs no command.
fn is_desktop(app: &App) -> bool {
    app.is_permission_denied()
        || app.title.eq_ignore_ascii_case("Desktop")
        || app.title == APOLLO_FALLBACK_DESKTOP
        || is_virtual_display_app(app)
}

/// Apollo's built-in Virtual Display app. It is known by its UUID, as an app of the person's may have the same name.
fn is_virtual_display_app(app: &App) -> bool {
    is_virtual_display_uuid(app.uuid.as_deref())
}

/// Whether the Stream asked for Apollo's built-in Virtual Display app and that is the one that runs: its display is
/// then a Virtual display, whatever lumen's setting says.
pub fn runs_virtual_display_app(app: &App, running: Option<&HostApp>) -> bool {
    is_virtual_display_app(app) && running.is_some_and(|r| r.id == app.id)
}

fn is_virtual_display_uuid(uuid: Option<&str>) -> bool {
    uuid.is_some_and(|u| u.eq_ignore_ascii_case(APOLLO_VIRTUAL_DISPLAY_UUID))
}

/// A bitrate for a Stream of this size and rate when the person left it on Auto: 20 Mbps for 1080p at 60 fps,
/// in proportion to pixels per second, between 2 and 150 Mbps.
pub fn auto_bitrate_kbps(width: u32, height: u32, fps: u32) -> u32 {
    const BASE_KBPS: f64 = 20_000.0;
    const BASE_PIXEL_RATE: f64 = 1920.0 * 1080.0 * 60.0;
    let rate = width as f64 * height as f64 * fps.max(1) as f64;
    (BASE_KBPS * rate / BASE_PIXEL_RATE)
        .round()
        .clamp(2_000.0, 150_000.0) as u32
}

/// Follows window resizes and says when to ask the Host for a new Stream size.
///
/// Feed it every window size ([`ResizeTracker::window_resized`]) and call [`ResizeTracker::poll`] when the
/// deadline from [`ResizeTracker::deadline`] passes. A fixed resolution never asks.
#[derive(Clone, Debug)]
pub struct ResizeTracker {
    choice: ResolutionChoice,
    limits: Limits,
    settle: Duration,
    /// The size of the running (or starting) Stream.
    current: Option<(u32, u32)>,
    /// The size the window last asked for and when.
    pending: Option<((u32, u32), Instant)>,
}

impl ResizeTracker {
    pub fn new(choice: ResolutionChoice, limits: Limits) -> ResizeTracker {
        ResizeTracker {
            choice,
            limits,
            settle: SETTLE,
            current: None,
            pending: None,
        }
    }

    /// The same with another settle time.
    pub fn with_settle(mut self, settle: Duration) -> ResizeTracker {
        self.settle = settle;
        self
    }

    /// The Stream size to start with in a window of this size.
    pub fn initial(&self, window: (u32, u32)) -> (u32, u32) {
        stream_size(self.choice, window, self.limits)
    }

    /// A Stream of this size started (or is being set up).
    pub fn stream_started(&mut self, size: (u32, u32)) {
        self.current = Some(size);
        if self.pending.is_some_and(|(p, _)| p == size) {
            self.pending = None;
        }
    }

    /// The Stream size in use, if a Stream runs.
    pub fn current(&self) -> Option<(u32, u32)> {
        self.current
    }

    /// The window now has this size (physical pixels), at `now`.
    pub fn window_resized(&mut self, window: (u32, u32), now: Instant) {
        if matches!(self.choice, ResolutionChoice::Fixed { .. }) || window.0 == 0 || window.1 == 0 {
            // A fixed size never changes; a zero size is a minimised window.
            return;
        }
        let size = stream_size(self.choice, window, self.limits);
        if Some(size) == self.current {
            self.pending = None;
        } else if self.pending.map(|(p, _)| p) != Some(size) {
            self.pending = Some((size, now));
        }
    }

    /// When [`ResizeTracker::poll`] may next return a size.
    pub fn deadline(&self) -> Option<Instant> {
        self.pending.map(|(_, at)| at + self.settle)
    }

    /// The new Stream size to ask for, once the window has kept it for the settle time. Returns it once; the
    /// caller then sets the Stream up again and calls [`ResizeTracker::stream_started`].
    pub fn poll(&mut self, now: Instant) -> Option<(u32, u32)> {
        let (size, at) = self.pending?;
        if now.duration_since(at) < self.settle {
            return None;
        }
        self.pending = None;
        (Some(size) != self.current).then_some(size)
    }
}
