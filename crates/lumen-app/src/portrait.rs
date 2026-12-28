//! Portrait mode: which Stream size to ask for when the person wants a tall picture, and how to show it.
//!
//! The protocol has no orientation field: a client asks for a rotated `mode` (1080x1920 instead of 1920x1080)
//! at `/launch` or `/resume`, and a Host that makes a display of that shape (Apollo's virtual display) streams a
//! tall desktop. A Host that streams a physical screen (Sunshine, or Apollo without a virtual display) cannot
//! turn that screen; asking it for a tall mode only squeezes the wide desktop. There lumen asks for the wide
//! size and turns the presented picture a quarter turn instead ([`Strategy::RotateLocally`]).
//!
//! Turning portrait on or off mid-Stream sets the Stream up again, as a window resize does
//! (see [`crate::resolution`]). On phones the Stream follows the device: the window's own shape picks the
//! orientation ([`Orientation::wanted`]), and [`OrientationWatch`] says when a turn of the device needs a new
//! Stream.

use std::time::Instant;

use lumen_proto::http::{App, HostKind, ServerInfo};
use lumen_render::Rotation;

use crate::launch_or_resume::HostApp;
use crate::resolution::{Limits, ResolutionChoice, runs_virtual_display_app, stream_size};
use crate::stats::StatusNotice;

/// The shape of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    /// Wider than tall (a square counts as landscape).
    Landscape,
    /// Taller than wide.
    Portrait,
}

impl Orientation {
    /// The orientation of a size.
    pub fn of((width, height): (u32, u32)) -> Orientation {
        if height > width {
            Orientation::Portrait
        } else {
            Orientation::Landscape
        }
    }

    /// `size` turned so it has this orientation: the sides swap when it has the other one.
    pub fn apply(self, size: (u32, u32)) -> (u32, u32) {
        if Orientation::of(size) == self || size.0 == size.1 {
            size
        } else {
            (size.1, size.0)
        }
    }

    /// The orientation the Stream should have, or `None` to keep the size's own shape.
    ///
    /// On a phone (`follows_device`) the window's shape decides, so the Stream turns with the device. On a
    /// computer the Portrait setting (or its Key combo) decides: on asks for portrait, off keeps the chosen
    /// size as it is.
    pub fn wanted(portrait: bool, follows_device: bool, window: (u32, u32)) -> Option<Orientation> {
        if follows_device && window.0 > 0 && window.1 > 0 {
            Some(Orientation::of(window))
        } else if portrait {
            Some(Orientation::Portrait)
        } else {
            None
        }
    }
}

/// Whether this platform's Stream follows the device's rotation (iOS and Android).
pub const fn follows_device() -> bool {
    cfg!(any(target_os = "ios", target_os = "android"))
}

/// The Portrait mode setting: three choices (docs/ux.md).
///
/// Saved in `lumen.toml` as `portrait = "follow-device"`, `"off"` or `"always"`. An older `lumen.toml` saved
/// it as a bool: `true` reads as [`PortraitChoice::Always`], `false` as the default, Follow device (phones
/// always followed the device whatever the bool said, and a computer's wide window stays wide).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortraitChoice {
    /// The device's (or window's) shape picks the orientation, so the Stream turns with the device. The
    /// default.
    FollowDevice,
    /// Never portrait: always a wide Stream, however the device is held.
    Off,
    /// Always a tall Stream.
    Always,
}

impl PortraitChoice {
    /// Every choice, in the order the settings show them.
    pub const ALL: [PortraitChoice; 3] = [
        PortraitChoice::FollowDevice,
        PortraitChoice::Off,
        PortraitChoice::Always,
    ];

