//! Clipboard sync: the local clipboard's text and the Host clipboard (Apollo, docs/protocol.md 9.5) kept the
//! same, both ways, during a Stream.
//!
//! When it syncs (as Artemis does): the window gaining focus (and the Stream starting) sends the local text to
//! the Host, as the person may have copied something here; the window losing focus fetches the Host's text, as
//! the person may have copied something there and is going to paste it here. A copy or cut key combo sent to the
//! Host fetches too, a moment later, while the window still has focus: Wayland's own clipboard lets only the
//! focused window set it, so the fetch on focus loss comes too late for it. That text goes through the compositor's
//! data-control protocol instead ([`Clipboard::set_text_unfocused`]). Where the compositor has none, it is put here
//! when the window gains focus again, unless the person copied something here meanwhile. No polling.
//!
//! * [`ClipboardSync`] decides what to send and what to take, with no IO, so the tests drive it with a fake
//!   [`Clipboard`]. It never echoes a text back to the side it came from, skips texts over [`MAX_SYNC_BYTES`],
//!   and stops a direction for the Stream once the Host refuses it for want of the permission.
//! * Plain Sunshine has no Host clipboard: [`ClipboardMode::TypeOnly`] syncs nothing, and the Paste as typing
//!   Key combo ([`paste_as_typing`]) types the local text as keystrokes instead (on Apollo too).
//! * [`system_clipboard`]: the platform clipboard. Desktop goes through egui-winit's, which is arboard
//!   (smithay-clipboard on Wayland, and wl-clipboard-rs while the window has no focus); Android calls the `ClipboardManager` over JNI; iOS uses `UIPasteboard`.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use lumen_proto::http::{ClipboardRefusal, HostError, HostKind};
use lumen_proto::input::InputPacket;

use crate::keymap::HostKeyboard;
use crate::mobile_keys::MobileKeys;
use crate::permissions::Refused;

/// The longest text synced either way (1 MiB). A longer one is left where it is.
pub const MAX_SYNC_BYTES: usize = 1024 * 1024;

/// The longest text Paste as typing types (16 KiB): typing goes key by key, and a stray huge clip would keep
/// the Host typing for minutes.
pub const MAX_TYPING_BYTES: usize = 16 * 1024;

/// How long after a copy or cut key combo goes to the Host its clipboard is fetched: time for the key to cross
/// the network and for the Host app to put the text on its clipboard.
pub const COPY_FETCH_DELAY: Duration = Duration::from_millis(300);

/// Whether `packet` presses a copy or cut key combo on the Host: Ctrl+C, Ctrl+X or Ctrl+Insert (with Shift too, as
/// terminals copy with Ctrl+Shift+C), or Shift+Delete. Alt or Super held makes it some other combo.
pub fn is_copy_combo(packet: &InputPacket) -> bool {
    use lumen_proto::input::{Key, Modifiers, magic};
    let b = &packet.bytes;
    // `size u32 BE | magic u32 LE | flags u8 | key code u16 LE | modifiers u8 | ...`
    if b.len() < 12 || u32::from_le_bytes([b[4], b[5], b[6], b[7]]) != magic::KEY_DOWN {
        return false;
    }
    let vk = u16::from_le_bytes([b[9], b[10]]) & 0xFF;
    let held = Modifiers(b[11]);
    if held.contains(Modifiers::ALT) || held.contains(Modifiers::META) {
        return false;
    }
    let is = |key: Key| vk == u16::from(key.virtual_key());
    if held.contains(Modifiers::CTRL) {
        is(Key::C) || is(Key::X) || is(Key::Insert)
    } else {
        held.contains(Modifiers::SHIFT) && is(Key::Delete)
    }
}

/// A clipboard that holds text: the platform's ([`system_clipboard`]) or a test's fake.
pub trait Clipboard {
    /// The clipboard's text; `None` when it is empty, holds no text, or cannot be read.
    fn text(&mut self) -> Option<String>;
    /// Puts `text` on the clipboard.
    fn set_text(&mut self, text: &str);
    /// Puts `text` on the clipboard while the window has no focus. The same as [`Clipboard::set_text`], except on
    /// Wayland. True when the text is known to be there; false when only reading it back can tell.
    fn set_text_unfocused(&mut self, text: &str) -> bool {
        self.set_text(text);
        false
    }
}

/// Whether a Stream syncs the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardMode {
    /// Apollo with the setting on: text goes both ways (as far as the Host's permissions allow).
    Sync,
    /// Plain Sunshine, or the setting off: nothing syncs; Paste as typing still types the local text.
    TypeOnly,
}

