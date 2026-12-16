//! Input: key-combo engine, keyboard and mouse capture, touch as trackpad.
//!
//! * [`keys`]: platform-neutral key names and events.
//! * [`action`]: the local actions a key combo or gesture runs.
//! * [`combos`]: the key combo engine (prefix + key, input grab pass-through, stuck-key release).
//! * [`bindings`]: default bindings and the TOML file that overrides them.
//! * [`gestures`]: the touch gesture map for phones and tablets.
//! * [`touch`]: Trackpad mode, which turns touch points into pointer moves, clicks, scrolls and gestures.
//! * [`touch_modes`]: Direct touch (the pointer jumps to the finger) and Touch passthrough.

pub mod action;
pub mod bindings;
pub mod combos;
pub mod gestures;
pub mod keys;
pub mod touch;
pub mod touch_modes;

pub use action::Action;
pub use bindings::{Bindings, ConfigError, InputConfig};
pub use combos::{ComboEngine, Output};
pub use gestures::{
    Gesture, GestureMap, MouseButton, Pinch, PinchConfig, PinchMove, TouchCommand,
};
pub use keys::{Key, KeyEvent, Modifier};
pub use touch::{TouchEvent, TouchPhase, Trackpad, TrackpadConfig, TrackpadOutput};
pub use touch_modes::{DirectConfig, DirectTouch, HostTouch, HostTouchPhase, TouchPassthrough};

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "lumen-input");
    }
}