    /// The name saved in `lumen.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            PortraitChoice::FollowDevice => "follow-device",
            PortraitChoice::Off => "off",
            PortraitChoice::Always => "always",
        }
    }

    /// The words the settings show.
    pub fn label(self) -> &'static str {
        match self {
            PortraitChoice::FollowDevice => "Follow device",
            PortraitChoice::Off => "Off",
            PortraitChoice::Always => "Always",
        }
    }

    /// The orientation the Stream should have in a window of this size, or `None` to keep the size's own
    /// shape (only when following a zero-sized, hidden window).
    pub fn orientation(self, window: (u32, u32)) -> Option<Orientation> {
        match self {
            PortraitChoice::FollowDevice if window.0 > 0 && window.1 > 0 => {
                Some(Orientation::of(window))
            }
            PortraitChoice::FollowDevice => None,
            PortraitChoice::Off => Some(Orientation::Landscape),
            PortraitChoice::Always => Some(Orientation::Portrait),
        }
    }

    /// The plan for a Stream of `base` in a window of this size, on a Host with `strategy`.
    ///
    /// Follow device with a Host that cannot make a tall display ([`Strategy::RotateLocally`]) keeps the wide
    /// desktop upright and fits it in the window: an upright phone or a tall window on a computer is not a turned
    /// monitor, so turning the picture would only show the desktop sideways. Always still turns the picture.
    /// `phone` is whether the Stream follows the device ([`follows_device`]); both cases are the same now.
    ///
    /// When the Stream follows a narrow window (`base` is the window's own size), such a Host is asked for a size no
    /// wider than 16:9 ([`no_wider_than_16_9`]) for an upright picture, so a 16:9 or wider desktop reaches both
    /// sides of the window. A turned picture keeps the window's sides swapped, which show 1:1.
    pub fn plan(
        self,
        base: (u32, u32),
        window: (u32, u32),
        phone: bool,
        strategy: Strategy,
    ) -> StreamPlan {
        let mut plan = plan(
            base,
            self.shown_orientation(window, phone, strategy),
            strategy,
        );
        if strategy == Strategy::RotateLocally
            && plan.rotation == Rotation::None
            && Orientation::of(base) == Orientation::Portrait
            && base == stream_size(ResolutionChoice::FollowWindow, window, Limits::DEFAULT)
        {
            plan.size = no_wider_than_16_9(plan.size);
        }
        plan
    }

    /// The orientation the picture is shown in: [`PortraitChoice::orientation`], except that Follow device with a
    /// Host that cannot make a tall display keeps the wide desktop upright (see [`PortraitChoice::plan`]).
    pub fn shown_orientation(
        self,
        window: (u32, u32),
        _phone: bool,
        strategy: Strategy,
    ) -> Option<Orientation> {
        if self == PortraitChoice::FollowDevice && strategy == Strategy::RotateLocally {
            Some(Orientation::Landscape)
        } else {
            self.orientation(window)
        }
    }

    /// The choice after the Portrait Key combo (or the Portrait button), for a Stream now at `self` whose saved
    /// setting is `setting`, in a window of this size on a Host with `strategy` (`phone` as in
    /// [`PortraitChoice::plan`]). The combo flips between the setting and its opposite: away from the setting
    /// it goes back to the setting (so following the device is never lost for the Stream); at the setting, a
    /// Stream shown portrait now turns [`PortraitChoice::Off`] and any other [`PortraitChoice::Always`]. It
    /// goes by what is shown, so the picture always changes: an upright phone or tall window that keeps a wide
    /// Host's desktop upright turns it a quarter (Always), not to Off, which looks the same.
    pub fn toggled(
        self,
        setting: PortraitChoice,
        window: (u32, u32),
        phone: bool,
        strategy: Strategy,
    ) -> PortraitChoice {
        if self != setting {
            setting
        } else if self.shown_orientation(window, phone, strategy) == Some(Orientation::Portrait) {
            PortraitChoice::Off
        } else {
            PortraitChoice::Always
        }
    }
}

impl Default for PortraitChoice {
    /// Follow device: a phone turns the Stream as it turns, and a computer's (wide) window keeps it wide.
    fn default() -> Self {
        PortraitChoice::FollowDevice
    }
}

impl std::fmt::Display for PortraitChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for PortraitChoice {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        PortraitChoice::ALL
            .into_iter()
            .find(|c| c.as_str() == s)
            .ok_or_else(|| format!("portrait must be follow-device, off or always, not {s:?}"))
    }
}