impl ClipboardMode {
    /// Sync only for Apollo (the one Host with a clipboard to reach) and only with the setting on.
    pub fn for_host(kind: HostKind, setting: bool) -> ClipboardMode {
        if setting && kind == HostKind::Apollo {
            ClipboardMode::Sync
        } else {
            ClipboardMode::TypeOnly
        }
    }
}

/// A request for the Host clipboard that [`ClipboardSync`] asks the caller to make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostRequest {
    /// Read the Host's text (`HostClient::clipboard_text`), then hand the reply to [`ClipboardSync::fetched`].
    Fetch,
    /// As [`HostRequest::Fetch`], after waiting this long: the Host app's time to put a copied text there.
    FetchAfter(Duration),
    /// Set the Host's text (`HostClient::set_clipboard_text`), then hand the reply to [`ClipboardSync::sent`].
    Send(String),
}

/// The clipboard sync of one Stream.
#[derive(Debug)]
pub struct ClipboardSync {
    mode: ClipboardMode,
    /// The text both sides last agreed on (sent to the Host or taken from it). Neither side's copy of it is
    /// synced again, so a received text is never echoed back.
    last_synced: Option<String>,
    /// The Host lets this Client read its clipboard (its permissions say so, until it answers 401).
    can_fetch: bool,
    /// The Host lets this Client set its clipboard (its permissions say so, until it answers 401).
    can_send: bool,
    /// The local clipboard's text as last known: read when the window gained focus, or put there since.
    last_local: Option<String>,
    /// A Host text put on the local clipboard while the window had no focus, and not seen there since: Wayland
    /// drops it where the compositor has no data-control protocol. [`ClipboardSync::focus_gained`] puts it there again.
    unplaced: Option<String>,
    /// The window has focus, as far as this was told.
    focused: bool,
    /// When the last copy or cut key combo asked for a fetch ([`ClipboardSync::key_sent`]).
    copy_fetch_at: Option<Instant>,
}

impl ClipboardSync {
    pub fn new(mode: ClipboardMode) -> ClipboardSync {
        ClipboardSync {
            mode,
            last_synced: None,
            can_fetch: true,
            can_send: true,
            last_local: None,
            unplaced: None,
            focused: false,
            copy_fetch_at: None,
        }
    }

    /// Leaves out the directions the Host said beforehand it refuses, so nothing is asked in vain.
    pub fn without(mut self, refused: &Refused) -> ClipboardSync {
        self.can_send &= !refused.clipboard_set;
        self.can_fetch &= !refused.clipboard_read;
        self
    }

    pub fn mode(&self) -> ClipboardMode {
        self.mode
    }

    /// True while the Host lets this Client read its clipboard.
    pub fn can_fetch(&self) -> bool {
        self.mode == ClipboardMode::Sync && self.can_fetch
    }

    /// True while the Host lets this Client set its clipboard.
    pub fn can_send(&self) -> bool {
        self.mode == ClipboardMode::Sync && self.can_send
    }

    /// The Stream started, or the window gained focus: send the local text unless the Host has it already. When
    /// it is still the old text because the Host's newer one was dropped here, put the Host's here instead.
    pub fn focus_gained(&mut self, local: &mut dyn Clipboard) -> Option<HostRequest> {
        self.focused = true;
        if !self.can_send() {
            return None;
        }
        let text = local.text().filter(|t| !t.is_empty())?;
        let unplaced = self.unplaced.take();
        if same_text(self.last_synced.as_deref(), &text) {
            self.last_local = Some(text);
            return None;
        }
        if let Some(host_text) = unplaced
            && same_text(self.last_local.as_deref(), &text)
        {
            local.set_text(&host_text);
            self.last_local = Some(host_text);
            return None;
        }
        self.last_local = Some(text.clone());
        if text.len() > MAX_SYNC_BYTES {
            tracing::info!(
                bytes = text.len(),
                "local clipboard text too long to send to the Host"
            );
            return None;
        }
        Some(HostRequest::Send(text))
    }

    /// The window lost focus: fetch the Host's text.
    pub fn focus_lost(&mut self) -> Option<HostRequest> {
        self.focused = false;
        self.can_fetch().then_some(HostRequest::Fetch)
    }

