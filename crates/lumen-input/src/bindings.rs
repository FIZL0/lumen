//! Key combo bindings and the gesture map, with defaults and a TOML file that overrides them.
//!
//! ```toml
//! [combos]
//! prefix = ["Ctrl", "Alt", "Shift"]   # the keys held for every key combo
//! stats = "O"                          # an action name = a key name
//! portrait = "none"                    # "none" (or "") unbinds an action
//!
//! [gestures]
//! three_finger_tap = "quit"            # a gesture = left_click, middle_click, right_click, an action, or none
//! ```
//!
//! Anything the file leaves out keeps its default. Unknown names, two actions on one key, a modifier used
//! as the combo key, and an unbound `toggle_grab` (the way out of input grab) are errors.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::action::Action;
use crate::gestures::{Gesture, GestureMap, TouchCommand};
use crate::keys::{Key, Modifier};

/// Why a bindings file was refused.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("bindings file is not valid TOML: {0}")]
    Toml(String),
    #[error("could not read bindings file: {0}")]
    Io(#[from] std::io::Error),
    #[error("unknown section [{0}] (known: [combos], [gestures])")]
    UnknownSection(String),
    #[error("{field} must be {expected}")]
    WrongType { field: String, expected: &'static str },
    #[error("unknown action \"{0}\" in [combos] (known: prefix, {list})", list = action_list())]
    UnknownAction(String),
    #[error("unknown key name \"{name}\" for {action} (key names are like A, 5, F4, Delete, Space, PageUp)")]
    UnknownKey { action: String, name: String },
    #[error("unknown modifier \"{0}\" in prefix (known: Ctrl, Alt, Shift, Super)")]
    UnknownModifier(String),
    #[error("the prefix needs at least one modifier")]
    EmptyPrefix,
    #[error("{action} is bound to {key}, a modifier; bind it to a non-modifier key")]
    ModifierAsComboKey { action: Action, key: Key },
    #[error("key {key} is bound to both {first} and {second}; give one of them another key")]
    Conflict { key: Key, first: Action, second: Action },
    #[error("{0} is given more than once; give each action one key")]
    DuplicateAction(Action),
    #[error("toggle_grab must stay bound: it is the only way out of input grab")]
    GrabUnbound,
    #[error("unknown gesture \"{0}\" in [gestures] (known: {list})", list = gesture_list())]
    UnknownGesture(String),
    #[error("gesture {gesture}: {reason} (use left_click, middle_click, right_click, none or an action)")]
    UnknownGestureCommand { gesture: Gesture, reason: String },
}

fn action_list() -> String {
    Action::ALL.iter().map(|a| a.name()).collect::<Vec<_>>().join(", ")
}

fn gesture_list() -> String {
    Gesture::ALL.iter().map(|g| g.name()).collect::<Vec<_>>().join(", ")
}

/// The key combo prefix and which key runs which action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bindings {
    prefix: BTreeSet<Modifier>,
    keys: BTreeMap<Key, Action>,
}

/// The default key for each action (moonlight-qt's letters where it has the action).
pub const DEFAULT_KEYS: [(Action, Key); 10] = [
    (Action::ToggleGrab, Key::Z),
    (Action::ToggleFullscreen, Key::X),
    (Action::Quit, Key::Q),
    (Action::Disconnect, Key::D),
    (Action::NextDisplay, Key::N),
    (Action::ToggleStats, Key::S),
    (Action::PasteAsTyping, Key::V),
    (Action::SendCtrlAltDel, Key::Delete),
    (Action::TogglePortrait, Key::R),
    (Action::FitPicture, Key::F),
];

impl Default for Bindings {
    /// Prefix Ctrl+Alt+Shift with [`DEFAULT_KEYS`].
    fn default() -> Self {
        Self {
            prefix: BTreeSet::from([Modifier::Ctrl, Modifier::Alt, Modifier::Shift]),
            keys: DEFAULT_KEYS.iter().map(|&(a, k)| (k, a)).collect(),
        }
    }
}

impl Bindings {
    /// Build bindings from a prefix and per-action keys, checking them as a bindings file is checked.
    pub fn new(
        prefix: impl IntoIterator<Item = Modifier>,
        keys: impl IntoIterator<Item = (Action, Option<Key>)>,
    ) -> Result<Self, ConfigError> {
        let prefix: BTreeSet<Modifier> = prefix.into_iter().collect();
        if prefix.is_empty() {
            return Err(ConfigError::EmptyPrefix);
        }
        let mut by_key: BTreeMap<Key, Action> = BTreeMap::new();
        let mut bound = BTreeSet::new();
        let mut seen = BTreeSet::new();
        for (action, key) in keys {
            if !seen.insert(action) {
                return Err(ConfigError::DuplicateAction(action));
            }
            let Some(key) = key else { continue };
            if key.modifier().is_some() {
                return Err(ConfigError::ModifierAsComboKey { action, key });
            }
            if let Some(&first) = by_key.get(&key) {
                return Err(ConfigError::Conflict { key, first, second: action });
            }
            by_key.insert(key, action);
            bound.insert(action);
        }
        if !bound.contains(&Action::ToggleGrab) {
            return Err(ConfigError::GrabUnbound);
        }
        Ok(Self { prefix, keys: by_key })
    }

