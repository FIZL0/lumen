//! Key combo engine: prefix + key actions, pass-through while grabbed, stuck-key release when grab drops,
//! TOML overrides and their errors, and the touch gesture map.

use lumen_input::bindings::DEFAULT_KEYS;
use lumen_input::{
    Action, Bindings, ComboEngine, ConfigError, Gesture, GestureMap, InputConfig, Key, KeyEvent, Modifier,
    MouseButton, Output, TouchCommand,
};

fn down(k: Key) -> KeyEvent {
    KeyEvent::down(k)
}
fn up(k: Key) -> KeyEvent {
    KeyEvent::up(k)
}
fn host_down(k: Key) -> Output {
    Output::Host(KeyEvent::down(k))
}
fn host_up(k: Key) -> Output {
    Output::Host(KeyEvent::up(k))
}

/// Feed events and collect every output.
fn feed(engine: &mut ComboEngine, events: &[KeyEvent]) -> Vec<Output> {
    events.iter().flat_map(|&e| engine.key(e)).collect()
}

fn hold_prefix(engine: &mut ComboEngine) -> Vec<Output> {
    feed(engine, &[down(Key::LeftCtrl), down(Key::LeftAlt), down(Key::LeftShift)])
}

fn actions(out: &[Output]) -> Vec<Action> {
    out.iter()
        .filter_map(|o| match o {
            Output::Action(a) => Some(*a),
            _ => None,
        })
        .collect()
}

// --- Prefix + key runs actions. ---

#[test]
fn every_default_combo_runs_its_action() {
    for (action, key) in DEFAULT_KEYS {
        let mut e = ComboEngine::new(Bindings::default());
        let out = hold_prefix(&mut e);
        assert_eq!(out, vec![host_down(Key::LeftCtrl), host_down(Key::LeftAlt), host_down(Key::LeftShift)]);
        let out = e.key(down(key));
        // The Host first gets its held modifiers released (last pressed first), so the prefix never sticks.
        assert_eq!(&out[..3], &[host_up(Key::LeftShift), host_up(Key::LeftAlt), host_up(Key::LeftCtrl)]);
        if action == Action::SendCtrlAltDel {
            assert_eq!(
                &out[3..],
                &[
                    host_down(Key::LeftCtrl),
                    host_down(Key::LeftAlt),
                    host_down(Key::Delete),
                    host_up(Key::Delete),
                    host_up(Key::LeftAlt),
                    host_up(Key::LeftCtrl),
                ]
            );
        } else {
            assert_eq!(actions(&out), vec![action], "{key}");
            assert_eq!(out.len(), 4, "{key}: the combo key itself is not sent: {out:?}");
        }
        // Releasing everything afterwards sends nothing: the Host already has every key up.
        let out = feed(&mut e, &[up(key), up(Key::LeftShift), up(Key::LeftAlt), up(Key::LeftCtrl)]);
        assert_eq!(out, vec![], "{key}");
        assert_eq!(e.host_keys_down().count(), 0);
    }
}

#[test]
fn right_hand_modifiers_count_and_order_does_not_matter() {
    let mut e = ComboEngine::new(Bindings::default());
    feed(&mut e, &[down(Key::RightShift), down(Key::RightCtrl), down(Key::LeftAlt)]);
    assert_eq!(actions(&e.key(down(Key::Q))), vec![Action::Quit]);
}

#[test]
fn partial_or_extra_modifiers_do_not_trigger() {
    let mut e = ComboEngine::new(Bindings::default());
    let out = feed(&mut e, &[down(Key::LeftCtrl), down(Key::LeftAlt), down(Key::Q)]);
    assert_eq!(out.last(), Some(&host_down(Key::Q)), "Ctrl+Alt+Q goes to the Host");
    feed(&mut e, &[up(Key::Q)]);

    e.set_grabbed(true);
    feed(&mut e, &[down(Key::LeftShift), down(Key::LeftSuper)]);
    assert_eq!(e.key(down(Key::Q)), vec![host_down(Key::Q)], "Super on top of the prefix is not the prefix");
}

#[test]
fn unbound_key_with_prefix_goes_to_host() {
    let mut e = ComboEngine::new(Bindings::default());
    hold_prefix(&mut e);
    assert_eq!(e.key(down(Key::J)), vec![host_down(Key::J)]);
    assert_eq!(e.key(up(Key::J)), vec![host_up(Key::J)]);
}