    /// `packet` went to the Host at `now`. When it presses a copy or cut key combo ([`is_copy_combo`]), fetch
    /// the Host's text [`COPY_FETCH_DELAY`] later, while this window still has the keyboard focus: on Wayland
    /// without a data-control protocol only the focused window can set the clipboard, so the fetch when focus
    /// leaves lands too late there (smithay-clipboard drops it). A held combo's key repeats ask once per [`COPY_FETCH_DELAY`].
    pub fn key_sent(&mut self, packet: &InputPacket, now: Instant) -> Option<HostRequest> {
        if !self.can_fetch() || !is_copy_combo(packet) {
            return None;
        }
        if self
            .copy_fetch_at
            .is_some_and(|at| now.saturating_duration_since(at) < COPY_FETCH_DELAY)
        {
            return None;
        }
        self.copy_fetch_at = Some(now);
        Some(HostRequest::FetchAfter(COPY_FETCH_DELAY))
    }

    /// The reply to a [`HostRequest::Send`] of `text`.
    pub fn sent(&mut self, text: String, reply: Result<(), HostError>) {
        match reply {
            Ok(()) => self.last_synced = Some(text),
            Err(e) => {
                if self.refused(&e) {
                    self.can_send = false;
                }
                tracing::info!("could not set the Host clipboard: {e}");
            }
        }
    }

    /// The reply to a [`HostRequest::Fetch`]: put the Host's text on `local` when it is new.
    pub fn fetched(&mut self, reply: Result<String, HostError>, local: &mut dyn Clipboard) {
        let text = match reply {
            Ok(text) => text,
            Err(e) => {
                if self.refused(&e) {
                    self.can_fetch = false;
                }
                tracing::info!("could not read the Host clipboard: {e}");
                return;
            }
        };
        // Empty: the Host's clipboard holds no text (or nothing); keep the local one.
        if text.is_empty() || self.last_synced.as_deref() == Some(text.as_str()) {
            return;
        }
        if text.len() > MAX_SYNC_BYTES {
            tracing::info!(bytes = text.len(), "Host clipboard text too long to take");
            return;
        }
        let here = local.text();
        // Copied here after the window lost focus and before this reply: keep it. It goes to the Host on return.
        if !self.focused
            && self.can_send()
            && let (Some(here), Some(known)) = (&here, &self.last_local)
            && !same_text(Some(known), here)
            && !same_text(Some(&text), here)
        {
            self.unplaced = None;
            return;
        }
        let mut landed = self.focused;
        if here.as_deref() != Some(text.as_str()) {
            if self.focused {
                local.set_text(&text);
            } else {
                landed = local.set_text_unfocused(&text);
            }
        }
        // Without focus, reading the same text back also tells that it landed: Wayland may let such a window read
        // the clipboard while it drops what that window sets.
        if landed || same_text(local.text().as_deref(), &text) {
            self.last_local = Some(text.clone());
            self.unplaced = None;
        } else {
            self.unplaced = Some(text.clone());
        }
        self.last_synced = Some(text);
    }

    /// True when `e` says the Host does not give this Client the clipboard permission: that holds for the rest
    /// of the Stream. Other errors (no Stream yet, the network) may pass.
    fn refused(&self, e: &HostError) -> bool {
        matches!(
            e,
            HostError::ClipboardRefused(ClipboardRefusal::NoPermission)
        )
    }
}

/// Whether `known` is `text`, line ends aside: a Windows Host's text has CRLF, and the Wayland clipboard reads it
/// back with LF.
fn same_text(known: Option<&str>, text: &str) -> bool {
    known.is_some_and(|k| k == text || k.replace("\r\n", "\n") == text.replace("\r\n", "\n"))
}

/// Why Paste as typing typed nothing.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PasteRefusal {
    #[error("the clipboard holds no text")]
    Empty,
    #[error("the clipboard text is too long to type ({0} bytes, at most {MAX_TYPING_BYTES})")]
    TooLong(usize),
}

/// Paste as typing: the input packets that type `local`'s text on the Host (any Host; Sunshine's one way to
/// get text across).
///
/// The text is typed as the Soft keyboard's is ([`MobileKeys::commit_text`]): US-layout key presses for plain
/// text, Enter and Tab, and Unicode packets only for other characters, because Sunshine on Linux types those
/// as hex codes. Nothing a Host sends says for every Host whether it runs Linux, so every Host gets keys.
/// Keys the Host still holds in `kb` are let go first, so a held Ctrl does not turn the text into shortcuts.
pub fn paste_as_typing(
    local: &mut dyn Clipboard,
    kb: &mut HostKeyboard,
) -> Result<Vec<InputPacket>, PasteRefusal> {
    let text = local
        .text()
        .filter(|t| !t.is_empty())
        .ok_or(PasteRefusal::Empty)?;
    if text.len() > MAX_TYPING_BYTES {
        return Err(PasteRefusal::TooLong(text.len()));
    }
    let mut packets = kb.release_all();
    packets.extend(MobileKeys::new().commit_text(&text, kb));
    Ok(packets)
}