impl serde::Serialize for PortraitChoice {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for PortraitChoice {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Saved {
            Old(bool),
            Name(String),
        }
        match Saved::deserialize(d)? {
            Saved::Old(true) => Ok(PortraitChoice::Always),
            Saved::Old(false) => Ok(PortraitChoice::default()),
            Saved::Name(name) => name.parse().map_err(serde::de::Error::custom),
        }
    }
}

/// How a portrait (or any turned) Stream is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    /// Ask the Host for the turned size: its display takes that shape.
    HostDisplay,
    /// Ask the Host for the size in its own (wide) shape and turn the picture here.
    RotateLocally,
}

impl Strategy {
    /// Apollo with the virtual display setting on (and a Host that does not say it cannot make one) makes a
    /// display of any shape. Everything else streams a physical screen, which stays wide.
    pub fn for_host(info: &ServerInfo, virtual_display: bool) -> Strategy {
        Strategy::choose(
            info.kind(),
            virtual_display,
            info.virtual_display_capable,
            info.virtual_display_driver_ready,
        )
    }

    /// [`Strategy::for_host`] for a Stream that asks for `app` while `running` is the app that runs, or the one
    /// about to be launched (`None`: not known). Apollo makes a Virtual display for its built-in Virtual Display
    /// app even with the setting off, so that app turns the Host's display too.
    pub fn for_app(
        info: &ServerInfo,
        virtual_display: bool,
        app: &App,
        running: Option<&HostApp>,
    ) -> Strategy {
        Strategy::for_host(info, virtual_display || runs_virtual_display_app(app, running))
    }

    /// [`Strategy::for_host`] from its parts: the Host's kind, the setting, and serverinfo's
    /// `VirtualDisplayCapable` and `VirtualDisplayDriverReady` (absent counts as yes, as older Apollo builds
    /// leave them out).
    pub fn choose(
        kind: HostKind,
        virtual_display: bool,
        capable: Option<bool>,
        driver_ready: Option<bool>,
    ) -> Strategy {
        if kind == HostKind::Apollo
            && virtual_display
            && capable != Some(false)
            && driver_ready != Some(false)
        {
            Strategy::HostDisplay
        } else {
            Strategy::RotateLocally
        }
    }
}

/// Why a Stream that should be portrait has no tall desktop, in words for the person; `None` when there is
/// nothing to say.
///
/// Only an Apollo Host with the Virtual display setting on is explained: the person asked for a display that
/// turns, and the Host's serverinfo says it has none to give. Sunshine, or the setting off, never promised one.
/// `wanted` is the orientation asked for ([`PortraitChoice::orientation`]), not the one shown: an upright phone
/// that keeps the wide desktop upright still wanted a tall one.
pub fn no_tall_desktop_reason(
    info: &ServerInfo,
    virtual_display: bool,
    wanted: Option<Orientation>,
) -> Option<&'static str> {
    if info.kind() != HostKind::Apollo
        || !virtual_display
        || wanted != Some(Orientation::Portrait)
        || Strategy::for_host(info, virtual_display) == Strategy::HostDisplay
    {
        return None;
    }
    Some(if info.virtual_display_capable == Some(false) {
        "Portrait has no tall desktop here: this Host cannot make a virtual display."
    } else {
        "Portrait has no tall desktop here: the Host's virtual display driver is not ready. Check it in Apollo."
    })
}

/// The line over a Stream with [`no_tall_desktop_reason`]: said once a Stream, for a few seconds.
#[derive(Clone, Debug, Default)]
pub struct PortraitNotice {
    notice: Option<StatusNotice>,
    said: bool,
}

impl PortraitNotice {
    /// The Stream was set up or turned, and this is now the reason (none: a wide Stream is wanted, or the Host
    /// makes a tall desktop). True when the notice is new.
    pub fn update(&mut self, reason: Option<&str>) -> bool {
        match reason {
            None => {
                // Turned away before the picture came: not said yet.
                if self.notice.take().is_some_and(|n| n.until().is_none()) {
                    self.said = false;
                }
                false
            }
            Some(reason) if !self.said => {
                self.notice = Some(StatusNotice::new(reason));
                self.said = true;
                true
            }
            Some(_) => false,
        }
    }