#[test]
fn key_repeat_fires_a_combo_once() {
    let mut e = ComboEngine::new(Bindings::default());
    hold_prefix(&mut e);
    assert_eq!(actions(&e.key(down(Key::S))), vec![Action::ToggleStats]);
    assert_eq!(e.key(down(Key::S)), vec![]);
    assert_eq!(e.key(down(Key::S)), vec![]);
    assert_eq!(e.key(up(Key::S)), vec![]);
    // Pressed again while the prefix is still held: runs again.
    assert_eq!(actions(&e.key(down(Key::S))), vec![Action::ToggleStats]);
}

// --- Input grab. ---

#[test]
fn toggle_grab_combo_switches_grab_and_tells_the_caller() {
    let mut e = ComboEngine::new(Bindings::default());
    assert!(!e.is_grabbed());
    hold_prefix(&mut e);
    assert_eq!(actions(&e.key(down(Key::Z))), vec![Action::ToggleGrab]);
    assert!(e.is_grabbed());
    e.key(up(Key::Z));
    assert_eq!(actions(&e.key(down(Key::Z))), vec![Action::ToggleGrab]);
    assert!(!e.is_grabbed());
}

#[test]
fn while_grabbed_super_and_alt_tab_pass_to_host() {
    let mut e = ComboEngine::new(Bindings::default());
    assert_eq!(e.set_grabbed(true), vec![]);
    let out = feed(
        &mut e,
        &[down(Key::LeftSuper), up(Key::LeftSuper), down(Key::LeftAlt), down(Key::Tab), up(Key::Tab), up(Key::LeftAlt)],
    );
    assert_eq!(
        out,
        vec![
            host_down(Key::LeftSuper),
            host_up(Key::LeftSuper),
            host_down(Key::LeftAlt),
            host_down(Key::Tab),
            host_up(Key::Tab),
            host_up(Key::LeftAlt),
        ]
    );
    // Alt+F4, Ctrl+Esc, Super+D: all to the Host.
    for combo in [[Key::LeftAlt, Key::F4], [Key::LeftCtrl, Key::Escape], [Key::RightSuper, Key::D]] {
        let out = feed(&mut e, &[down(combo[0]), down(combo[1]), up(combo[1]), up(combo[0])]);
        assert_eq!(out.len(), 4);
        assert!(out.iter().all(|o| matches!(o, Output::Host(_))));
    }
}

#[test]
fn without_grab_super_stays_local_and_other_keys_go_to_host() {
    let mut e = ComboEngine::new(Bindings::default());
    assert_eq!(feed(&mut e, &[down(Key::LeftSuper), up(Key::LeftSuper)]), vec![]);
    assert_eq!(feed(&mut e, &[down(Key::A), up(Key::A)]), vec![host_down(Key::A), host_up(Key::A)]);
}

#[test]
fn grab_dropping_releases_every_held_key() {
    let mut e = ComboEngine::new(Bindings::default());
    e.set_grabbed(true);
    feed(&mut e, &[down(Key::LeftSuper), down(Key::LeftAlt), down(Key::Tab), down(Key::W)]);
    let out = e.set_grabbed(false);
    assert_eq!(out, vec![host_up(Key::W), host_up(Key::Tab), host_up(Key::LeftAlt), host_up(Key::LeftSuper)]);
    // The later physical releases send nothing more.
    assert_eq!(feed(&mut e, &[up(Key::W), up(Key::Tab), up(Key::LeftAlt), up(Key::LeftSuper)]), vec![]);
}

#[test]
fn ungrab_by_combo_releases_keys_held_with_it() {
    let mut e = ComboEngine::new(Bindings::default());
    e.set_grabbed(true);
    feed(&mut e, &[down(Key::LeftSuper)]);
    e.key(up(Key::LeftSuper));
    feed(&mut e, &[down(Key::W)]); // held during the combo
    hold_prefix(&mut e);
    let out = e.key(down(Key::Z));
    for k in [Key::W, Key::LeftCtrl, Key::LeftAlt, Key::LeftShift] {
        assert!(out.contains(&host_up(k)), "{k} released: {out:?}");
    }
    assert_eq!(actions(&out), vec![Action::ToggleGrab]);
    assert!(!e.is_grabbed());
    assert_eq!(e.host_keys_down().count(), 0);
    assert_eq!(feed(&mut e, &[up(Key::W), up(Key::Z)]), vec![]);
}

