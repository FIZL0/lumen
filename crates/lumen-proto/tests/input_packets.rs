//! Exact bytes of one input packet of each kind (docs/protocol.md section 8).
//!
//! The expected bytes are worked out by hand from the reference client, moonlight-common-c
//! (`ref/moonlight-common-c`, `scripts/fetch-refs.sh`): the packed struct layouts in `src/Input.h` and the byte
//! order each field is written with in `src/InputStream.c` (`BE32`/`BE16`/`LE16`/`LE32`, `floatToNetfloat` =
//! little-endian `float`). Each test names the function it follows. Channels and reliability follow the
//! `holder->channelId` / `holder->enetPacketFlags` lines of the same functions.

use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce, Tag};
use lumen_crypto::AesKey;
use lumen_proto::control::{ControlCipher, channel, message_type};
use lumen_proto::input::*;

fn check(packet: &InputPacket, channel: u8, reliable: bool, bytes: &[u8]) {
    assert_eq!(packet.bytes, bytes, "bytes");
    assert_eq!(packet.channel, channel, "channel");
    assert_eq!(packet.reliable, reliable, "reliable");
    // The size field counts every byte after itself (`NV_INPUT_HEADER`).
    let size = u32::from_be_bytes(packet.bytes[0..4].try_into().unwrap()) as usize;
    assert_eq!(size, packet.bytes.len() - 4, "size field");
}

/// `LiSendKeyboardEvent2`: `NV_KEYBOARD_PACKET` = size BE 10, magic LE 3, flags 0, keyCode LE16, modifiers,
/// zero2. The key code is `0x8000 | VK`, as moonlight-qt's `keyboard.cpp` sends it (`keyCode |= 0x8000`).
#[test]
fn key_down_a_with_shift() {
    let p = key_packet(Key::A, true, Modifiers::SHIFT);
    check(&p, channel::KEYBOARD, true, &[0, 0, 0, 0x0A, 0x03, 0, 0, 0, 0x00, 0x41, 0x80, 0x01, 0, 0]);
}

/// Key up (magic 4); the Left arrow is an extended key, so `MODIFIER_EXTENDED` (0x10) is set, as moonlight-qt
/// does for `SDL_SCANCODE_LEFT` (VK 0x25).
#[test]
fn key_up_left_arrow_is_extended() {
    let p = key_packet(Key::Left, false, Modifiers::NONE);
    check(&p, channel::KEYBOARD, true, &[0, 0, 0, 0x0A, 0x04, 0, 0, 0, 0x00, 0x25, 0x80, 0x10, 0, 0]);
}

/// A modifier key's own event does not carry its own bit (docs/protocol.md 8.2); other held modifiers stay.
/// Right Ctrl is VK 0xA3 and extended (moonlight-qt `SDL_SCANCODE_RCTRL`).
#[test]
fn modifier_key_drops_its_own_bit() {
    let p = key_packet(Key::RightCtrl, true, Modifiers::CTRL | Modifiers::SHIFT);
    check(&p, channel::KEYBOARD, true, &[0, 0, 0, 0x0A, 0x03, 0, 0, 0, 0x00, 0xA3, 0x80, 0x11, 0, 0]);
}

/// The virtual keys of moonlight-qt's `keyboard.cpp` table for a few keys that are easy to get wrong.
#[test]
fn virtual_key_table() {
    let pairs = [
        (Key::Digit0, 0x30, false),
        (Key::Digit9, 0x39, false),
        (Key::F13, 0x7C, false),
        (Key::Numpad0, 0x60, false),
        (Key::NumpadEnter, 0x0D, true),
        (Key::Enter, 0x0D, false),
        (Key::NumpadDivide, 0x6F, true),
        (Key::Backquote, 0xC0, false),
        (Key::IntlBackslash, 0xE2, false),
        (Key::RightAlt, 0xA5, true),
        (Key::LeftAlt, 0xA4, false),
        (Key::LeftSuper, 0x5B, true),
        (Key::Menu, 0x5D, true),
        (Key::PrintScreen, 0x2C, true),
    ];
    for (key, vk, ext) in pairs {
        assert_eq!(key.virtual_key(), vk, "{key:?}");
        assert_eq!(key.is_extended(), ext, "{key:?}");
    }
}

/// `LiSendUtf8TextEvent`: size BE `4 + length`, magic LE 0x17, then the bytes.
#[test]
fn text() {
    let p = text_packets("hi");
    assert_eq!(p.len(), 1);
    check(&p[0], channel::KEYBOARD, true, &[0, 0, 0, 0x06, 0x17, 0, 0, 0, b'h', b'i']);
}