/// How many of Paste as typing's packets go to the Host at a time ([`TypingPace`]).
pub const TYPING_BATCH: usize = 2;

/// How long Paste as typing waits between batches: [`TYPING_BATCH`] packets every 2 ms is about one character
/// per 2 ms, so 179 bytes take about half a second and the 16 KiB limit tens of seconds.
pub const TYPING_EVERY: Duration = Duration::from_millis(2);

/// Paces Paste as typing's key packets, so a Linux Host's uinput keyboard is not handed hundreds of keys in the
/// same millisecond: the kernel's buffer for that device then fills before the compositor reads it, and runs of
/// characters are lost (B79). A Stream's other input sent while typed packets still wait goes behind them, so
/// the order stays the order it was sent in; it is not paced itself, and goes out with the batch before it. No
/// IO: the session sends what it returns, and the tests drive it with their own clock.
#[derive(Debug, Default)]
pub struct TypingPace {
    /// Each packet, and whether it was typed (paced) or other input.
    waiting: VecDeque<(bool, InputPacket)>,
    next: Option<Instant>,
}

impl TypingPace {
    pub fn new() -> TypingPace {
        TypingPace::default()
    }

    /// Queues typed `packets`; returns what to send now (a batch, when nothing was waiting before).
    pub fn typed(&mut self, packets: Vec<InputPacket>, now: Instant) -> Vec<InputPacket> {
        self.waiting.extend(packets.into_iter().map(|p| (true, p)));
        if self.next.is_none() {
            self.due(now)
        } else {
            Vec::new()
        }
    }

    /// Other input: sent at once (returned) when no typed packet waits, else queued behind them.
    pub fn input(&mut self, packet: InputPacket) -> Option<InputPacket> {
        if self.waiting.is_empty() {
            Some(packet)
        } else {
            self.waiting.push_back((false, packet));
            None
        }
    }

    /// The packets due at `now`: once the wait since the last batch is over, the next [`TYPING_BATCH`] typed
    /// packets and all other input up to the typed packet after them; else none.
    pub fn due(&mut self, now: Instant) -> Vec<InputPacket> {
        if self.next.is_some_and(|at| now < at) {
            return Vec::new();
        }
        let mut batch = Vec::new();
        let mut typed = 0;
        while let Some((is_typed, _)) = self.waiting.front() {
            if *is_typed {
                if typed == TYPING_BATCH {
                    break;
                }
                typed += 1;
            }
            batch.extend(self.waiting.pop_front().map(|(_, p)| p));
        }
        self.next = (!self.waiting.is_empty()).then(|| now + TYPING_EVERY);
        batch
    }

    /// When the next batch is due; `None` when nothing waits.
    pub fn next_at(&self) -> Option<Instant> {
        self.next
    }

    /// How many packets still wait.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }
}

/// The platform clipboard. On desktop that is egui-winit's (arboard, or smithay-clipboard on Wayland), so
/// egui's own copy and paste share it; phones reach their system clipboard directly, as egui-winit has none
/// there.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn system_clipboard(egui: &mut egui_winit::State) -> impl Clipboard + '_ {
    EguiClipboard(egui)
}

/// The platform clipboard: Android's `ClipboardManager`.
#[cfg(target_os = "android")]
pub fn system_clipboard(_egui: &mut egui_winit::State) -> impl Clipboard + '_ {
    android::AndroidClipboard
}

/// The platform clipboard: iOS's general `UIPasteboard`.
#[cfg(target_os = "ios")]
pub fn system_clipboard(_egui: &mut egui_winit::State) -> impl Clipboard + '_ {
    ios::IosClipboard
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
struct EguiClipboard<'a>(&'a mut egui_winit::State);

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl Clipboard for EguiClipboard<'_> {
    fn text(&mut self) -> Option<String> {
        self.0.clipboard_text()
    }

    fn set_text(&mut self, text: &str) {
        self.0.set_clipboard_text(text.to_string());
    }

    #[cfg(target_os = "linux")]
    fn set_text_unfocused(&mut self, text: &str) -> bool {
        let landed = wayland::set_text(text);
        if !landed {
            self.set_text(text);
        }
        landed
    }
}

#[cfg(target_os = "linux")]
mod wayland {
    //! The Wayland clipboard without focus: the compositor's data-control protocol (ext or wlr), over a connection
    //! of its own. arboard uses the same crate, but falls back to X11 without saying so.

    use wl_clipboard_rs::copy::{Error, MimeType, Options, Source};

