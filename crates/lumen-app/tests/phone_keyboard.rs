//! The phone keyboard of option A (docs/ux.md): the ⋯ panel's keys, and the
//! three-finger tap that opens the soft keyboard. And where the keyboard toolbar sits for each keyboard height
//! (its buttons and scrolling are tested where it is drawn, `shell/overlay/extra_keys.rs`).

use lumen_app::keymap::HostKeyboard;
use lumen_app::mobile_keys::{ExtraKey, MobileKeys, MoreKey, NAV_KEYS, more_keys};
use lumen_app::soft_keyboard::toolbar_bottom;
use lumen_input::{Action, Bindings, Gesture, GestureMap, InputConfig, TouchCommand};
use lumen_proto::input::{Key as HostKey, Modifiers, key_packet};

/// What follows the Key combos in the panel.
fn plain_keys() -> Vec<MoreKey> {
    NAV_KEYS
        .map(MoreKey::Nav)
        .into_iter()
        .chain((1..=12).map(MoreKey::F))
        .collect()
}

#[test]
fn more_keys_are_the_persons_combos_then_the_plain_keys() {
    let mut want = vec![
        MoreKey::Combo(Action::Quit),
        MoreKey::Combo(Action::Disconnect),
        MoreKey::Combo(Action::NextDisplay),
        MoreKey::Combo(Action::ToggleStats),
        MoreKey::Combo(Action::PasteAsTyping),
        MoreKey::Combo(Action::SendCtrlAltDel),
        MoreKey::Combo(Action::TogglePortrait),
        MoreKey::Combo(Action::FitPicture),
    ];
    want.extend(plain_keys());
    assert_eq!(more_keys(&Bindings::default()), want);
    let labels: Vec<String> = more_keys(&Bindings::default())
        .iter()
        .map(|k| k.label())
        .collect();
    assert_eq!(
        &labels[..8],
        [
            "End Stream",
            "Disconnect",
            "Next display",
            "Stats",
            "Paste as typing",
            "Ctrl+Alt+Del",
            "Portrait",
            "Fit picture"
        ]
    );
    assert_eq!(labels[15], "F1");
    assert_eq!(labels[26], "F12");
}

#[test]
fn more_keys_follow_the_bindings_file() {
    // Unbound combos have no button; input grab and fullscreen never do on a phone.
    let cfg = InputConfig::from_toml_str(
        "[combos]\nquit = \"none\"\nportrait = \"none\"\nstats = \"O\"\n",
    )
    .unwrap();
    let mut want = vec![
        MoreKey::Combo(Action::Disconnect),
        MoreKey::Combo(Action::NextDisplay),
        MoreKey::Combo(Action::ToggleStats),
        MoreKey::Combo(Action::PasteAsTyping),
        MoreKey::Combo(Action::SendCtrlAltDel),
        MoreKey::Combo(Action::FitPicture),
    ];
    want.extend(plain_keys());
    assert_eq!(more_keys(&cfg.combos), want);
}

#[test]
fn f_keys_send_their_key_with_the_latched_modifier() {
    for n in 1..=12u8 {
        let key = MoreKey::F(n).key().expect("an F-key has a key");
        assert_eq!(key.name(), format!("F{n}"));
    }
    assert_eq!(MoreKey::Combo(Action::Quit).key(), None);

    let mut mk = MobileKeys::new();
    let mut kb = HostKeyboard::default();
    mk.toggle_soft_keyboard();
    mk.press(ExtraKey::Alt, &mut kb);
    let alt = Modifiers::ALT;
    let got = mk.press_more(MoreKey::F(4), &mut kb);
    assert_eq!(got.action, None);
    assert_eq!(
        got.packets,
        [
            key_packet(HostKey::LeftAlt, true, alt),
            key_packet(HostKey::F4, true, alt),
            key_packet(HostKey::F4, false, alt),
            key_packet(HostKey::LeftAlt, false, Modifiers::NONE),
        ]
    );
    assert!(!mk.has_latched());
    // Plain next time.
    let got = mk.press_more(MoreKey::F(5), &mut kb);
    assert_eq!(
        got.packets,
        [
            key_packet(HostKey::F5, true, Modifiers::NONE),
            key_packet(HostKey::F5, false, Modifiers::NONE)
        ]
    );
}