/// The send thread's split of a text packet (Sunshine branch): at most 32 bytes, never cutting a code point.
#[test]
fn text_splits_on_character_boundaries() {
    assert!(text_packets("").is_empty());
    let text = format!("{}é", "a".repeat(31));
    let p = text_packets(&text);
    assert_eq!(p.len(), 2);
    assert_eq!(&p[0].bytes[8..], "a".repeat(31).as_bytes());
    check(&p[1], channel::KEYBOARD, true, &[0, 0, 0, 0x06, 0x17, 0, 0, 0, 0xC3, 0xA9]);
    let p = text_packets(&"b".repeat(33));
    assert_eq!(p.iter().map(|p| p.bytes.len() - 8).collect::<Vec<_>>(), [32, 1]);
}

/// `LiSendMousePositionEvent`: `NV_ABS_MOUSE_MOVE_PACKET` = size BE 14, magic LE 5, x BE, y BE, unused 0,
/// width - 1 BE, height - 1 BE.
#[test]
fn mouse_position() {
    let p = mouse_position_packet(100, 200, 1920, 1080);
    check(
        &p,
        channel::MOUSE,
        true,
        &[0, 0, 0, 0x0E, 0x05, 0, 0, 0, 0x00, 0x64, 0x00, 0xC8, 0, 0, 0x07, 0x7F, 0x04, 0x37],
    );
}

/// `LiSendMouseMoveEvent`: `NV_REL_MOUSE_MOVE_PACKET` = size BE 8, magic LE 7, deltaX BE, deltaY BE; reliable.
#[test]
fn mouse_motion() {
    let p = mouse_motion_packets(-1, 300);
    assert_eq!(p.len(), 1);
    check(&p[0], channel::MOUSE, true, &[0, 0, 0, 0x08, 0x07, 0, 0, 0, 0xFF, 0xFF, 0x01, 0x2C]);
}

/// The send thread's batching clamps each packet to `i16` and carries the rest (`INT16_MAX`, then 40000 - 32767).
#[test]
fn mouse_motion_wider_than_i16_is_split() {
    let p = mouse_motion_packets(40_000, 0);
    assert_eq!(p.len(), 2);
    assert_eq!(&p[0].bytes[8..], &[0x7F, 0xFF, 0, 0]);
    assert_eq!(&p[1].bytes[8..], &[0x1C, 0x41, 0, 0]);
}

/// `LiSendMouseButtonEvent`: `NV_MOUSE_BUTTON_PACKET` = size BE 5, magic LE 8 (press) or 9 (release), button.
#[test]
fn mouse_buttons() {
    check(&mouse_button_packet(MouseButton::Right, true), channel::MOUSE, true, &[0, 0, 0, 0x05, 0x08, 0, 0, 0, 0x03]);
    check(&mouse_button_packet(MouseButton::X2, false), channel::MOUSE, true, &[0, 0, 0, 0x05, 0x09, 0, 0, 0, 0x05]);
}

/// `LiSendHighResScrollEvent`: `NV_SCROLL_PACKET` = size BE 10, magic LE 0x0A, amount BE twice, zero3.
#[test]
fn scroll_one_notch_and_high_resolution() {
    check(
        &scroll_packet(WHEEL_DELTA),
        channel::MOUSE,
        true,
        &[0, 0, 0, 0x0A, 0x0A, 0, 0, 0, 0x00, 0x78, 0x00, 0x78, 0, 0],
    );
    check(&scroll_packet(-30), channel::MOUSE, true, &[0, 0, 0, 0x0A, 0x0A, 0, 0, 0, 0xFF, 0xE2, 0xFF, 0xE2, 0, 0]);
}

/// `LiSendHighResHScrollEvent`: `SS_HSCROLL_PACKET` = size BE 6, magic LE 0x55000001, amount BE.
#[test]
fn horizontal_scroll() {
    check(&horizontal_scroll_packet(-120), channel::MOUSE, true, &[0, 0, 0, 0x06, 0x01, 0, 0, 0x55, 0xFF, 0x88]);
}

