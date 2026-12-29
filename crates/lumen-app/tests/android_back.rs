//! Android's system Back during a Stream opens the Edge menu, and Back again closes it (B139).

use lumen_app::shell::system_back::{BackStep, Open, is_system_back, step};
use winit::event::ElementState::{Pressed, Released};
use winit::keyboard::{Key, KeyCode, NamedKey, NativeKeyCode, PhysicalKey};

/// Android's KEYCODE_BACK, as winit gives it: no physical key code, only the logical key.
const BACK: PhysicalKey = PhysicalKey::Unidentified(NativeKeyCode::Android(4));

const MENU: Open = Open {
    edge_menu: true,
    end_confirm: false,
    question: false,
    leaving: false,
};

#[test]
fn the_system_back_is_known_by_its_logical_key() {
    let back = Key::Named(NamedKey::BrowserBack);
    assert!(is_system_back(BACK, &back));
    // A keyboard's own browser Back key is the Host's.
    assert!(!is_system_back(
        PhysicalKey::Code(KeyCode::BrowserBack),
        &back
    ));
    // Other keys without a physical key code are not Back.
    assert!(!is_system_back(BACK, &Key::Named(NamedKey::BrowserHome)));
}

#[test]
fn back_opens_the_edge_menu_and_back_again_closes_it() {
    assert_eq!(
        step(Pressed, false, Open::default()),
        Some(BackStep::OpenEdgeMenu)
    );
    assert_eq!(step(Pressed, false, MENU), Some(BackStep::CloseEdgeMenu));
}

#[test]
fn a_release_or_a_held_back_does_nothing() {
    for open in [Open::default(), MENU] {
        assert_eq!(step(Released, false, open), None);
        assert_eq!(step(Pressed, true, open), None);
    }
}

#[test]
fn back_cancels_a_question_first() {
    let end = Open {
        end_confirm: true,
        ..MENU
    };
    assert_eq!(step(Pressed, false, end), Some(BackStep::CancelEnd));
    let command = Open {
        question: true,
        ..MENU
    };
    assert_eq!(
        step(Pressed, false, command),
        Some(BackStep::CancelQuestion)
    );
}

#[test]
fn back_does_nothing_while_the_stream_ends() {
    let ending = Open {
        leaving: true,
        ..Open::default()
    };
    assert_eq!(step(Pressed, false, ending), None);
}
