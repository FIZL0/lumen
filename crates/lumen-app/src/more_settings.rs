//! The settings under More that are more than a switch (docs/ux.md): Scaling mode, Input grab and its
//! mouse, the Command key, touch mode and the Key combo prefix. Virtual display per Host is a map in [`crate::config::Settings`].

use lumen_input::{Action, Bindings, Modifier};
use lumen_render::ScalingMode;
use serde::{Deserialize, Serialize};

/// Scaling mode: how the Host's picture is sized when it does not match the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ScalingChoice {
    /// Fit the window, smoothed.
    #[default]
    Smooth,
    /// Fit the window, with sharp pixels.
    Sharp,
    /// The largest whole-number scale that fits.
    Whole,
}

impl ScalingChoice {
    pub const ALL: [ScalingChoice; 3] = [
        ScalingChoice::Smooth,
        ScalingChoice::Sharp,
        ScalingChoice::Whole,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ScalingChoice::Smooth => "Smooth",
            ScalingChoice::Sharp => "Sharp",
            ScalingChoice::Whole => "Whole steps",
        }
    }

    /// lumen-render's mode for this choice.
    pub fn mode(self) -> ScalingMode {
        match self {
            ScalingChoice::Smooth => ScalingMode::Linear,
            ScalingChoice::Sharp => ScalingMode::Nearest,
            ScalingChoice::Whole => ScalingMode::Integer,
        }
    }
}

/// When lumen turns Input grab on by itself. The Key combo toggles it either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum GrabChoice {
    /// Only by the Key combo.
    #[default]
    Off,
    /// While the window is fullscreen.
    Fullscreen,
    /// From the start of every Stream.
    Always,
}

impl GrabChoice {
    pub const ALL: [GrabChoice; 3] = [GrabChoice::Off, GrabChoice::Fullscreen, GrabChoice::Always];

    pub fn label(self) -> &'static str {
        match self {
            GrabChoice::Off => "Off",
            GrabChoice::Fullscreen => "Fullscreen",
            GrabChoice::Always => "Always",
        }
    }

    /// Whether Input grab should be on, given whether the window is fullscreen. `None` for Off: lumen leaves it
    /// as the Key combo set it.
    pub fn wanted(self, fullscreen: bool) -> Option<bool> {
        match self {
            GrabChoice::Off => None,
            GrabChoice::Fullscreen => Some(fullscreen),
            GrabChoice::Always => Some(true),
        }
    }
}

/// What the mouse does while Input grab is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MouseChoice {
    /// As with no grab: the Host's pointer goes where this one is, and it can leave the window.
    #[default]
    Absolute,
    /// The pointer is locked to the window, and the Host's moves as far as the mouse does, at the Host's speed.
    Relative,
}

impl MouseChoice {
    pub const ALL: [MouseChoice; 2] = [MouseChoice::Absolute, MouseChoice::Relative];

    pub fn label(self) -> &'static str {
        match self {
            MouseChoice::Absolute => "Absolute",
            MouseChoice::Relative => "Relative",
        }
    }
}

/// What a Mac's Command key, or that of an iPad's or iPhone's hardware keyboard, is to the Host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum CommandChoice {
    /// Super, on a Mac with Input grab on; without it, and always on an iPad or iPhone, Command stays local.
    #[default]
    Super,
    /// Ctrl, with Input grab on or off: Command+C copies on a Linux or Windows Host.
    Ctrl,
}

impl CommandChoice {
    pub const ALL: [CommandChoice; 2] = [CommandChoice::Super, CommandChoice::Ctrl];

    /// Whether this device's keyboards have a Command key. Elsewhere the setting is not shown and does nothing.
    pub const HERE: bool = cfg!(any(target_os = "macos", target_os = "ios"));

    pub fn label(self) -> &'static str {
        match self {
            CommandChoice::Super => "Super",
            CommandChoice::Ctrl => "Ctrl",
        }
    }

    pub fn sends_ctrl(self) -> bool {
        self == CommandChoice::Ctrl
    }
}

/// What a touch screen does in a Stream (docs/features.md section 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TouchChoice {
    /// Trackpad mode: the screen moves the Host's pointer as a laptop trackpad does.
    #[default]
    Trackpad,
    /// Direct touch: the pointer jumps to the finger; a tap clicks there and a long press right-clicks.
    Direct,
    /// Touch passthrough: touches reach the Host as touches, for touch apps on the Host.
    Passthrough,
}

impl TouchChoice {
    pub const ALL: [TouchChoice; 3] = [
        TouchChoice::Trackpad,
        TouchChoice::Direct,
        TouchChoice::Passthrough,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TouchChoice::Trackpad => "Trackpad",
            TouchChoice::Direct => "Direct touch",
            TouchChoice::Passthrough => "Touch passthrough",
        }
    }

    /// True for the modes a Stream can use today: all three.
    pub fn built(self) -> bool {
        true
    }
}

/// The Key combo prefix to use instead of `input.toml`'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PrefixChoice {
    CtrlAltShift,
    CtrlAlt,
    CtrlShift,
    AltShift,
    CtrlSuper,
}

impl PrefixChoice {
    pub const ALL: [PrefixChoice; 5] = [
        PrefixChoice::CtrlAltShift,
        PrefixChoice::CtrlAlt,
        PrefixChoice::CtrlShift,
        PrefixChoice::AltShift,
        PrefixChoice::CtrlSuper,
    ];

    pub fn modifiers(self) -> &'static [Modifier] {
        match self {
            PrefixChoice::CtrlAltShift => &[Modifier::Ctrl, Modifier::Alt, Modifier::Shift],
            PrefixChoice::CtrlAlt => &[Modifier::Ctrl, Modifier::Alt],
            PrefixChoice::CtrlShift => &[Modifier::Ctrl, Modifier::Shift],
            PrefixChoice::AltShift => &[Modifier::Alt, Modifier::Shift],
            PrefixChoice::CtrlSuper => &[Modifier::Ctrl, Modifier::Super],
        }
    }

    pub fn label(self) -> String {
        prefix_label(self.modifiers())
    }
}

/// `Ctrl+Alt+Shift` for these modifiers.
pub fn prefix_label(modifiers: &[Modifier]) -> String {
    modifiers
        .iter()
        .map(|m| m.name())
        .collect::<Vec<_>>()
        .join("+")
}

/// `base` (the bindings from `input.toml`) with its prefix replaced by `prefix`; `None` keeps `base` as it is.
pub fn with_prefix(base: &Bindings, prefix: Option<PrefixChoice>) -> Bindings {
    let Some(prefix) = prefix else {
        return base.clone();
    };
    let keys = Action::ALL.iter().map(|&a| (a, base.key_for(a)));
    // The keys come from bindings that were already checked, and the prefix is never empty.
    Bindings::new(prefix.modifiers().iter().copied(), keys).unwrap_or_else(|_| base.clone())
}
