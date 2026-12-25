//! The person's own Host key combos (F69): saved in `lumen.toml`, and the Input packets each sends, from a button on a
//! phone and from the prefix and a digit on a desktop.

use lumen_app::config::{AppConfig, ConfigStore};
use lumen_app::host_combos::{HostCombo, chord_keys};
use lumen_app::keymap::HostKeyboard;
use lumen_app::server_commands::HostCommands;
use lumen_app::shell::actions::host_combo;
use lumen_input::{Bindings, ComboEngine, Key, KeyEvent, Modifier, Output};
use lumen_proto::input::{InputPacket, Key as HostKey, Modifiers, key_packet};
use lumen_proto::server_commands::HostCommand;

fn combo(name: &str, modifiers: &[Modifier], key: Option<Key>) -> HostCombo {
    HostCombo {
        name: name.to_string(),
        modifiers: modifiers.iter().copied().collect(),
        key,
    }
}

fn super_d() -> HostCombo {
    combo("Show desktop", &[Modifier::Super], Some(Key::D))
}

/// What a tap on `combo`'s button sends when nothing is held.
fn sent(combo: &HostCombo) -> Vec<InputPacket> {
    let mut engine = ComboEngine::new(Bindings::default());
    let mut keyboard = HostKeyboard::default();
    let packets = host_combo(combo, &mut engine, &mut keyboard);
    assert_eq!(engine.host_keys_down().count(), 0);
    assert_eq!(keyboard.modifiers(), Modifiers::NONE);
    packets
}

#[test]
fn saved_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::at(dir.path());
    let mut config = store.load().unwrap();
    assert!(config.settings.host_combos.is_empty());
    let combos = vec![
        super_d(),
        combo("", &[Modifier::Alt], Some(Key::F4)),
        combo("", &[Modifier::Shift, Modifier::Ctrl], Some(Key::T)),
        combo("Start", &[Modifier::Super], None),
        combo("Zoom \"in\"", &[Modifier::Ctrl], Some(Key::Equal)),
    ];
    config.settings.host_combos = combos.clone();
    store.save(&config).unwrap();
    assert_eq!(store.load().unwrap().settings.host_combos, combos);
    let text = std::fs::read_to_string(store.config_path()).unwrap();
    assert!(text.contains("keys = \"Ctrl+Shift+T\""), "{text}");
}

#[test]
fn every_key_is_read_back() {
    for &key in Key::ALL {
        if key.modifier().is_some() {
            continue;
        }
        let mut config = AppConfig::default();
        config.settings.host_combos = vec![combo("", &Modifier::ALL, Some(key))];
        assert_eq!(AppConfig::from_toml(&config.to_toml()).unwrap(), config);
    }
}

#[test]
fn a_settings_file_from_before_has_none_and_a_wrong_one_says_why() {
    let old = AppConfig::from_toml("[settings]\nfps = 60\n").unwrap();
    assert!(old.settings.host_combos.is_empty());
    for (keys, why) in [("Super+Q+D", "more than one key"), ("Super+Foo", "Foo")] {
        let text = format!("[[settings.host_combos]]\nkeys = \"{keys}\"\n");
        let error = AppConfig::from_toml(&text).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
}

#[test]
fn its_keys_go_down_in_order_and_up_in_reverse() {
    let meta = Modifiers::META;
    assert_eq!(
        sent(&super_d()),
        [
            key_packet(HostKey::LeftSuper, true, meta),
            key_packet(HostKey::D, true, meta),
            key_packet(HostKey::D, false, meta),
            key_packet(HostKey::LeftSuper, false, Modifiers::NONE),
        ]
    );
    let (ctrl, both) = (Modifiers::CTRL, Modifiers::CTRL | Modifiers::SHIFT);
    assert_eq!(
        sent(&combo("", &[Modifier::Shift, Modifier::Ctrl], Some(Key::T))),
        [
            key_packet(HostKey::LeftCtrl, true, ctrl),
            key_packet(HostKey::LeftShift, true, both),
            key_packet(HostKey::T, true, both),
            key_packet(HostKey::T, false, both),
            key_packet(HostKey::LeftShift, false, ctrl),
            key_packet(HostKey::LeftCtrl, false, Modifiers::NONE),
        ]
    );
    // Super alone.
    assert_eq!(
        sent(&combo("", &[Modifier::Super], None)),
        [
            key_packet(HostKey::LeftSuper, true, meta),
            key_packet(HostKey::LeftSuper, false, Modifiers::NONE),
        ]
    );
}

/// The Host's packets of the engine's outputs; no local action may be among them.
fn packets(outputs: Vec<Output>, keyboard: &mut HostKeyboard) -> Vec<InputPacket> {
    outputs
        .into_iter()
        .map(|output| match output {
            Output::Host(event) => keyboard.engine_event(event).unwrap(),
            Output::Action(action) => panic!("{action:?}"),
        })
        .collect()
}

#[test]
fn the_prefix_and_its_digit_send_it_once() {
    let mut engine = ComboEngine::new(Bindings::default());
    let mut keyboard = HostKeyboard::default();
    let chord = super_d().keys();
    assert_eq!(engine.key_for_chord(Key::Digit0, &chord), None, "no prefix");
    for key in [Key::LeftCtrl, Key::LeftAlt, Key::LeftShift] {
        let down = engine.key(KeyEvent::down(key));
        packets(down, &mut keyboard);
    }
    let outputs = engine.key_for_chord(Key::Digit0, &chord).unwrap();
    let got = packets(outputs, &mut keyboard);
    // The prefix is let go on the Host first, or it would get Ctrl+Alt+Shift+Super+D.
    assert_eq!(got.len(), 3 + 4);
    assert_eq!(got[3..], sent(&super_d()));
    // Held on, the digit repeats; then everything is let go. The Host hears none of it.
    assert_eq!(engine.key_for_chord(Key::Digit0, &chord), None);
    assert!(engine.key(KeyEvent::down(Key::Digit0)).is_empty());
    for key in [Key::Digit0, Key::LeftCtrl, Key::LeftAlt, Key::LeftShift] {
        assert!(engine.key(KeyEvent::up(key)).is_empty());
    }
    // The digit types again after.
    assert_eq!(engine.key(KeyEvent::down(Key::Digit0)).len(), 1);
}

#[test]
fn digits_count_down_from_0_and_leave_the_taken_ones() {
    let none = HostCommands::default();
    let plain = Bindings::default();
    let first = [Some(Key::Digit0), Some(Key::Digit9), Some(Key::Digit8)];
    assert_eq!(chord_keys(3, &plain, &none), first);
    assert_eq!(
        chord_keys(11, &plain, &none)[9..],
        [Some(Key::Digit1), None]
    );
    // A Host's own commands take 1 and 2: the combos' digits do not move.
    let commands = HostCommands::new(
        (0..2)
            .map(|index| HostCommand {
                index,
                name: format!("Command {index}"),
            })
            .collect(),
    );
    assert_eq!(chord_keys(3, &plain, &commands), first);
    assert_eq!(
        chord_keys(9, &plain, &commands)[7..],
        [Some(Key::Digit3), None]
    );
    let bound = lumen_input::InputConfig::from_toml_str("[combos]\nstats = \"9\"\n").unwrap();
    assert_eq!(
        chord_keys(2, &bound.combos, &none),
        [Some(Key::Digit0), Some(Key::Digit8)]
    );
}
