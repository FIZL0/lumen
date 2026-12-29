//! The mouse under Input grab (F89): Absolute, the default, leaves the pointer as it is with no grab; Relative locks
//! it to the window and sends how far the mouse moved.

use lumen_app::config::{AppConfig, Settings};
use lumen_app::grab_mouse::GrabMouse;
use lumen_app::more_settings::MouseChoice;
use lumen_proto::input::{mouse_motion_packets, mouse_position_packet};
use lumen_render::{Crop, Filter, Placement, Rotation};

/// A 4:3 picture in a 1920x1080 window.
const PICTURE: Placement = Placement {
    x: 240,
    y: 0,
    width: 1440,
    height: 1080,
    rotation: Rotation::None,
    filter: Filter::Linear,
    crop: Crop::FULL,
    clear: None,
};

fn mouse(on: bool, choice: MouseChoice) -> GrabMouse {
    let mut mouse = GrabMouse::default();
    mouse.set_grab(on, choice);
    mouse
}

#[test]
fn absolute_under_grab_sends_positions_and_no_relative_moves() {
    let mouse = mouse(true, MouseChoice::default());
    assert!(mouse.grabbed());
    assert!(!mouse.locked(), "the pointer can leave the window");
    let at = mouse.moved_to((340.0, 200.0), &PICTURE);
    assert_eq!(at, Some(mouse_position_packet(100, 200, 1440, 1080)));
    assert!(mouse.moved_by(10, -5).is_empty());
}

#[test]
fn relative_under_grab_locks_the_pointer_and_sends_only_relative_moves() {
    let mouse = mouse(true, MouseChoice::Relative);
    assert!(mouse.grabbed());
    assert!(mouse.locked());
    assert_eq!(mouse.moved_to((340.0, 200.0), &PICTURE), None);
    assert_eq!(mouse.moved_by(10, -5), mouse_motion_packets(10, -5));
}

#[test]
fn with_no_grab_the_mouse_is_absolute_whatever_the_choice() {
    for choice in MouseChoice::ALL {
        // Off again after a grab: nothing of it is left.
        let mut mouse = mouse(true, choice);
        mouse.set_grab(false, choice);
        assert!(!mouse.grabbed());
        assert!(!mouse.locked());
        assert!(mouse.moved_to((340.0, 200.0), &PICTURE).is_some());
        assert!(mouse.moved_by(10, -5).is_empty());
    }
}

#[test]
fn a_pointer_beside_the_picture_is_sent_at_its_edge() {
    let mouse = mouse(true, MouseChoice::Absolute);
    let left = mouse.moved_to((10.0, 50.0), &PICTURE);
    assert_eq!(left, Some(mouse_position_packet(0, 50, 1440, 1080)));
    let right = mouse.moved_to((1900.0, 50.0), &PICTURE);
    assert_eq!(right, Some(mouse_position_packet(1439, 50, 1440, 1080)));
}

#[test]
fn the_choice_is_kept_in_lumen_toml_and_an_older_file_gets_absolute() {
    for choice in MouseChoice::ALL {
        let settings = Settings { grab_mouse: choice, ..Settings::default() };
        let text = AppConfig { settings, ..AppConfig::default() }.to_toml();
        assert_eq!(AppConfig::from_toml(&text).unwrap().settings.grab_mouse, choice);
    }
    let older = AppConfig::from_toml("[settings]\ninput_grab = \"always\"\n").unwrap();
    assert_eq!(older.settings.grab_mouse, MouseChoice::Absolute);
    let written = AppConfig::from_toml("[settings]\ngrab_mouse = \"relative\"\n").unwrap();
    assert_eq!(written.settings.grab_mouse, MouseChoice::Relative);
}
