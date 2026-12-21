//! Input packets (docs/protocol.md section 8): keyboard, text, mouse, scroll, touch and pen.
//!
//! Every event becomes one [`InputPacket`]: the packet bytes (`size u32 BE | magic u32 LE | fields`), the ENet
//! channel it goes on and whether it must be reliable. `ControlStream::send_input(p.channel, p.bytes,
//! p.reliable)` ([`crate::control::ControlStream::send_input`]) sends it as control message `0x0206`, which the control stream seals with AES-128-GCM like every other message (input has no
//! second encryption layer on an encrypted control stream).
//!
//! Keys are named by [`Key`], a platform-neutral physical key (US-layout position; the variant names match
//! `lumen_input::Key`), and sent as the Windows virtual-key code the Host expects, with the `0x8000`
//! "normalized" prefix moonlight-qt sends.
//!
//! No gamepad packets (controller, arrival, motion, battery, haptics): lumen sends none.
//!
//! Clipboard: docs/protocol.md section 9.5 lists Apollo's clipboard as the HTTPS `/actions/clipboard` pair, not
//! an input or control message (control message `0x3001` is a logging stub on the Host and stays out of the
//! base client), so this module has nothing to encode for it. Typing text into the Host, the fallback for plain
//! Sunshine, is [`key_packet`] for the characters a US keyboard has and [`text_packets`] for the rest.

use crate::control::channel;

// ---------------------------------------------------------------------------------------------------------------
// Wire constants

/// Packet magics (the `u32 LE` after the size); `MCC Input.h`.
pub mod magic {
    pub const KEY_DOWN: u32 = 0x0000_0003;
    pub const KEY_UP: u32 = 0x0000_0004;
    pub const MOUSE_MOVE_ABSOLUTE: u32 = 0x0000_0005;
    pub const MOUSE_MOVE_RELATIVE: u32 = 0x0000_0007;
    pub const MOUSE_BUTTON_DOWN: u32 = 0x0000_0008;
    pub const MOUSE_BUTTON_UP: u32 = 0x0000_0009;
    pub const SCROLL: u32 = 0x0000_000A;
    pub const UTF8_TEXT: u32 = 0x0000_0017;
    /// Sunshine extension.
    pub const HORIZONTAL_SCROLL: u32 = 0x5500_0001;
    /// Sunshine extension; needs the Host's pen/touch feature flag.
    pub const TOUCH: u32 = 0x5500_0002;
    /// Sunshine extension; needs the Host's pen/touch feature flag.
    pub const PEN: u32 = 0x5500_0003;
}

/// Wheel units in one notch of a classic scroll wheel (`WHEEL_DELTA`); high-resolution scroll sends fractions.
pub const WHEEL_DELTA: i16 = 120;

/// Most UTF-8 bytes in one text packet (`UTF8_TEXT_EVENT_MAX_COUNT`).
pub const TEXT_CHUNK_MAX: usize = 32;

/// The `x-ss-general.featureFlags` bit a Host sets when it takes touch and pen packets (`LI_FF_PEN_TOUCH_EVENTS`).
pub const FEATURE_PEN_TOUCH_EVENTS: u32 = 0x01;

/// Rotation value for "unknown" (`LI_ROT_UNKNOWN`).
pub const ROTATION_UNKNOWN: u16 = 0xFFFF;

/// Tilt value for "unknown" (`LI_TILT_UNKNOWN`).
pub const TILT_UNKNOWN: u8 = 0xFF;

/// Keyboard flag: the key code is not a normalized virtual key (`SS_KBE_FLAG_NON_NORMALIZED`).
pub const KEY_FLAG_NON_NORMALIZED: u8 = 0x01;

/// The prefix that marks a key code as a normalized Windows virtual key; the Host keeps only the low byte.
const VK_NORMALIZED: u16 = 0x8000;

// ---------------------------------------------------------------------------------------------------------------
// The packet