#[test]
fn focus_loss_releases_held_keys() {
    let mut e = ComboEngine::new(Bindings::default());
    feed(&mut e, &[down(Key::LeftCtrl), down(Key::C)]);
    let out = e.focus_lost();
    assert_eq!(out.len(), 2);
    assert!(out.contains(&host_up(Key::LeftCtrl)) && out.contains(&host_up(Key::C)));
    assert_eq!(feed(&mut e, &[up(Key::C), up(Key::LeftCtrl)]), vec![]);
}

#[test]
fn gesture_actions_go_through_the_same_engine() {
    let mut e = ComboEngine::new(Bindings::default());
    let map = GestureMap::default();
    assert_eq!(map.resolve(Gesture::TwoFingerTap), Some(TouchCommand::Click(MouseButton::Right)));
    let Some(TouchCommand::Action(action)) = map.resolve(Gesture::ThreeFingerSwipeUp) else {
        panic!("three-finger swipe up runs an action");
    };
    assert_eq!(e.run_action(action), vec![Output::Action(Action::ToggleStats)]);
    assert_eq!(e.run_action(Action::ToggleGrab), vec![Output::Action(Action::ToggleGrab)]);
    assert!(e.is_grabbed());
}

// --- TOML bindings. ---

#[test]
fn empty_or_missing_file_gives_defaults() {
    assert_eq!(InputConfig::from_toml_str("").unwrap(), InputConfig::default());
    let missing = std::path::Path::new("/nonexistent/lumen/bindings.toml");
    assert_eq!(InputConfig::load(missing).unwrap(), InputConfig::default());
    let d = Bindings::default();
    assert_eq!(d.prefix().iter().copied().collect::<Vec<_>>(), vec![Modifier::Ctrl, Modifier::Alt, Modifier::Shift]);
}

#[test]
fn toml_overrides_keys_prefix_and_gestures() {
    let cfg = InputConfig::from_toml_str(
        r#"
        [combos]
        prefix = ["ctrl", "super"]
        stats = "O"
        portrait = "none"
        fullscreen = "f11"

        [gestures]
        three_finger_tap = "quit"
        two_finger_tap = "middle_click"
        three_finger_swipe_left = "none"
        "#,
    )
    .unwrap();
    let b = &cfg.combos;
    assert_eq!(b.prefix().iter().copied().collect::<Vec<_>>(), vec![Modifier::Ctrl, Modifier::Super]);
    assert_eq!(b.action_for(Key::O), Some(Action::ToggleStats));
    assert_eq!(b.action_for(Key::S), None, "S no longer bound");
    assert_eq!(b.key_for(Action::TogglePortrait), None);
    assert_eq!(b.key_for(Action::ToggleFullscreen), Some(Key::F11));
    assert_eq!(b.key_for(Action::Quit), Some(Key::Q), "untouched actions keep defaults");
    assert_eq!(cfg.gestures.resolve(Gesture::ThreeFingerTap), Some(TouchCommand::Action(Action::Quit)));
    assert_eq!(cfg.gestures.resolve(Gesture::TwoFingerTap), Some(TouchCommand::Click(MouseButton::Middle)));
    assert_eq!(cfg.gestures.resolve(Gesture::ThreeFingerSwipeLeft), None);

    // The engine follows the new prefix.
    let mut e = ComboEngine::new(cfg.combos.clone());
    e.set_grabbed(true);
    feed(&mut e, &[down(Key::LeftCtrl), down(Key::LeftSuper)]);
    assert_eq!(actions(&e.key(down(Key::O))), vec![Action::ToggleStats]);
}

#[test]
fn conflicting_keys_are_an_error_naming_both_actions() {
    let err = InputConfig::from_toml_str("[combos]\nstats = \"Z\"\n").unwrap_err();
    assert!(matches!(
        err,
        ConfigError::Conflict { key: Key::Z, first: Action::ToggleGrab, second: Action::ToggleStats }
    ));
    let msg = err.to_string();
    assert!(msg.contains("Z") && msg.contains("toggle_grab") && msg.contains("stats"), "{msg}");
}