#[test]
fn combo_buttons_run_their_action_and_ctrl_alt_del_is_sent_as_keys() {
    let mut mk = MobileKeys::new();
    let mut kb = HostKeyboard::default();
    mk.toggle_soft_keyboard();
    mk.press(ExtraKey::Ctrl, &mut kb);
    let got = mk.press_more(MoreKey::Combo(Action::ToggleStats), &mut kb);
    assert_eq!(got.action, Some(Action::ToggleStats));
    assert!(got.packets.is_empty());
    assert!(!mk.has_latched(), "a combo button uses up the latch");

    let got = mk.press_more(MoreKey::Combo(Action::SendCtrlAltDel), &mut kb);
    assert_eq!(got.action, None);
    let ca = Modifiers::CTRL | Modifiers::ALT;
    assert_eq!(
        got.packets,
        [
            key_packet(HostKey::LeftCtrl, true, Modifiers::CTRL),
            key_packet(HostKey::LeftAlt, true, ca),
            key_packet(HostKey::Delete, true, ca),
            key_packet(HostKey::Delete, false, ca),
            key_packet(HostKey::LeftAlt, false, Modifiers::CTRL),
            key_packet(HostKey::LeftCtrl, false, Modifiers::NONE),
        ]
    );
    assert_eq!(kb.modifiers(), Modifiers::NONE);
}

#[test]
fn the_more_panel_opens_on_the_docked_toolbar_and_closes_with_the_keyboard() {
    let mut mk = MobileKeys::new();
    assert!(mk.toggle_more(), "the docked toolbar's ⋯ opens the panel");
    assert!(!mk.toggle_more());
    mk.toggle_soft_keyboard();
    assert!(mk.toggle_more());
    assert!(mk.more_shown());
    assert!(!mk.toggle_more());
    assert!(mk.toggle_more());
    mk.toggle_soft_keyboard();
    assert!(!mk.more_shown(), "hiding the keyboard closes the panel");
    mk.toggle_soft_keyboard();
    assert!(
        !mk.more_shown(),
        "and it stays closed when the keyboard comes back"
    );
}

#[test]
fn three_finger_tap_opens_the_keyboard_by_default() {
    let map = GestureMap::default();
    assert_eq!(
        map.resolve(Gesture::ThreeFingerTap),
        Some(TouchCommand::ToggleKeyboard)
    );
    // The bindings file can name it, or give the tap back its middle click.
    let cfg = InputConfig::from_toml_str(
        "[gestures]\nthree_finger_tap = \"middle_click\"\ntwo_finger_tap = \"Keyboard\"\n",
    )
    .unwrap();
    assert_eq!(
        cfg.gestures.resolve(Gesture::ThreeFingerTap),
        Some(TouchCommand::Click(lumen_input::MouseButton::Middle))
    );
    assert_eq!(
        cfg.gestures.resolve(Gesture::TwoFingerTap),
        Some(TouchCommand::ToggleKeyboard)
    );
}

#[test]
fn the_toolbar_ends_at_the_keyboards_top_or_the_safe_area() {
    // A 390x844 phone with a 34 point home indicator, and one with none.
    for (height, with_indicator, without) in [
        (0.0, 810.0, 844.0),
        (291.0, 553.0, 553.0),
        (336.0, 508.0, 508.0),
    ] {
        assert_eq!(toolbar_bottom(844.0, 810.0, height), with_indicator);
        assert_eq!(toolbar_bottom(844.0, 844.0, height), without);
    }
    // A keyboard that has only begun to slide in is still under the safe area's edge.
    assert_eq!(toolbar_bottom(844.0, 810.0, 20.0), 810.0);
}
