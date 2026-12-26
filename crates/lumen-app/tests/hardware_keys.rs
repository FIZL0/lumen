//! Which keys of an iPad's hardware keyboard go to the Host as key presses, and which stay text.

use lumen_app::hardware_keys::{HardwareKeys, KeyChange, from_hid};
use lumen_app::soft_keyboard::{self, SoftKey};
use winit::keyboard::KeyCode as K;

const DOWN: bool = true;
const UP: bool = false;

/// Presses and releases in order: whether each was taken, and what the Host is sent.
fn run(keys: &mut HardwareKeys, steps: &[KeyChange]) -> (Vec<bool>, Vec<KeyChange>) {
    let mut out = Vec::new();
    let taken = steps
        .iter()
        .map(|&(code, down)| {
            if down {
                keys.press(code, &mut out)
            } else {
                keys.release(code, &mut out)
            }
        })
        .collect();
    (taken, out)
}

#[test]
fn keys_that_type_nothing_are_pressed_and_released() {
    for code in [K::Tab, K::Escape, K::ArrowUp, K::F5, K::Delete, K::Home] {
        let steps = [(code, DOWN), (code, UP)];
        let (taken, out) = run(&mut HardwareKeys::default(), &steps);
        assert_eq!(taken, [true, true], "{code:?}");
        assert_eq!(out, steps, "{code:?}");
    }
}

#[test]
fn letters_return_and_backspace_stay_text() {
    for code in [K::KeyH, K::Digit1, K::Space, K::Enter, K::Backspace, K::Numpad5] {
        let (taken, out) = run(&mut HardwareKeys::default(), &[(code, DOWN), (code, UP)]);
        assert_eq!(taken, [false, false], "{code:?}");
        assert!(out.is_empty(), "{code:?}");
    }
    // Shift and Alt with a letter only choose the character.
    for modifier in [K::ShiftLeft, K::AltRight] {
        let steps = [(modifier, DOWN), (K::KeyH, DOWN), (K::KeyH, UP), (modifier, UP)];
        let (taken, out) = run(&mut HardwareKeys::default(), &steps);
        assert_eq!(taken, [false; 4]);
        assert!(out.is_empty());
    }
}

#[test]
fn a_ctrl_chord_is_four_key_changes() {
    let steps = [(K::ControlLeft, DOWN), (K::KeyC, DOWN), (K::KeyC, UP), (K::ControlLeft, UP)];
    let (taken, out) = run(&mut HardwareKeys::default(), &steps);
    assert_eq!(taken, [false, true, true, false]);
    assert_eq!(out, steps);
    // Ctrl let go first: the letter's release still goes to the Host.
    let steps = [(K::ControlLeft, DOWN), (K::KeyC, DOWN), (K::ControlLeft, UP), (K::KeyC, UP)];
    assert_eq!(run(&mut HardwareKeys::default(), &steps).1, steps);
}

#[test]
fn shift_goes_along_with_a_taken_key_and_is_lifted_before_text() {
    let mut keys = HardwareKeys::default();
    let (_, out) = run(&mut keys, &[(K::ShiftLeft, DOWN), (K::Tab, DOWN), (K::Tab, UP)]);
    assert_eq!(out, [(K::ShiftLeft, DOWN), (K::Tab, DOWN), (K::Tab, UP)]);
    // Still held, now with a letter.
    let (taken, out) = run(&mut keys, &[(K::KeyH, DOWN), (K::KeyH, UP), (K::ShiftLeft, UP)]);
    assert_eq!(taken, [false; 3]);
    assert_eq!(out, [(K::ShiftLeft, UP)]);
    // Shift+Return keeps its Shift.
    let steps = [(K::ShiftLeft, DOWN), (K::Enter, DOWN), (K::Enter, UP), (K::ShiftLeft, UP)];
    assert_eq!(run(&mut keys, &steps).1, steps);
}

#[test]
fn every_modifier_of_the_key_combo_prefix_is_down_at_once() {
    let (_, out) = run(
        &mut HardwareKeys::default(),
        &[(K::ShiftLeft, DOWN), (K::AltLeft, DOWN), (K::ControlLeft, DOWN)],
    );
    assert_eq!(out.len(), 3, "{out:?}");
}

#[test]
fn command_chords_stay_with_ios() {
    let steps = [
        (K::SuperLeft, DOWN),
        (K::KeyV, DOWN),
        (K::KeyV, UP),
        (K::Tab, DOWN),
        (K::Tab, UP),
        (K::SuperLeft, UP),
    ];
    let mut keys = HardwareKeys::default();
    let (taken, out) = run(&mut keys, &steps);
    assert_eq!(taken, [false; 6]);
    assert!(out.is_empty());
    assert!(keys.press(K::Tab, &mut Vec::new()), "Command is up again");
}

#[test]
fn nothing_stays_down_when_the_keyboard_is_lost() {
    let mut keys = HardwareKeys::default();
    let held = [(K::SuperRight, DOWN), (K::SuperRight, UP), (K::ControlLeft, DOWN), (K::ArrowUp, DOWN)];
    run(&mut keys, &held);
    run(&mut keys, &[(K::SuperLeft, DOWN)]);
    let mut out = Vec::new();
    keys.release_all(&mut out);
    assert_eq!(out, [(K::ArrowUp, UP), (K::ControlLeft, UP)]);
    // A late release says nothing more, and neither Ctrl nor Command is held any longer.
    let (taken, out) = run(&mut keys, &[(K::ArrowUp, UP), (K::KeyH, DOWN)]);
    assert_eq!(taken, [false, false]);
    assert!(out.is_empty());
}

#[test]
fn hid_usages_are_the_right_keys() {
    let known = [
        (0x04, K::KeyA),
        (0x06, K::KeyC),
        (0x1D, K::KeyZ),
        (0x1E, K::Digit1),
        (0x27, K::Digit0),
        (0x29, K::Escape),
        (0x2B, K::Tab),
        (0x3A, K::F1),
        (0x45, K::F12),
        (0x4F, K::ArrowRight),
        (0x50, K::ArrowLeft),
        (0x51, K::ArrowDown),
        (0x52, K::ArrowUp),
        (0x59, K::Numpad1),
        (0x62, K::Numpad0),
        (0x68, K::F13),
        (0x73, K::F24),
        (0xE0, K::ControlLeft),
        (0xE7, K::SuperRight),
    ];
    for (usage, code) in known {
        assert_eq!(from_hid(usage), Some(code), "{usage:#x}");
    }
    // Caps Lock and Num Lock are in the text already.
    for usage in [0x00, 0x39, 0x53, 0x74, 0xE8, u16::MAX] {
        assert_eq!(from_hid(usage), None, "{usage:#x}");
    }
}

#[test]
fn keys_are_taken_only_in_a_stream_and_let_go_at_its_end() {
    // No Stream: lumen's own text fields get every key.
    assert!(!soft_keyboard::hardware_key(0x2B, DOWN));
    assert!(soft_keyboard::drain().is_empty());
    soft_keyboard::want_hardware_keys(true);
    assert!(soft_keyboard::hardware_key(0x52, DOWN));
    soft_keyboard::want_hardware_keys(false);
    assert!(!soft_keyboard::hardware_key(0x52, UP));
    let key = |pressed| SoftKey::Key {
        code: K::ArrowUp,
        pressed,
    };
    assert_eq!(soft_keyboard::drain(), [key(DOWN), key(UP)]);
}