#[test]
fn unknown_names_give_clear_errors() {
    let cases: [(&str, &str); 7] = [
        ("[combos]\nstats = \"Blorp\"\n", "unknown key name \"Blorp\" for stats"),
        ("[combos]\nteleport = \"T\"\n", "unknown action \"teleport\""),
        ("[combos]\nprefix = [\"Ctrl\", \"Hyper\"]\n", "unknown modifier \"Hyper\""),
        ("[keys]\nquit = \"Q\"\n", "unknown section [keys]"),
        ("[gestures]\nfour_finger_tap = \"quit\"\n", "unknown gesture \"four_finger_tap\""),
        ("[gestures]\ntwo_finger_tap = \"explode\"\n", "unknown action \"explode\""),
        ("[combos]\nquit = 5\n", "quit must be a string"),
    ];
    for (toml, expected) in cases {
        let msg = InputConfig::from_toml_str(toml).unwrap_err().to_string();
        assert!(msg.contains(expected), "{toml:?}: {msg}");
    }
    // The unknown-action error lists the valid names.
    let msg = InputConfig::from_toml_str("[combos]\nteleport = \"T\"\n").unwrap_err().to_string();
    assert!(msg.contains("toggle_grab") && msg.contains("ctrl_alt_del"), "{msg}");
    assert!(matches!(InputConfig::from_toml_str("[combos"), Err(ConfigError::Toml(_))));
}

#[test]
fn invalid_bindings_are_refused() {
    let err = InputConfig::from_toml_str("[combos]\nquit = \"LeftShift\"\n").unwrap_err();
    assert!(matches!(err, ConfigError::ModifierAsComboKey { action: Action::Quit, key: Key::LeftShift }));
    let err = InputConfig::from_toml_str("[combos]\nprefix = []\n").unwrap_err();
    assert!(matches!(err, ConfigError::EmptyPrefix));
    let err = InputConfig::from_toml_str("[combos]\ntoggle_grab = \"none\"\n").unwrap_err();
    assert!(matches!(err, ConfigError::GrabUnbound), "{err}");
}

#[test]
fn key_names_round_trip() {
    for &k in Key::ALL {
        assert_eq!(k.name().parse::<Key>().unwrap(), k);
    }
    assert_eq!("esc".parse::<Key>().unwrap(), Key::Escape);
    assert_eq!("del".parse::<Key>().unwrap(), Key::Delete);
    for a in Action::ALL {
        assert_eq!(a.name().parse::<Action>().unwrap(), a);
    }
}

// --- Key repeat after keys were released on the Host (F6a). ---

#[test]
fn repeat_after_grab_drop_does_not_press_the_key_again() {
    let mut e = ComboEngine::new(Bindings::default());
    e.set_grabbed(true);
    feed(&mut e, &[down(Key::LeftAlt), down(Key::W)]);
    e.set_grabbed(false);
    // Still held: the platform keeps sending repeats, which must not reach the Host.
    assert_eq!(feed(&mut e, &[down(Key::W), down(Key::W), down(Key::LeftAlt)]), vec![]);
    assert_eq!(e.host_keys_down().count(), 0);
    assert_eq!(feed(&mut e, &[up(Key::W), up(Key::LeftAlt)]), vec![]);
    // A fresh press after the release goes to the Host again.
    assert_eq!(e.key(down(Key::W)), vec![host_down(Key::W)]);
}

#[test]
fn prefix_repeat_after_a_combo_does_not_press_modifiers_again() {
    let mut e = ComboEngine::new(Bindings::default());
    hold_prefix(&mut e);
    let out = e.key(down(Key::S));
    assert_eq!(actions(&out), vec![Action::ToggleStats]);
    // Windows repeats held modifiers; the Host already got their key-ups.
    assert_eq!(feed(&mut e, &[down(Key::LeftShift), down(Key::LeftShift)]), vec![]);
    assert_eq!(e.host_keys_down().count(), 0);
    // The prefix is still held, so another combo still runs.
    assert_eq!(actions(&e.key(down(Key::X))), vec![Action::ToggleFullscreen]);
}

#[test]
fn names_in_the_file_ignore_case() {
    let cfg = InputConfig::from_toml_str(
        "[combos]\nStats = \"o\"\nprefix = [\"ctrl\", \"ALT\"]\n[gestures]\nTwo_Finger_Tap = \"Middle_Click\"\nthree_finger_tap = \"QUIT\"\n",
    )
    .unwrap();
    assert_eq!(cfg.combos.key_for(Action::ToggleStats), Some(Key::O));
    assert_eq!(cfg.gestures.resolve(Gesture::TwoFingerTap), Some(TouchCommand::Click(MouseButton::Middle)));
    assert_eq!(cfg.gestures.resolve(Gesture::ThreeFingerTap), Some(TouchCommand::Action(Action::Quit)));
}

