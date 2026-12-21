//! The keys desktop work needs that soft keyboards lack (F68): the latching Shift in the extra-keys row, and
//! Home, End, PgUp, PgDn, Insert, Delete and PrintScreen in the More keys panel. What each sends to the Host,
//! and pictures of the Keyboard toolbar with the panel open on an upright phone.
//!
//! Pictures go to `LUMEN_SHOT_DIR`, else `<target>/tmp/phone-more-keys`. They need a GPU adapter; without one
//! that test prints why and passes (set `LUMEN_REQUIRE_GPU` to fail instead).

use egui::epaint::MarginF32;
use lumen_app::keymap::HostKeyboard;
use lumen_app::mobile_keys::{ExtraKey, MobileKeys, MoreKey, NAV_KEYS, more_keys};
use lumen_app::shell::phone_shots;
use lumen_app::snapshot::{RgbPicture, write_png};
use lumen_input::{Bindings, Key};
use lumen_proto::input::{InputPacket, Key as HostKey, Modifiers, key_packet};

fn down(k: HostKey, m: Modifiers) -> InputPacket {
    key_packet(k, true, m)
}

fn up(k: HostKey, m: Modifiers) -> InputPacket {
    key_packet(k, false, m)
}

/// The keyboard state with the soft keyboard and the More keys panel open.
fn open() -> (MobileKeys, HostKeyboard) {
    let mut keys = MobileKeys::new();
    keys.toggle_soft_keyboard();
    keys.toggle_more();
    (keys, HostKeyboard::default())
}

const PANEL: [(Key, &str, HostKey); 7] = [
    (Key::Home, "Home", HostKey::Home),
    (Key::End, "End", HostKey::End),
    (Key::PageUp, "PgUp", HostKey::PageUp),
    (Key::PageDown, "PgDn", HostKey::PageDown),
    (Key::Insert, "Insert", HostKey::Insert),
    (Key::Delete, "Delete", HostKey::Delete),
    (Key::PrintScreen, "PrintScreen", HostKey::PrintScreen),
];

#[test]
fn each_panel_key_is_there_and_sends_its_key() {
    assert_eq!(PANEL.map(|(key, _, _)| key), NAV_KEYS);
    let shown = more_keys(&Bindings::default());
    let (mut keys, mut kb) = open();
    for (key, label, host) in PANEL {
        let button = MoreKey::Nav(key);
        assert!(shown.contains(&button), "{label} is in the panel");
        assert_eq!(button.label(), label);
        let press = keys.press_more(button, &mut kb);
        assert_eq!(press.action, None);
        assert_eq!(
            press.packets,
            [down(host, Modifiers::NONE), up(host, Modifiers::NONE)],
            "{label}"
        );
    }
    assert!(keys.more_shown(), "the panel stays open");
}

#[test]
fn ctrl_shift_esc_is_sent_as_one_chord() {
    let cs = Modifiers::CTRL | Modifiers::SHIFT;
    // Whichever is latched first.
    for order in [
        [ExtraKey::Ctrl, ExtraKey::Shift],
        [ExtraKey::Shift, ExtraKey::Ctrl],
    ] {
        let (mut keys, mut kb) = open();
        for modifier in order {
            assert!(keys.press(modifier, &mut kb).is_empty());
            assert!(keys.is_latched(modifier));
        }
        assert_eq!(
            keys.press(ExtraKey::Esc, &mut kb),
            [
                down(HostKey::LeftCtrl, Modifiers::CTRL),
                down(HostKey::LeftShift, cs),
                down(HostKey::Escape, cs),
                up(HostKey::Escape, cs),
                up(HostKey::LeftShift, Modifiers::CTRL),
                up(HostKey::LeftCtrl, Modifiers::NONE),
            ]
        );
        assert!(!keys.has_latched());
        assert_eq!(kb.modifiers(), Modifiers::NONE);
    }
}

fn with_shift(host: HostKey) -> [InputPacket; 4] {
    let s = Modifiers::SHIFT;
    [
        down(HostKey::LeftShift, s),
        down(host, s),
        up(host, s),
        up(HostKey::LeftShift, Modifiers::NONE),
    ]
}

