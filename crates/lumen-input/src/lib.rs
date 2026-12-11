//! Input: key-combo engine, keyboard and mouse capture, touch as trackpad.
//!
//! * [`keys`]: platform-neutral key names and events.
//! * [`action`]: the local actions a key combo or gesture runs.
//! * [`combos`]: the key combo engine (prefix + key, input grab pass-through, stuck-key release).
//! * [`bindings`]: default bindings and the TOML file that overrides them.
//! * [`gestures`]: the touch gesture map for phones and tablets.

pub mod action;
pub mod bindings;
pub mod combos;
pub mod gestures;
pub mod keys;

pub use action::Action;
pub use bindings::{Bindings, ConfigError, InputConfig};
pub use combos::{ComboEngine, Output};
pub use gestures::{Gesture, GestureMap, MouseButton, TouchCommand};
pub use keys::{Key, KeyEvent, Modifier};

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "lumen-input");
    }
}