#[test]
fn one_action_given_twice_is_an_error() {
    let err = InputConfig::from_toml_str("[combos]\nstats = \"O\"\nSTATS = \"P\"\n").unwrap_err();
    assert!(matches!(err, ConfigError::DuplicateAction(Action::ToggleStats)), "{err}");
    let err = Bindings::new(
        [Modifier::Ctrl],
        [(Action::ToggleGrab, Some(Key::Z)), (Action::Quit, Some(Key::Q)), (Action::Quit, Some(Key::W))],
    )
    .unwrap_err();
    assert!(matches!(err, ConfigError::DuplicateAction(Action::Quit)), "{err}");
    assert!(err.to_string().contains("quit is given more than once"), "{err}");
}

// --- Key repeat as each OS delivers it (T18). ---
//
// The shapes below are what each platform's keyboard layer hands the engine while keys are held; the real
// per-OS wiring is lumen-app's (F10, F13). Key-repeat always arrives as more presses with no release between
// them. On Windows the last key pressed repeats (WM_KEYDOWN), modifiers included, until another key goes down;
// on macOS modifiers never repeat (flagsChanged, which the platform layer turns into presses and releases);
// on Linux (Wayland, and X11 with detectable auto-repeat) xkb marks modifiers as non-repeating.

/// Repeats `n` extra presses of `k` (key-repeat while held).
fn repeats(k: Key, n: usize) -> Vec<KeyEvent> {
    vec![down(k); n]
}

/// For every key the Host was told about, the last thing it heard is a key-up.
fn assert_host_balanced(e: &ComboEngine, out: &[Output]) {
    assert_eq!(e.host_keys_down().count(), 0, "engine still holds keys on the Host");
    let mut last = std::collections::BTreeMap::new();
    for o in out {
        if let Output::Host(ev) = o {
            last.insert(ev.key, ev.pressed);
        }
    }
    for (k, pressed) in last {
        assert!(!pressed, "{k:?} left down on the Host");
    }
}

/// Prefix held while its modifiers repeat as on Windows, then the combo key held and repeating.
fn windows_combo(key: Key) -> Vec<KeyEvent> {
    let mut ev = vec![down(Key::LeftCtrl)];
    ev.extend(repeats(Key::LeftCtrl, 3));
    ev.push(down(Key::LeftAlt));
    ev.extend(repeats(Key::LeftAlt, 2));
    ev.push(down(Key::LeftShift));
    ev.extend(repeats(Key::LeftShift, 2));
    ev.push(down(key));
    ev.extend(repeats(key, 4));
    ev.extend([up(key), up(Key::LeftShift), up(Key::LeftAlt), up(Key::LeftCtrl)]);
    ev
}

#[test]
fn windows_repeat_runs_a_combo_once_and_leaves_nothing_down() {
    let mut e = ComboEngine::new(Bindings::default());
    let out = feed(&mut e, &windows_combo(Key::X));
    assert_eq!(actions(&out), vec![Action::ToggleFullscreen]);
    // Modifier repeats before the combo key reach the Host as presses (as typing repeat does)...
    let first_action = out.iter().position(|o| matches!(o, Output::Action(_))).unwrap();
    assert!(out[..first_action].iter().all(|o| matches!(o, Output::Host(_))));
    // ...the Host then gets the prefix's key-ups, last pressed first, and nothing after the action.
    assert_eq!(
        out[first_action - 3..first_action],
        [host_up(Key::LeftShift), host_up(Key::LeftAlt), host_up(Key::LeftCtrl)]
    );
    assert_eq!(out.len(), first_action + 1);
    assert!(!out.contains(&host_down(Key::X)));
    assert_host_balanced(&e, &out);
}

#[test]
fn windows_repeat_of_toggle_grab_toggles_once() {
    let mut e = ComboEngine::new(Bindings::default());
    let out = feed(&mut e, &windows_combo(Key::Z));
    assert_eq!(actions(&out), vec![Action::ToggleGrab]);
    assert!(e.is_grabbed());
    assert_host_balanced(&e, &out);
}