#[test]
fn shift_selects_with_the_arrows_and_the_panel_keys() {
    let (mut keys, mut kb) = open();
    for (arrow, host) in [
        (ExtraKey::Left, HostKey::Left),
        (ExtraKey::Up, HostKey::Up),
        (ExtraKey::Down, HostKey::Down),
        (ExtraKey::Right, HostKey::Right),
    ] {
        keys.press(ExtraKey::Shift, &mut kb);
        assert_eq!(keys.press(arrow, &mut kb), with_shift(host), "{arrow:?}");
    }
    for (key, label, host) in PANEL {
        keys.press(ExtraKey::Shift, &mut kb);
        let press = keys.press_more(MoreKey::Nav(key), &mut kb);
        assert_eq!(press.packets, with_shift(host), "{label}");
    }
}

#[test]
fn a_second_tap_unlatches_shift() {
    let (mut keys, mut kb) = open();
    keys.press(ExtraKey::Shift, &mut kb);
    assert!(keys.press(ExtraKey::Shift, &mut kb).is_empty());
    assert!(!keys.is_latched(ExtraKey::Shift));
    assert_eq!(keys.press(ExtraKey::Left, &mut kb).len(), 2);
}

/// Ctrl+Shift+T, whether the soft keyboard commits `t` or, with its own Shift on, `T`: Shift goes down once.
#[test]
fn ctrl_shift_and_a_letter_press_shift_once() {
    let cs = Modifiers::CTRL | Modifiers::SHIFT;
    for text in ["t", "T"] {
        let (mut keys, mut kb) = open();
        keys.press(ExtraKey::Ctrl, &mut kb);
        keys.press(ExtraKey::Shift, &mut kb);
        assert_eq!(
            keys.commit_text(text, &mut kb),
            [
                down(HostKey::LeftCtrl, Modifiers::CTRL),
                down(HostKey::LeftShift, cs),
                down(HostKey::T, cs),
                up(HostKey::T, cs),
                up(HostKey::LeftShift, Modifiers::CTRL),
                up(HostKey::LeftCtrl, Modifiers::NONE),
            ],
            "{text}"
        );
        assert_eq!(kb.modifiers(), Modifiers::NONE);
    }
}

/// An upright iPhone 15 Pro in points, and the pictures' pixels a point.
const PHONE: egui::Vec2 = egui::vec2(393.0, 852.0);
const SCALE: u32 = 2;
const INSETS: MarginF32 = MarginF32 {
    left: 0.0,
    top: 59.0,
    right: 0.0,
    bottom: 34.0,
};
/// The soft keyboard's height in points.
const KEYBOARD: u32 = 336;
/// The soft keyboard's top in the picture, and the toolbar's two rows of 44 points above it.
const KEYBOARD_TOP: u32 = (852 - KEYBOARD) * SCALE;
const ROWS: u32 = 88 * SCALE;

/// The first and last line of the picture with anything dark on it (the ground has faint stripes only).
fn drawn_lines(picture: &RgbPicture) -> Option<(u32, u32)> {
    let drawn = |y: &u32| (0..picture.width).any(|x| picture.pixel(x, *y)[0] < 160);
    let mut lines = (0..picture.height).filter(drawn);
    let first = lines.next()?;
    Some((first, lines.next_back().unwrap_or(first)))
}

#[test]
fn the_row_and_the_panel_fit_an_upright_phone() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let gpu = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .ok()
        .and_then(|a| {
            pollster::block_on(a.request_device(&wgpu::DeviceDescriptor::default())).ok()
        });
    let Some((device, queue)) = gpu else {
        assert!(
            std::env::var_os("LUMEN_REQUIRE_GPU").is_none(),
            "LUMEN_REQUIRE_GPU is set but there is no wgpu device"
        );
        eprintln!("SKIP: no wgpu device; the More keys panel was not drawn");
        return;
    };
    let dir = std::env::var_os("LUMEN_SHOT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("phone-more-keys")
        });
    // The panel as it opens, with Ctrl+Shift latched, then dragged on to the new keys and to its end.
    for (name, latched, scroll) in [
        ("opened", &[ExtraKey::Ctrl, ExtraKey::Shift][..], 0.0),
        ("home", &[], 700.0),
        ("print-screen", &[], 1000.0),
        ("end", &[], 5000.0),
    ] {
        let picture = phone_shots::more_keys(
            &device,
            &queue,
            PHONE,
            INSETS,
            KEYBOARD as f32,
            latched,
            scroll,
        );
        write_png(&picture, &dir.join(format!("upright-{name}.png"))).unwrap();
        let (first, last) = drawn_lines(&picture).expect("the toolbar is drawn");
        assert!(
            first >= KEYBOARD_TOP - ROWS && last < KEYBOARD_TOP,
            "{name}: two rows right above the soft keyboard: lines {first} to {last}"
        );
    }
}
