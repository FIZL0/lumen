//! The person's own Host key combos: keys sent to the Host together, such as Super+D or Ctrl+Shift+T, that a phone's
//! soft keyboard cannot type and a desktop would keep for itself. They are added, named and deleted on the Settings
//! screen (`shell/ui/host_combos.rs`) and saved with the settings in `lumen.toml`:
//!
//! ```toml
//! [[settings.host_combos]]
//! name = "Show desktop"
//! keys = "Super+D"
//! ```
//!
//! * Phone: a button for each in the More keys panel and the Edge menu.
//! * Desktop: the Key combo cheat sheet lists them, each with a digit; the prefix and that digit send it
//!   ([`chord_keys`]).

use std::collections::BTreeSet;

use lumen_input::{Bindings, Key, Modifier};
use serde::{Deserialize, Serialize};

use crate::server_commands::HostCommands;

/// The modifiers in the order they are written and pressed: Super+Shift+S, Ctrl+Alt+Delete.
pub const MODIFIERS: [Modifier; 4] = [
    Modifier::Super,
    Modifier::Ctrl,
    Modifier::Alt,
    Modifier::Shift,
];

/// The digits that send a Host key combo with the prefix, first combo first. The Host commands count up from 1 and
/// differ from Host to Host, so these count down from 0: a combo keeps its digit on every Host, unless a
/// Host has so many commands that the two meet.
const DIGITS: [Key; 10] = [
    Key::Digit0,
    Key::Digit9,
    Key::Digit8,
    Key::Digit7,
    Key::Digit6,
    Key::Digit5,
    Key::Digit4,
    Key::Digit3,
    Key::Digit2,
    Key::Digit1,
];

/// One Host key combo: modifiers, a key, or both.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Saved", into = "Saved")]
pub struct HostCombo {
    /// The person's name for it; empty shows its keys instead.
    pub name: String,
    pub modifiers: BTreeSet<Modifier>,
    /// None for modifiers alone (Super opens the Start menu).
    pub key: Option<Key>,
}

/// A Host key combo as `lumen.toml` has it.
#[derive(Serialize, Deserialize)]
struct Saved {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    keys: String,
}

impl TryFrom<Saved> for HostCombo {
    type Error = String;

    fn try_from(saved: Saved) -> Result<Self, String> {
        let mut combo = HostCombo {
            name: saved.name,
            ..Default::default()
        };
        for part in saved.keys.split('+') {
            if let Ok(modifier) = part.parse() {
                combo.modifiers.insert(modifier);
                continue;
            }
            let key = part
                .parse()
                .map_err(|e| format!("Host key combo \"{}\": {e}", saved.keys))?;
            if combo.key.replace(key).is_some() {
                return Err(format!(
                    "Host key combo \"{}\" has more than one key that is not a modifier",
                    saved.keys
                ));
            }
        }
        Ok(combo)
    }
}

impl From<HostCombo> for Saved {
    fn from(combo: HostCombo) -> Saved {
        Saved {
            keys: combo.joined(Key::name),
            name: combo.name,
        }
    }
}

impl HostCombo {
    fn joined(&self, key_name: impl Fn(Key) -> &'static str) -> String {
        MODIFIERS
            .into_iter()
            .filter(|m| self.modifiers.contains(m))
            .map(Modifier::name)
            .chain(self.key.map(key_name))
            .collect::<Vec<_>>()
            .join("+")
    }

    /// Its keys, to show: `Ctrl+Shift+T`.
    pub fn keys_text(&self) -> String {
        self.joined(key_label)
    }

    /// Its name, or its keys when it has none.
    pub fn title(&self) -> String {
        if self.name.is_empty() {
            self.keys_text()
        } else {
            self.name.clone()
        }
    }

    /// The keys to press, in order; they are released the other way round. Empty when nothing is chosen yet.
    pub fn keys(&self) -> Vec<Key> {
        MODIFIERS
            .into_iter()
            .filter(|m| self.modifiers.contains(m))
            .map(Modifier::left_key)
            .chain(self.key)
            .collect()
    }
}

/// A key's short name on a button.
pub fn key_label(key: Key) -> &'static str {
    match key {
        Key::Escape => "Esc",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDn",
        Key::Minus => "-",
        Key::Equal => "=",
        Key::LeftBracket => "[",
        Key::RightBracket => "]",
        Key::Backslash => "\\",
        Key::Semicolon => ";",
        Key::Quote => "'",
        Key::Backquote => "`",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Slash => "/",
        other => other.name(),
    }
}

/// Desktop: the digit that sends each of `count` Host key combos with the prefix held. A digit the person bound to a
/// Key combo, or that runs one of this Host's commands, is passed over; combos past the last free digit have none.
pub fn chord_keys(count: usize, bindings: &Bindings, commands: &HostCommands) -> Vec<Option<Key>> {
    let taken = |key: Key| {
        bindings.action_for(key).is_some()
            || commands
                .commands()
                .iter()
                .any(|c| HostCommands::digit(c.index) == Some(key))
    };
    let mut free = DIGITS.into_iter().filter(|&key| !taken(key));
    (0..count).map(|_| free.next()).collect()
}