/// One input packet, ready to send as control message `0x0206`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputPacket {
    /// ENet channel: keyboard, mouse, pen or touch ([`channel`]).
    pub channel: u8,
    /// Whether ENet must deliver it. Only hover and move events that can be overtaken by the next one are not.
    pub reliable: bool,
    /// `size u32 BE | magic u32 LE | fields`.
    pub bytes: Vec<u8>,
}

fn packet(channel: u8, reliable: bool, magic: u32, fields: &[u8]) -> InputPacket {
    let mut bytes = Vec::with_capacity(8 + fields.len());
    bytes.extend_from_slice(&(4 + fields.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&magic.to_le_bytes());
    bytes.extend_from_slice(fields);
    InputPacket { channel, reliable, bytes }
}

// ---------------------------------------------------------------------------------------------------------------
// Keyboard

macro_rules! keys {
    (@ext ext) => { true };
    (@ext) => { false };
    ($($variant:ident => $vk:literal $(, $ext:ident)?;)*) => {
        /// A physical key, by its US-layout position. Variant names match `lumen_input::Key`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Key {
            $($variant,)*
        }

        impl Key {
            /// Every key, in declaration order.
            pub const ALL: &'static [Key] = &[$(Key::$variant,)*];

            /// The Windows virtual-key code the Host maps this key to (QWERTY positions, as the Host expects).
            pub fn virtual_key(self) -> u8 {
                match self {
                    $(Key::$variant => $vk,)*
                }
            }

            /// Whether the key is an "extended" key (the `0xE0` scan-code prefix on a PC keyboard). The Host
            /// needs this to tell, for example, the arrow keys from the number pad's.
            pub fn is_extended(self) -> bool {
                match self {
                    $(Key::$variant => keys!(@ext $($ext)?),)*
                }
            }
        }
    };
}

// Virtual-key codes are the public Windows `VK_*` values; the extended set follows the PC keyboard's `0xE0` keys.
keys! {
    A => 0x41; B => 0x42; C => 0x43; D => 0x44; E => 0x45; F => 0x46; G => 0x47; H => 0x48; I => 0x49;
    J => 0x4A; K => 0x4B; L => 0x4C; M => 0x4D; N => 0x4E; O => 0x4F; P => 0x50; Q => 0x51; R => 0x52;
    S => 0x53; T => 0x54; U => 0x55; V => 0x56; W => 0x57; X => 0x58; Y => 0x59; Z => 0x5A;
    Digit0 => 0x30; Digit1 => 0x31; Digit2 => 0x32; Digit3 => 0x33; Digit4 => 0x34;
    Digit5 => 0x35; Digit6 => 0x36; Digit7 => 0x37; Digit8 => 0x38; Digit9 => 0x39;
    F1 => 0x70; F2 => 0x71; F3 => 0x72; F4 => 0x73; F5 => 0x74; F6 => 0x75;
    F7 => 0x76; F8 => 0x77; F9 => 0x78; F10 => 0x79; F11 => 0x7A; F12 => 0x7B;
    F13 => 0x7C; F14 => 0x7D; F15 => 0x7E; F16 => 0x7F; F17 => 0x80; F18 => 0x81;
    F19 => 0x82; F20 => 0x83; F21 => 0x84; F22 => 0x85; F23 => 0x86; F24 => 0x87;
    Escape => 0x1B;
    Tab => 0x09;
    Space => 0x20;
    Enter => 0x0D;
    Backspace => 0x08;
    Delete => 0x2E, ext;
    Insert => 0x2D, ext;
    Home => 0x24, ext;
    End => 0x23, ext;
    PageUp => 0x21, ext;
    PageDown => 0x22, ext;
    Left => 0x25, ext;
    Right => 0x27, ext;
    Up => 0x26, ext;
    Down => 0x28, ext;
    Minus => 0xBD;
    Equal => 0xBB;
    LeftBracket => 0xDB;
    RightBracket => 0xDD;
    Backslash => 0xDC;
    Semicolon => 0xBA;
    Quote => 0xDE;
    Backquote => 0xC0;
    Comma => 0xBC;
    Period => 0xBE;
    Slash => 0xBF;
    IntlBackslash => 0xE2;
    CapsLock => 0x14;
    PrintScreen => 0x2C, ext;
    ScrollLock => 0x91;
    Pause => 0x13;
    Menu => 0x5D, ext;
    NumLock => 0x90;
    Numpad0 => 0x60; Numpad1 => 0x61; Numpad2 => 0x62; Numpad3 => 0x63; Numpad4 => 0x64;
    Numpad5 => 0x65; Numpad6 => 0x66; Numpad7 => 0x67; Numpad8 => 0x68; Numpad9 => 0x69;
    NumpadMultiply => 0x6A;
    NumpadAdd => 0x6B;
    NumpadSubtract => 0x6D;
    NumpadDecimal => 0x6E;
    NumpadDivide => 0x6F, ext;
    NumpadEnter => 0x0D, ext;
    LeftCtrl => 0xA2;
    RightCtrl => 0xA3, ext;
    LeftShift => 0xA0;
    RightShift => 0xA1;
    LeftAlt => 0xA4;
    RightAlt => 0xA5, ext;
    LeftSuper => 0x5B, ext;
    RightSuper => 0x5C, ext;
}

