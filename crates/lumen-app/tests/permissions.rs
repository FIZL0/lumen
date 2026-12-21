//! What an Apollo Host refuses this Client, from its serverinfo to what the Stream screen shows (F61).
//! Pictures go to `LUMEN_SHOT_DIR`, else `<target>/tmp/permissions`; without a GPU adapter they are skipped.

use egui::epaint::MarginF32;
use lumen_app::clipboard::{Clipboard, ClipboardMode, ClipboardSync, HostRequest};
use lumen_app::permissions::{NO_CTRL_ALT_DEL, Refused};
use lumen_app::shell::phone_shots::{self, RefusedPart};
use lumen_app::snapshot::{is_blank, write_png};
use lumen_input::Action;
use lumen_proto::ServerInfo;

const APOLLO: &str = include_str!("../../lumen-proto/tests/fixtures/apollo-serverinfo-https.xml");
const SUNSHINE: &str =
    include_str!("../../lumen-proto/tests/fixtures/sunshine-serverinfo-https.xml");

const PHONE: egui::Vec2 = egui::vec2(393.0, 852.0);
const DESKTOP: egui::Vec2 = egui::vec2(900.0, 640.0);

const VIEW_AND_LIST: u32 = 0x300_0000;
const TOUCH: u32 = 0x200;
const MOUSE: u32 = 0x800;
const KEYBOARD: u32 = 0x1000;
const CLIPBOARD_SET: u32 = 0x1_0000;
const CLIPBOARD_READ: u32 = 0x2_0000;
const ALL: u32 = TOUCH | MOUSE | KEYBOARD | CLIPBOARD_SET | CLIPBOARD_READ;

/// The Apollo fixture with this permission bitmask.
fn apollo(allowed: u32) -> Refused {
    let xml = APOLLO.replace("51386368", &(VIEW_AND_LIST | allowed).to_string());
    let info = ServerInfo::parse(&xml).unwrap();
    assert_eq!(info.permission, Some(VIEW_AND_LIST | allowed));
    Refused::by_host(&info)
}

#[test]
fn sunshine_refuses_nothing_and_shows_nothing() {
    let info = ServerInfo::parse(SUNSHINE).unwrap();
    assert_eq!(info.permission, None);
    let refused = Refused::by_host(&info);
    assert_eq!(refused, Refused::default());
    assert_eq!(refused.line(), None);
    assert!(!refused.refuses(Action::PasteAsTyping));
}

#[test]
fn the_apollo_fixture_refuses_touch_and_clipboard() {
    let refused = Refused::by_host(&ServerInfo::parse(APOLLO).unwrap());
    assert_eq!(refused.names(), ["touch", "clipboard"]);
}

#[test]
fn each_bit_is_its_own_refusal() {
    assert_eq!(apollo(ALL).line(), None);
    for (bit, name) in [
        (KEYBOARD, "keyboard"),
        (MOUSE, "mouse"),
        (TOUCH, "touch"),
        (CLIPBOARD_SET, "clipboard (to the Host)"),
        (CLIPBOARD_READ, "clipboard (from the Host)"),
    ] {
        assert_eq!(apollo(ALL & !bit).names(), [name]);
    }
    // What Apollo gives a new Client: view and list only.
    assert_eq!(
        apollo(0).line().unwrap(),
        "The Host does not let this device use: keyboard, mouse, touch, clipboard"
    );
}

#[test]
fn paste_as_typing_needs_the_keyboard_and_not_the_clipboard() {
    assert!(apollo(ALL & !KEYBOARD).refuses(Action::PasteAsTyping));
    assert!(!apollo(KEYBOARD).refuses(Action::PasteAsTyping));
    assert!(!apollo(0).refuses(Action::Quit));
}

