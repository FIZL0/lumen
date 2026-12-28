//! The fullscreen Key combo works outside a Stream too, on the Host list (F85).

use lumen_app::more_settings::{PrefixChoice, with_prefix};
use lumen_app::shell::actions::is_fullscreen_combo;
use lumen_input::{Bindings, InputConfig};
use winit::keyboard::{KeyCode, ModifiersState};

fn prefix() -> ModifiersState {
    ModifiersState::CONTROL | ModifiersState::ALT | ModifiersState::SHIFT
}

#[test]
fn the_default_key_combo_is_taken_on_the_host_list() {
    assert!(is_fullscreen_combo(&Bindings::default(), prefix(), KeyCode::KeyX));
}

#[test]
fn typing_and_other_modifiers_are_left_to_the_text_fields() {
    let bindings = Bindings::default();
    for held in [
        ModifiersState::empty(),
        ModifiersState::SHIFT,
        ModifiersState::CONTROL,
        ModifiersState::CONTROL | ModifiersState::ALT,
        prefix() | ModifiersState::SUPER,
    ] {
        assert!(!is_fullscreen_combo(&bindings, held, KeyCode::KeyX), "{held:?}");
    }
}

#[test]
fn the_other_key_combos_do_nothing_on_the_host_list() {
    for code in [KeyCode::KeyQ, KeyCode::KeyZ, KeyCode::KeyS, KeyCode::Delete, KeyCode::Numpad5] {
        assert!(!is_fullscreen_combo(&Bindings::default(), prefix(), code), "{code:?}");
    }
}

#[test]
fn it_follows_the_bindings_file_and_the_prefix_setting() {
    let file = |text: &str| InputConfig::from_toml_str(text).expect("bindings").combos;

    let moved = file("[combos]\nfullscreen = \"F11\"\n");
    assert!(is_fullscreen_combo(&moved, prefix(), KeyCode::F11));
    assert!(!is_fullscreen_combo(&moved, prefix(), KeyCode::KeyX));

    let unbound = file("[combos]\nfullscreen = \"none\"\n");
    assert!(!is_fullscreen_combo(&unbound, prefix(), KeyCode::KeyX));

    let short = with_prefix(&Bindings::default(), Some(PrefixChoice::CtrlAlt));
    let ctrl_alt = ModifiersState::CONTROL | ModifiersState::ALT;
    assert!(is_fullscreen_combo(&short, ctrl_alt, KeyCode::KeyX));
    assert!(!is_fullscreen_combo(&short, prefix(), KeyCode::KeyX));
}