/// The keyboard packet's modifier byte (`MODIFIER_*` in `MCC Limelight.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Modifiers(pub u8);

impl Modifiers {
    pub const NONE: Modifiers = Modifiers(0);
    pub const SHIFT: Modifiers = Modifiers(0x01);
    pub const CTRL: Modifiers = Modifiers(0x02);
    pub const ALT: Modifiers = Modifiers(0x04);
    /// Super (Windows, Command).
    pub const META: Modifiers = Modifiers(0x08);
    /// Sunshine extension: the key is an extended key. [`key_packet`] sets it from [`Key::is_extended`].
    pub const EXTENDED: Modifiers = Modifiers(0x10);

    pub fn contains(self, other: Modifiers) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for Modifiers {
    type Output = Modifiers;
    fn bitor(self, rhs: Modifiers) -> Modifiers {
        Modifiers(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for Modifiers {
    fn bitor_assign(&mut self, rhs: Modifiers) {
        self.0 |= rhs.0;
    }
}

impl Key {
    /// The modifier bit this key is, if it is a modifier key.
    pub fn modifier(self) -> Option<Modifiers> {
        match self {
            Key::LeftShift | Key::RightShift => Some(Modifiers::SHIFT),
            Key::LeftCtrl | Key::RightCtrl => Some(Modifiers::CTRL),
            Key::LeftAlt | Key::RightAlt => Some(Modifiers::ALT),
            Key::LeftSuper | Key::RightSuper => Some(Modifiers::META),
            _ => None,
        }
    }
}

/// A key press or release. `modifiers` is the modifier keys held (either side). A modifier key's own event
/// does not carry its own bit (docs/protocol.md 8.2), so that bit is cleared here; the extended bit is added
/// from the key.
pub fn key_packet(key: Key, down: bool, modifiers: Modifiers) -> InputPacket {
    let mut modifiers = modifiers;
    if let Some(own) = key.modifier() {
        modifiers = Modifiers(modifiers.0 & !own.0);
    }
    if key.is_extended() {
        modifiers |= Modifiers::EXTENDED;
    }
    let code = VK_NORMALIZED | u16::from(key.virtual_key());
    let mut fields = [0u8; 6];
    fields[0] = 0; // flags: a normalized virtual key
    fields[1..3].copy_from_slice(&code.to_le_bytes());
    fields[3] = modifiers.0;
    // fields[4..6]: zero
    packet(channel::KEYBOARD, true, if down { magic::KEY_DOWN } else { magic::KEY_UP }, &fields)
}

/// Text typed into the Host as UTF-8, split into packets of at most [`TEXT_CHUNK_MAX`] bytes that never cut a
/// character in two. Empty text gives no packets.
///
/// Sunshine on Linux types each character as Ctrl+Shift+U, its hex digits and Enter, which many apps show as
/// they are: send a character that has a key as [`key_packet`]s instead.
pub fn text_packets(text: &str) -> Vec<InputPacket> {
    let mut packets = Vec::new();
    let mut start = 0;
    while start < text.len() {
        let mut end = start;
        for (offset, ch) in text[start..].char_indices() {
            let next = start + offset + ch.len_utf8();
            if next - start > TEXT_CHUNK_MAX {
                break;
            }
            end = next;
        }
        packets.push(packet(channel::KEYBOARD, true, magic::UTF8_TEXT, &text.as_bytes()[start..end]));
        start = end;
    }
    packets
}

// ---------------------------------------------------------------------------------------------------------------
// Mouse

/// A mouse button (`BUTTON_*` in `MCC Limelight.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left = 1,
    Middle = 2,
    Right = 3,
    /// Back.
    X1 = 4,
    /// Forward.
    X2 = 5,
}

/// The pointer at `(x, y)` within a reference area of `width x height` (the Stream's size, usually); the Host
/// scales it to its desktop. The packet carries `width - 1` and `height - 1`, as moonlight-common-c sends
/// (`LiSendMousePositionEvent`: it works around a rounding error in the Host's scaling).
pub fn mouse_position_packet(x: i16, y: i16, width: i16, height: i16) -> InputPacket {
    let mut fields = [0u8; 10];
    fields[0..2].copy_from_slice(&x.to_be_bytes());
    fields[2..4].copy_from_slice(&y.to_be_bytes());
    // fields[4..6]: unused, zero
    fields[6..8].copy_from_slice(&width.saturating_sub(1).to_be_bytes());
    fields[8..10].copy_from_slice(&height.saturating_sub(1).to_be_bytes());
    packet(channel::MOUSE, true, magic::MOUSE_MOVE_ABSOLUTE, &fields)
}

/// Relative pointer motion. Deltas wider than `i16` are split over several packets.
pub fn mouse_motion_packets(dx: i32, dy: i32) -> Vec<InputPacket> {
    let mut packets = Vec::new();
    let (mut dx, mut dy) = (dx, dy);
    while dx != 0 || dy != 0 || packets.is_empty() {
        let sx = dx.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
        let sy = dy.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
        let mut fields = [0u8; 4];
        fields[0..2].copy_from_slice(&sx.to_be_bytes());
        fields[2..4].copy_from_slice(&sy.to_be_bytes());
        packets.push(packet(channel::MOUSE, true, magic::MOUSE_MOVE_RELATIVE, &fields));
        dx -= i32::from(sx);
        dy -= i32::from(sy);
    }
    packets
}

/// A mouse button press or release.
pub fn mouse_button_packet(button: MouseButton, down: bool) -> InputPacket {
    let magic = if down { magic::MOUSE_BUTTON_DOWN } else { magic::MOUSE_BUTTON_UP };
    packet(channel::MOUSE, true, magic, &[button as u8])
}

/// Vertical scroll in wheel units: [`WHEEL_DELTA`] is one notch, positive scrolls up (away from the person).
/// High-resolution devices (touchpads, free-spinning wheels) send any fraction of a notch.
pub fn scroll_packet(amount: i16) -> InputPacket {
    let a = amount.to_be_bytes();
    packet(channel::MOUSE, true, magic::SCROLL, &[a[0], a[1], a[0], a[1], 0, 0])
}

/// Horizontal scroll in wheel units (Sunshine extension): [`WHEEL_DELTA`] is one notch, positive scrolls right.
pub fn horizontal_scroll_packet(amount: i16) -> InputPacket {
    packet(channel::MOUSE, true, magic::HORIZONTAL_SCROLL, &amount.to_be_bytes())
}

// ---------------------------------------------------------------------------------------------------------------
// Touch and pen (Sunshine extension; only when the Host has FEATURE_PEN_TOUCH_EVENTS)

/// What a touch or pen event says (`LI_TOUCH_EVENT_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TouchPhase {
    Hover = 0x00,
    Down = 0x01,
    Up = 0x02,
    Move = 0x03,
    Cancel = 0x04,
    /// Pen only: the buttons changed, nothing else.
    ButtonOnly = 0x05,
    HoverLeave = 0x06,
    /// Cancel every touch (focus loss, for example).
    CancelAll = 0x07,
}

impl TouchPhase {
    /// Hover and move can be overtaken by the next one, so they may go unreliable.
    fn droppable(self) -> bool {
        matches!(self, TouchPhase::Hover | TouchPhase::Move)
    }
}

/// One touch contact. Coordinates are normalized `0.0..=1.0` over the Stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchEvent {
    pub phase: TouchPhase,
    pub pointer_id: u32,
    pub x: f32,
    pub y: f32,
    /// Pressure `0..=1` while touching, distance while hovering; 0 when unknown.
    pub pressure_or_distance: f32,
    /// Contact ellipse axes, normalized like the coordinates; 0 when unknown.
    pub contact_area_major: f32,
    pub contact_area_minor: f32,
    /// Degrees clockwise `0..360`, or [`ROTATION_UNKNOWN`].
    pub rotation: u16,
}

/// A touch packet. Hover and move go unreliable; state changes (down, up, cancel) reliable.
pub fn touch_packet(event: &TouchEvent) -> InputPacket {
    let mut fields = Vec::with_capacity(28);
    fields.push(event.phase as u8);
    fields.push(0);
    fields.extend_from_slice(&event.rotation.to_le_bytes());
    fields.extend_from_slice(&event.pointer_id.to_le_bytes());
    for v in [event.x, event.y, event.pressure_or_distance, event.contact_area_major, event.contact_area_minor] {
        fields.extend_from_slice(&v.to_le_bytes());
    }
    packet(channel::TOUCH, !event.phase.droppable(), magic::TOUCH, &fields)
}

/// The pen's tool (`LI_TOOL_TYPE_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PenTool {
    #[default]
    Unknown = 0,
    Pen = 1,
    Eraser = 2,
}

