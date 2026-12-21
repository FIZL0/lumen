//! What an Apollo Host refuses this Client (docs/protocol.md 9.2). Apollo drops refused input without a word, so
//! lumen says it: a notice as the Stream starts, a line in the Edge menu (phone) and the Key combo cheat sheet
//! (desktop), and Paste as typing in grey when it cannot work. Sunshine has no permissions and refuses nothing.

use lumen_input::Action;
use lumen_proto::ServerInfo;
use lumen_proto::http::permission;

/// Said when Paste as typing is asked for by a Key combo or a Touch gesture and the Host refuses the keyboard.
pub const NO_TYPING: &str =
    "Cannot type the clipboard: the Host does not let this device use the keyboard";

/// What the Host refuses this Client, of the things a Stream uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refused {
    pub keyboard: bool,
    pub mouse: bool,
    pub touch: bool,
    /// Setting the Host's clipboard.
    pub clipboard_set: bool,
    /// Reading the Host's clipboard.
    pub clipboard_read: bool,
}

impl Refused {
    /// What the Host of this `serverinfo` refuses, as it was when the Client connected.
    pub fn by_host(info: &ServerInfo) -> Refused {
        Refused {
            keyboard: !info.allows(permission::INPUT_KEYBOARD),
            mouse: !info.allows(permission::INPUT_MOUSE),
            touch: !info.allows(permission::INPUT_TOUCH),
            clipboard_set: !info.allows(permission::CLIPBOARD_SET),
            clipboard_read: !info.allows(permission::CLIPBOARD_READ),
        }
    }

    /// The names of what is refused, to show.
    pub fn names(&self) -> Vec<&'static str> {
        let clipboard = match (self.clipboard_set, self.clipboard_read) {
            (true, true) => Some("clipboard"),
            (true, false) => Some("clipboard (to the Host)"),
            (false, true) => Some("clipboard (from the Host)"),
            (false, false) => None,
        };
        [
            self.keyboard.then_some("keyboard"),
            self.mouse.then_some("mouse"),
            self.touch.then_some("touch"),
            clipboard,
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The line that says it; `None` when nothing is refused.
    pub fn line(&self) -> Option<String> {
        let names = self.names();
        (!names.is_empty()).then(|| {
            format!(
                "The Host does not let this device use: {}",
                names.join(", ")
            )
        })
    }

    /// True when `action` cannot work on this Host. Paste as typing sends key presses, so it needs the keyboard
    /// and not the clipboard: with only the clipboard refused, it is the one way left to get text across.
    pub fn refuses(&self, action: Action) -> bool {
        action == Action::PasteAsTyping && self.keyboard
    }
}