#[test]
fn macos_repeat_without_modifier_repeat_runs_a_combo_once() {
    let mut e = ComboEngine::new(Bindings::default());
    let mut ev = vec![down(Key::LeftCtrl), down(Key::LeftAlt), down(Key::LeftShift), down(Key::S)];
    ev.extend(repeats(Key::S, 6));
    ev.extend([up(Key::S), up(Key::LeftCtrl), up(Key::LeftAlt), up(Key::LeftShift)]);
    let out = feed(&mut e, &ev);
    assert_eq!(actions(&out), vec![Action::ToggleStats]);
    assert_host_balanced(&e, &out);
}

#[test]
fn typing_repeat_reaches_the_host_and_ends_with_one_key_up() {
    let mut e = ComboEngine::new(Bindings::default());
    let mut ev = vec![down(Key::A)];
    ev.extend(repeats(Key::A, 5));
    ev.push(up(Key::A));
    let out = feed(&mut e, &ev);
    let mut want = vec![host_down(Key::A); 6];
    want.push(host_up(Key::A));
    assert_eq!(out, want);
}

#[test]
fn windows_alt_tab_with_repeats_while_grabbed_goes_to_the_host_balanced() {
    let mut e = ComboEngine::new(Bindings::default());
    e.set_grabbed(true);
    let mut ev = vec![down(Key::LeftAlt)];
    ev.extend(repeats(Key::LeftAlt, 3));
    ev.push(down(Key::Tab));
    ev.extend(repeats(Key::Tab, 2));
    ev.extend([up(Key::Tab), down(Key::Tab), up(Key::Tab), up(Key::LeftAlt)]);
    let out = feed(&mut e, &ev);
    assert!(actions(&out).is_empty());
    assert_eq!(out.iter().filter(|o| **o == host_down(Key::Tab)).count(), 4);
    assert_host_balanced(&e, &out);
}

#[test]
fn focus_lost_mid_repeat_releases_and_swallows_nothing_later() {
    let mut e = ComboEngine::new(Bindings::default());
    let mut ev = vec![down(Key::LeftShift), down(Key::A)];
    ev.extend(repeats(Key::A, 3));
    feed(&mut e, &ev);
    let out = e.focus_lost();
    assert_eq!(out, vec![host_up(Key::A), host_up(Key::LeftShift)]);
    // Focus back with the key no longer held: a fresh press goes through.
    assert_eq!(e.key(down(Key::A)), vec![host_down(Key::A)]);
    assert_eq!(e.key(up(Key::A)), vec![host_up(Key::A)]);
}

#[test]
fn linux_repeat_without_modifier_repeat_runs_a_combo_once() {
    // Wayland, or X11 with detectable auto-repeat: the combo key repeats, the prefix does not.
    let mut e = ComboEngine::new(Bindings::default());
    let mut ev = vec![down(Key::RightCtrl), down(Key::RightAlt), down(Key::RightShift), down(Key::N)];
    ev.extend(repeats(Key::N, 8));
    ev.extend([up(Key::N), up(Key::RightShift), up(Key::RightAlt), up(Key::RightCtrl)]);
    let out = feed(&mut e, &ev);
    assert_eq!(actions(&out), vec![Action::NextDisplay]);
    assert_host_balanced(&e, &out);
}

#[test]
fn x11_release_press_repeat_pairs_would_run_a_combo_again() {
    // Why the X11 platform layer must turn on detectable auto-repeat (see the combos module docs): without
    // it a held key repeats as release+press pairs, which the engine cannot tell from fresh presses.
    let mut e = ComboEngine::new(Bindings::default());
    hold_prefix(&mut e);
    let ev = [down(Key::X), up(Key::X), down(Key::X), up(Key::X), down(Key::X)];
    assert_eq!(actions(&feed(&mut e, &ev)).len(), 3);
}

#[test]
fn a_file_that_gives_d_to_another_action_still_loads() {
    let b = InputConfig::from_toml_str("[combos]\nstats = \"D\"\n").unwrap().combos;
    assert_eq!(b.action_for(Key::D), Some(Action::ToggleStats));
    assert_eq!(b.key_for(Action::Disconnect), None);
    // Both given by the file: a mistake to report.
    let both = "[combos]\nstats = \"D\"\ndisconnect = \"D\"\n";
    let err = InputConfig::from_toml_str(both).unwrap_err();
    assert!(matches!(err, ConfigError::Conflict { key: Key::D, .. }), "{err}");
}