/// Pen buttons held (`LI_PEN_BUTTON_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PenButtons(pub u8);

impl PenButtons {
    pub const PRIMARY: PenButtons = PenButtons(0x01);
    pub const SECONDARY: PenButtons = PenButtons(0x02);
    pub const TERTIARY: PenButtons = PenButtons(0x04);
}

/// One pen (stylus) event. Coordinates are normalized `0.0..=1.0` over the Stream.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenEvent {
    pub phase: TouchPhase,
    pub tool: PenTool,
    pub buttons: PenButtons,
    pub x: f32,
    pub y: f32,
    /// Pressure `0..=1` while touching, distance while hovering; 0 when unknown.
    pub pressure_or_distance: f32,
    pub contact_area_major: f32,
    pub contact_area_minor: f32,
    /// Degrees clockwise `0..360`, or [`ROTATION_UNKNOWN`].
    pub rotation: u16,
    /// Degrees from the surface's normal `0..=90`, or [`TILT_UNKNOWN`].
    pub tilt: u8,
}

/// Encodes pen packets. It remembers the last tool and buttons: a hover or move only goes unreliable when they
/// did not change, so a lost packet can never lose a button press (as `MCC LiSendPenEvent` does).
#[derive(Debug, Clone, Default)]
pub struct PenEncoder {
    tool: PenTool,
    buttons: PenButtons,
}

impl PenEncoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn packet(&mut self, event: &PenEvent) -> InputPacket {
        let reliable = !(event.phase.droppable() && event.tool == self.tool && event.buttons == self.buttons);
        self.tool = event.tool;
        self.buttons = event.buttons;
        let mut fields = Vec::with_capacity(28);
        fields.extend_from_slice(&[event.phase as u8, event.tool as u8, event.buttons.0, 0]);
        for v in [event.x, event.y, event.pressure_or_distance] {
            fields.extend_from_slice(&v.to_le_bytes());
        }
        fields.extend_from_slice(&event.rotation.to_le_bytes());
        fields.extend_from_slice(&[event.tilt, 0]);
        for v in [event.contact_area_major, event.contact_area_minor] {
            fields.extend_from_slice(&v.to_le_bytes());
        }
        packet(channel::PEN, reliable, magic::PEN, &fields)
    }
}