    /// Called at each redraw. Its time runs once it is `seen`: the picture is there and no other notice is in
    /// its place. It goes when the time is up; covered or cut off before that, it gets its whole time again.
    pub fn tick(&mut self, seen: bool, now: Instant) {
        if let Some(n) = &mut self.notice {
            if !n.showing(now) {
                self.notice = None;
            } else if seen {
                n.picture_back(now);
            } else if n.until().is_some() {
                *n = StatusNotice::new(n.text());
            }
        }
    }

    /// The line to show, if any.
    pub fn text(&self) -> Option<&str> {
        self.notice.as_ref().map(StatusNotice::text)
    }

    /// When the line goes; `None` while there is none or its time has not started.
    pub fn until(&self) -> Option<Instant> {
        self.notice.as_ref().and_then(StatusNotice::until)
    }
}

/// What to ask the Host for and how to show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamPlan {
    /// The `mode` size for `/launch` or `/resume`.
    pub size: (u32, u32),
    /// How the presenter turns the picture.
    pub rotation: Rotation,
}

/// The plan for a Stream of `size` (from the resolution setting and the window) in `orientation`.
///
/// With [`Strategy::HostDisplay`] the size is turned to the orientation and the picture shown as it comes.
/// With [`Strategy::RotateLocally`] the Host keeps a wide size and a portrait Stream is shown a quarter turn
/// clockwise; the size's sides are then the screen's, swapped, so the turned picture fills the same space.
pub fn plan(size: (u32, u32), orientation: Option<Orientation>, strategy: Strategy) -> StreamPlan {
    let Some(orientation) = orientation else {
        return StreamPlan {
            size,
            rotation: Rotation::None,
        };
    };
    match strategy {
        Strategy::HostDisplay => StreamPlan {
            size: orientation.apply(size),
            rotation: Rotation::None,
        },
        Strategy::RotateLocally => StreamPlan {
            size: Orientation::Landscape.apply(size),
            rotation: if orientation == Orientation::Portrait && size.0 != size.1 {
                Rotation::Cw90
            } else {
                Rotation::None
            },
        },
    }
}

/// `size` made taller when it is wider than 16:9, the usual shape of a Host's screen; the width stays, and the
/// height is rounded up to an even number. A Host fits its screen in the size asked for and fills the rest with
/// black bars: in a wider size those are at the sides, which a narrow window cannot spare.
fn no_wider_than_16_9((width, height): (u32, u32)) -> (u32, u32) {
    (
        width,
        height.max((width * 9).div_ceil(16).next_multiple_of(2)),
    )
}

/// Where a point on the shown (maybe turned) picture lands in the Stream's own picture.
///
/// `point` is relative to the picture's top-left corner on screen and `shown` is the picture's size on screen.
/// Returns the point and the reference size to send in an absolute mouse packet, both in the Stream picture's
/// own axes. Matches the presenter's turn: [`Rotation::Cw90`] puts the picture's left edge at the top.
pub fn unrotate(
    point: (f64, f64),
    shown: (f64, f64),
    rotation: Rotation,
) -> ((f64, f64), (f64, f64)) {
    let (x, y) = point;
    let (w, h) = shown;
    match rotation {
        Rotation::None => ((x, y), (w, h)),
        Rotation::Cw90 => ((y, w - x), (h, w)),
        Rotation::Half => ((w - x, h - y), (w, h)),
        Rotation::Ccw90 => ((h - y, x), (h, w)),
    }
}

/// Follows the window's shape and says when the device turned far enough to need a new Stream (phones).
#[derive(Clone, Copy, Debug, Default)]
pub struct OrientationWatch {
    current: Option<Orientation>,
}

impl OrientationWatch {
    /// The window now has this size; returns the new orientation when it changed since the last call. The
    /// first size only sets the start; a zero size (a hidden window) is ignored.
    pub fn window_resized(&mut self, window: (u32, u32)) -> Option<Orientation> {
        if window.0 == 0 || window.1 == 0 {
            return None;
        }
        let now = Orientation::of(window);
        let before = self.current.replace(now);
        (before.is_some() && before != Some(now)).then_some(now)
    }
}
