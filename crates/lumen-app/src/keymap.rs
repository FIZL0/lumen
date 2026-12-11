//! From lumen-input's key events to the Host's key packets.
//!
//! lumen-input's [`lumen_input::Key`] and lumen-proto's [`lumen_proto::input::Key`] name the same physical
//! keys with the same variant names (lumen-proto has more: the numpad and F13-F24). [`HostKeyboard`] turns the
//! combo engine's [`lumen_input::Output::Host`] events into packets with the right modifier byte.

use std::collections::BTreeSet;

use lumen_proto::input::{InputPacket, Key as HostKey, Modifiers, key_packet};

/// The Host key for a lumen-input key (same variant name). Every lumen-input key has one.
pub fn host_key(key: lumen_input::Key) -> Option<HostKey> {
    let name = format!("{key:?}");
    HostKey::ALL
        .iter()
        .copied()
        .find(|k| format!("{k:?}") == name)
}

/// The keys the Host was told are down, for the modifier byte of each key packet.
#[derive(Debug, Default, Clone)]
pub struct HostKeyboard {
    down: BTreeSet<HostKey>,
}

impl HostKeyboard {
    /// The modifiers the Host holds now.
    pub fn modifiers(&self) -> Modifiers {
        self.down
            .iter()
            .filter_map(|k| k.modifier())
            .fold(Modifiers::NONE, |a, b| a | b)
    }

    /// The packet for a key event, updating what the Host holds.
    pub fn packet(&mut self, key: HostKey, down: bool) -> InputPacket {
        if down {
            self.down.insert(key);
        } else {
            self.down.remove(&key);
        }
        key_packet(key, down, self.modifiers())
    }

    /// The packet for one of the combo engine's Host events.
    pub fn engine_event(&mut self, event: lumen_input::KeyEvent) -> Option<InputPacket> {
        host_key(event.key).map(|k| self.packet(k, event.pressed))
    }

    /// Key-ups for every key still down (a key outside the combo engine, such as the numpad, when focus goes).
    pub fn release_all(&mut self) -> Vec<InputPacket> {
        let keys: Vec<HostKey> = self.down.iter().copied().collect();
        keys.into_iter().map(|k| self.packet(k, false)).collect()
    }

    /// True when the Host holds this key.
    pub fn is_down(&self, key: HostKey) -> bool {
        self.down.contains(&key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_input_key_has_a_host_key() {
        for &key in lumen_input::Key::ALL {
            assert!(host_key(key).is_some(), "{key:?} has no Host key");
        }
    }

    #[test]
    fn modifier_byte_follows_held_keys() {
        let mut kb = HostKeyboard::default();
        kb.packet(HostKey::LeftCtrl, true);
        kb.packet(HostKey::LeftShift, true);
        assert_eq!(kb.modifiers(), Modifiers::CTRL | Modifiers::SHIFT);
        kb.packet(HostKey::LeftCtrl, false);
        assert_eq!(kb.modifiers(), Modifiers::SHIFT);
        assert_eq!(kb.release_all().len(), 1);
        assert_eq!(kb.modifiers(), Modifiers::NONE);
    }
}