    /// The modifiers held for every key combo.
    pub fn prefix(&self) -> &BTreeSet<Modifier> {
        &self.prefix
    }

    /// The action `key` runs when pressed with the prefix.
    pub fn action_for(&self, key: Key) -> Option<Action> {
        self.keys.get(&key).copied()
    }

    /// The key bound to `action`, if any.
    pub fn key_for(&self, action: Action) -> Option<Key> {
        self.keys.iter().find(|&(_, &a)| a == action).map(|(&k, _)| k)
    }
}

/// Everything the bindings file sets.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputConfig {
    pub combos: Bindings,
    pub gestures: GestureMap,
}

fn as_str<'a>(value: &'a toml::Value, field: &str) -> Result<&'a str, ConfigError> {
    value.as_str().ok_or_else(|| ConfigError::WrongType {
        field: field.to_string(),
        expected: "a string",
    })
}

fn is_none(s: &str) -> bool {
    s.trim().is_empty() || s.trim().eq_ignore_ascii_case("none")
}

impl InputConfig {
    /// Read the bindings file at `path`; a missing file means all defaults.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_toml_str(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Parse a bindings file: its entries override the defaults.
    pub fn from_toml_str(text: &str) -> Result<Self, ConfigError> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| ConfigError::Toml(e.to_string()))?;
        let mut combos = None;
        let mut gestures = None;
        for (section, value) in &table {
            let field = format!("[{section}]");
            let inner = value.as_table().ok_or(ConfigError::WrongType { field, expected: "a table" });
            match section.as_str() {
                "combos" => combos = Some(inner?),
                "gestures" => gestures = Some(inner?),
                other => return Err(ConfigError::UnknownSection(other.to_string())),
            }
        }
        let combos = match combos {
            Some(t) => parse_combos(t)?,
            None => Bindings::default(),
        };
        let gestures = match gestures {
            Some(t) => parse_gestures(t)?,
            None => GestureMap::default(),
        };
        Ok(Self { combos, gestures })
    }
}

fn parse_combos(table: &toml::Table) -> Result<Bindings, ConfigError> {
    let defaults = Bindings::default();
    let mut prefix: Vec<Modifier> = defaults.prefix.iter().copied().collect();
    let mut keys: BTreeMap<Action, Option<Key>> = DEFAULT_KEYS.iter().map(|&(a, k)| (a, Some(k))).collect();
    let mut in_file = BTreeSet::new();
    for (name, value) in table {
        if name == "prefix" {
            let list = value.as_array().ok_or(ConfigError::WrongType {
                field: "prefix".into(),
                expected: "a list of modifier names, like [\"Ctrl\", \"Alt\", \"Shift\"]",
            })?;
            prefix = list
                .iter()
                .map(|v| {
                    let s = as_str(v, "prefix")?;
                    s.parse::<Modifier>().map_err(|_| ConfigError::UnknownModifier(s.to_string()))
                })
                .collect::<Result<_, _>>()?;
            continue;
        }
        let action: Action = name.parse().map_err(|_| ConfigError::UnknownAction(name.clone()))?;
        // Names match case-insensitively, so "Stats" and "stats" are the same action.
        if !in_file.insert(action) {
            return Err(ConfigError::DuplicateAction(action));
        }
        let s = as_str(value, name)?;
        let key = if is_none(s) {
            None
        } else {
            Some(s.parse::<Key>().map_err(|_| ConfigError::UnknownKey {
                action: name.clone(),
                name: s.to_string(),
            })?)
        };
        keys.insert(action, key);
    }
    // A file from before Disconnect was there may give its default key to another action: that one keeps it.
    let default = keys[&Action::Disconnect];
    if !in_file.contains(&Action::Disconnect)
        && in_file.iter().any(|action| keys[action] == default)
    {
        keys.insert(Action::Disconnect, None);
    }
    Bindings::new(prefix, keys)
}

fn parse_gestures(table: &toml::Table) -> Result<GestureMap, ConfigError> {
    let mut map = GestureMap::default();
    for (name, value) in table {
        let gesture = Gesture::from_name(name).ok_or_else(|| ConfigError::UnknownGesture(name.clone()))?;
        let s = as_str(value, name)?;
        let command = if is_none(s) {
            None
        } else {
            Some(
                s.parse::<TouchCommand>()
                    .map_err(|reason| ConfigError::UnknownGestureCommand { gesture, reason })?,
            )
        };
        map.set(gesture, command);
    }
    Ok(map)
}
