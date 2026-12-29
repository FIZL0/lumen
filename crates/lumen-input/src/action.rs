//! The local actions a key combo or a touch gesture can run.

use std::fmt;
use std::str::FromStr;

/// Something lumen does itself instead of sending input to the Host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    /// Turn input grab on or off (while on, Super, Alt+Tab and every other key go to the Host).
    ToggleGrab,
    ToggleFullscreen,
    /// End the stream, and the Host's app with it.
    Quit,
    /// Leave the stream and keep the Host's app open.
    Disconnect,
    /// Show the next of the Host's displays.
    NextDisplay,
    ToggleStats,
    /// Type the local clipboard's text on the Host, key by key.
    PasteAsTyping,
    /// Send Ctrl+Alt+Del to the Host. The combo engine sends the keys itself.
    SendCtrlAltDel,
    /// Turn portrait mode on or off.
    TogglePortrait,
    /// Undo picture zoom: show the whole picture fitted in the window again.
    FitPicture,
}

impl Action {
    pub const ALL: [Action; 10] = [
        Action::ToggleGrab,
        Action::ToggleFullscreen,
        Action::Quit,
        Action::Disconnect,
        Action::NextDisplay,
        Action::ToggleStats,
        Action::PasteAsTyping,
        Action::SendCtrlAltDel,
        Action::TogglePortrait,
        Action::FitPicture,
    ];

    /// The name used in the bindings file.
    pub fn name(self) -> &'static str {
        match self {
            Action::ToggleGrab => "toggle_grab",
            Action::ToggleFullscreen => "fullscreen",
            Action::Quit => "quit",
            Action::Disconnect => "disconnect",
            Action::NextDisplay => "next_display",
            Action::ToggleStats => "stats",
            Action::PasteAsTyping => "paste_as_typing",
            Action::SendCtrlAltDel => "ctrl_alt_del",
            Action::TogglePortrait => "portrait",
            Action::FitPicture => "fit_picture",
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An action name that is not one of [`Action::ALL`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown action \"{0}\"")]
pub struct UnknownAction(pub String);

impl FromStr for Action {
    type Err = UnknownAction;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Action::ALL
            .into_iter()
            .find(|a| a.name().eq_ignore_ascii_case(s.trim()))
            .ok_or_else(|| UnknownAction(s.to_string()))
    }
}