    /// Puts `text` on the clipboard. False when that is not possible: no Wayland, or a compositor without the
    /// protocol. A thread serves the text to other apps until something else is copied.
    pub fn set_text(text: &str) -> bool {
        // On X11 a window without focus can set the clipboard itself.
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return false;
        }
        let source = Source::Bytes(text.as_bytes().into());
        match Options::new().copy(source, MimeType::Text) {
            Ok(()) => true,
            Err(e @ Error::MissingProtocol { .. }) => {
                tracing::debug!("the clipboard cannot be set without focus: {e}");
                false
            }
            Err(e) => {
                tracing::info!("could not set the Wayland clipboard without focus: {e}");
                false
            }
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    //! `ClipboardManager` over JNI, through the activity that android-activity records in ndk-context.

    use jni::JavaVM;
    use jni::objects::{JObject, JString, JValue};

    pub struct AndroidClipboard;

    impl super::Clipboard for AndroidClipboard {
        fn text(&mut self) -> Option<String> {
            match with_manager(|env, manager| {
                let clip = env
                    .call_method(
                        manager,
                        "getPrimaryClip",
                        "()Landroid/content/ClipData;",
                        &[],
                    )?
                    .l()?;
                if clip.is_null() {
                    return Ok(None);
                }
                if env.call_method(&clip, "getItemCount", "()I", &[])?.i()? < 1 {
                    return Ok(None);
                }
                let item = env
                    .call_method(
                        &clip,
                        "getItemAt",
                        "(I)Landroid/content/ClipData$Item;",
                        &[JValue::Int(0)],
                    )?
                    .l()?;
                let text = env
                    .call_method(&item, "getText", "()Ljava/lang/CharSequence;", &[])?
                    .l()?;
                if text.is_null() {
                    return Ok(None);
                }
                let text = JString::from(
                    env.call_method(&text, "toString", "()Ljava/lang/String;", &[])?
                        .l()?,
                );
                let text: String = env.get_string(&text)?.into();
                Ok(Some(text))
            }) {
                Ok(text) => text,
                Err(e) => {
                    tracing::info!("could not read the Android clipboard: {e}");
                    None
                }
            }
        }

        fn set_text(&mut self, text: &str) {
            let result = with_manager(|env, manager| {
                let label = env.new_string("lumen")?;
                let text = env.new_string(text)?;
                let clip = env
                    .call_static_method(
                        "android/content/ClipData",
                        "newPlainText",
                        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                        &[JValue::Object(&label), JValue::Object(&text)],
                    )?
                    .l()?;
                env.call_method(
                    manager,
                    "setPrimaryClip",
                    "(Landroid/content/ClipData;)V",
                    &[JValue::Object(&clip)],
                )?;
                Ok(())
            });
            if let Err(e) = result {
                tracing::info!("could not set the Android clipboard: {e}");
            }
        }
    }

    /// Runs `f` with the activity's `ClipboardManager`, clearing any Java exception it leaves.
    fn with_manager<T>(
        f: impl FnOnce(&mut jni::JNIEnv, &JObject) -> jni::errors::Result<T>,
    ) -> jni::errors::Result<T> {
        let context = ndk_context::android_context();
        // SAFETY: android-activity sets ndk-context's VM and activity pointers before `android_main` runs and
        // keeps them valid for the process.
        let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }?;
        let mut env = vm.attach_current_thread()?;
        let activity = unsafe { JObject::from_raw(context.context().cast()) };
        let result = (|| {
            let service = env.new_string("clipboard")?;
            let manager = env
                .call_method(
                    &activity,
                    "getSystemService",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    &[JValue::Object(&service)],
                )?
                .l()?;
            f(&mut env, &manager)
        })();
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_clear();
        }
        // `activity` is a global reference android-activity owns; a `JObject` going out of scope leaves it be.
        result
    }
}

#[cfg(target_os = "ios")]
mod ios {
    //! The general `UIPasteboard`.

    use objc2_foundation::NSString;
    use objc2_ui_kit::UIPasteboard;

    pub struct IosClipboard;

    impl super::Clipboard for IosClipboard {
        fn text(&mut self) -> Option<String> {
            let board = UIPasteboard::generalPasteboard();
            // SAFETY: called from the app's main thread, where the shell's event loop runs.
            unsafe { board.string() }.map(|s| s.to_string())
        }

        fn set_text(&mut self, text: &str) {
            let board = UIPasteboard::generalPasteboard();
            let text = NSString::from_str(text);
            // SAFETY: as above.
            unsafe { board.setString(Some(&text)) };
        }
    }
}