/// `LiSendTouchEvent`: `SS_TOUCH_PACKET` = size BE 32, magic LE 0x55000002, eventType, zero, rotation LE16,
/// pointerId LE32, five little-endian floats. Move and hover go unreliable (`TOUCH_EVENT_IS_BATCHABLE`).
#[test]
fn touch() {
    let mut event = TouchEvent {
        phase: TouchPhase::Down,
        pointer_id: 7,
        x: 0.5,
        y: 0.25,
        pressure_or_distance: 1.0,
        contact_area_major: 0.0,
        contact_area_minor: 0.0,
        rotation: ROTATION_UNKNOWN,
    };
    #[rustfmt::skip]
    let expected = [
        0, 0, 0, 0x20, 0x02, 0, 0, 0x55,
        0x01, 0x00, 0xFF, 0xFF,
        0x07, 0, 0, 0,
        0x00, 0x00, 0x00, 0x3F, // 0.5
        0x00, 0x00, 0x80, 0x3E, // 0.25
        0x00, 0x00, 0x80, 0x3F, // 1.0
        0, 0, 0, 0,
        0, 0, 0, 0,
    ];
    check(&touch_packet(&event), channel::TOUCH, true, &expected);
    event.phase = TouchPhase::Move;
    let moved = touch_packet(&event);
    assert!(!moved.reliable);
    assert_eq!(moved.bytes[8], 0x03);
    event.phase = TouchPhase::CancelAll;
    assert!(touch_packet(&event).reliable);
}

/// `LiSendPenEvent`: `SS_PEN_PACKET` = size BE 32, magic LE 0x55000003, eventType, toolType, penButtons, zero,
/// x, y, pressureOrDistance (LE floats), rotation LE16, tilt, zero2, contactAreaMajor, contactAreaMinor.
/// A move goes unreliable only when the tool and buttons did not change.
#[test]
fn pen() {
    let mut encoder = PenEncoder::new();
    let mut event = PenEvent {
        phase: TouchPhase::Down,
        tool: PenTool::Pen,
        buttons: PenButtons::PRIMARY,
        x: 0.5,
        y: 0.25,
        pressure_or_distance: 0.75,
        contact_area_major: 0.0,
        contact_area_minor: 0.0,
        rotation: 90,
        tilt: 45,
    };
    #[rustfmt::skip]
    let expected = [
        0, 0, 0, 0x20, 0x03, 0, 0, 0x55,
        0x01, 0x01, 0x01, 0x00,
        0x00, 0x00, 0x00, 0x3F, // 0.5
        0x00, 0x00, 0x80, 0x3E, // 0.25
        0x00, 0x00, 0x40, 0x3F, // 0.75
        0x5A, 0x00, 0x2D, 0x00, // rotation 90, tilt 45
        0, 0, 0, 0,
        0, 0, 0, 0,
    ];
    check(&encoder.packet(&event), channel::PEN, true, &expected);
    event.phase = TouchPhase::Move;
    assert!(!encoder.packet(&event).reliable, "move with the same tool and buttons");
    event.buttons = PenButtons(PenButtons::PRIMARY.0 | PenButtons::SECONDARY.0);
    assert!(encoder.packet(&event).reliable, "move that changes the buttons");
    assert!(!encoder.packet(&event).reliable, "the next move with those buttons");
}

/// On an encrypted control stream the packet is the payload of control message `0x0206`, sealed by the control
/// layer and nothing else (`MCC InputStream.c sendInputPacket`, `encryptedControlStream` branch, and
/// `ControlStream.c encryptControlMessage`): opening the envelope gives `type 0x0206 LE, length LE, packet`.
#[test]
fn sealed_as_control_message_0x0206() {
    let key = [0x42u8; 16];
    let packet = key_packet(Key::A, true, Modifiers::NONE);
    let mut cipher = ControlCipher::new(&AesKey::from_bytes(key));
    let sealed = cipher.seal(message_type::INPUT, &packet.bytes);

    assert_eq!(&sealed[0..2], &[0x01, 0x00], "encrypted marker");
    let length = u16::from_le_bytes([sealed[2], sealed[3]]) as usize;
    assert_eq!(length, sealed.len() - 4);
    assert_eq!(&sealed[4..8], &[0, 0, 0, 0], "first sequence number");
    let tag = Tag::clone_from_slice(&sealed[8..24]);
    let mut inner = sealed[24..].to_vec();
    // IV: seq LE, six zero bytes, 'C' (Client to Host), 'C' (`populateOutgoingIv`).
    let iv = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, b'C', b'C'];
    Aes128Gcm::new_from_slice(&key)
        .unwrap()
        .decrypt_in_place_detached(Nonce::from_slice(&iv), &[], &mut inner, &tag)
        .expect("tag verifies");
    let mut expected = vec![0x06, 0x02, packet.bytes.len() as u8, 0x00];
    expected.extend_from_slice(&packet.bytes);
    assert_eq!(inner, expected);
}