#[test]
fn send_ctrl_alt_del_needs_the_keyboard() {
    let without = apollo(ALL & !KEYBOARD);
    assert!(without.refuses(Action::SendCtrlAltDel));
    assert_eq!(
        without.why_not(Action::SendCtrlAltDel),
        Some(NO_CTRL_ALT_DEL)
    );
    let with = apollo(KEYBOARD);
    assert!(!with.refuses(Action::SendCtrlAltDel));
    assert_eq!(with.why_not(Action::SendCtrlAltDel), None);
    assert!(!Refused::default().refuses(Action::SendCtrlAltDel));
}

struct Copied;

impl Clipboard for Copied {
    fn text(&mut self) -> Option<String> {
        Some("copied here".into())
    }
    fn set_text(&mut self, _: &str) {}
}

#[test]
fn clipboard_sync_asks_only_for_what_is_allowed() {
    let sync = |allowed| ClipboardSync::new(ClipboardMode::Sync).without(&apollo(allowed));
    let send = Some(HostRequest::Send("copied here".into()));

    let mut both = sync(ALL);
    assert_eq!(both.focus_gained(&mut Copied), send);
    assert_eq!(both.focus_lost(), Some(HostRequest::Fetch));

    let mut set_only = sync(CLIPBOARD_SET);
    assert_eq!(set_only.focus_gained(&mut Copied), send);
    assert_eq!(set_only.focus_lost(), None);

    let mut neither = sync(0);
    assert_eq!(neither.focus_gained(&mut Copied), None);
    assert_eq!(neither.focus_lost(), None);
}

#[test]
fn the_edge_menu_and_the_cheat_sheet_say_what_is_refused() {
    let line = "The Host does not let this device use:";
    for (part, size) in [
        (RefusedPart::EdgeMenu, PHONE),
        (RefusedPart::CheatSheet, DESKTOP),
    ] {
        let says = |refused: &Refused| {
            phone_shots::refused_texts(size, part, refused)
                .iter()
                .any(|t| t.starts_with(line))
        };
        assert!(says(&apollo(0)), "{part:?}");
        assert!(!says(&apollo(ALL)), "{part:?}");
        assert!(!says(&Refused::default()), "{part:?}");
    }
}

#[test]
fn pictures_of_what_is_refused() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
    else {
        assert!(
            std::env::var_os("LUMEN_REQUIRE_GPU").is_none(),
            "no wgpu adapter"
        );
        eprintln!("SKIP: no wgpu adapter; nothing was drawn");
        return;
    };
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let dir = std::env::var_os("LUMEN_SHOT_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("permissions"));
    let upright = MarginF32 {
        left: 0.0,
        right: 0.0,
        top: 59.0,
        bottom: 34.0,
    };
    let sideways = MarginF32 {
        left: 59.0,
        right: 59.0,
        top: 0.0,
        bottom: 21.0,
    };
    let turned = egui::vec2(PHONE.y, PHONE.x);
    let refused = apollo(0);
    for (name, part, size, insets) in [
        ("edge-menu-upright", RefusedPart::EdgeMenu, PHONE, upright),
        (
            "edge-menu-sideways",
            RefusedPart::EdgeMenu,
            turned,
            sideways,
        ),
        ("more-keys", RefusedPart::MoreKeys, PHONE, upright),
        (
            "cheat-sheet",
            RefusedPart::CheatSheet,
            DESKTOP,
            MarginF32::ZERO,
        ),
    ] {
        let draw = |r| phone_shots::refused(&device, &queue, size, insets, part, r);
        let picture = draw(&refused);
        assert!(!is_blank(&picture), "{name} is blank");
        assert!(
            picture.data != draw(&Refused::default()).data,
            "{name} shows no refusal"
        );
        write_png(&picture, &dir.join(format!("{name}.png"))).unwrap();
    }
    let line = refused.line().unwrap();
    let notice = phone_shots::stream_notice(&device, &queue, PHONE, upright, &line);
    write_png(&notice, &dir.join("notice-upright.png")).unwrap();
}
