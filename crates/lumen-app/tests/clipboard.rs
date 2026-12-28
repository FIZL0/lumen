//! Clipboard sync (`lumen_app::clipboard`) with a fake local clipboard: a received text is not echoed back, texts
//! over the size limits stay where they are, the Host's permission refusals stop a direction, and plain Sunshine
//! syncs nothing while Paste as typing types the text.

use lumen_app::clipboard::{
    COPY_FETCH_DELAY, Clipboard, ClipboardMode, ClipboardSync, HostRequest, MAX_SYNC_BYTES, MAX_TYPING_BYTES,
    PasteRefusal, TYPING_BATCH, TYPING_EVERY, TypingPace, paste_as_typing,
};
use std::time::{Duration, Instant};
use lumen_app::keymap::HostKeyboard;
use lumen_proto::http::{ClipboardRefusal, HostError, HostKind};
use lumen_proto::input::{InputPacket, Key, Modifiers, key_packet, magic, text_packets};

/// A local clipboard that counts its writes.
#[derive(Default)]
struct FakeClipboard {
    text: Option<String>,
    sets: usize,
}

impl FakeClipboard {
    fn with(text: &str) -> Self {
        FakeClipboard {
            text: Some(text.into()),
            sets: 0,
        }
    }
}

impl Clipboard for FakeClipboard {
    fn text(&mut self) -> Option<String> {
        self.text.clone()
    }

    fn set_text(&mut self, text: &str) {
        self.text = Some(text.into());
        self.sets += 1;
    }
}

fn apollo() -> ClipboardSync {
    ClipboardSync::new(ClipboardMode::for_host(HostKind::Apollo, true))
}

fn refused(why: ClipboardRefusal) -> HostError {
    HostError::ClipboardRefused(why)
}

#[test]
fn mode_syncs_only_apollo_with_the_setting_on() {
    assert_eq!(
        ClipboardMode::for_host(HostKind::Apollo, true),
        ClipboardMode::Sync
    );
    assert_eq!(
        ClipboardMode::for_host(HostKind::Apollo, false),
        ClipboardMode::TypeOnly
    );
    assert_eq!(
        ClipboardMode::for_host(HostKind::Sunshine, true),
        ClipboardMode::TypeOnly
    );
    assert_eq!(
        ClipboardMode::for_host(HostKind::Sunshine, false),
        ClipboardMode::TypeOnly
    );
}

#[test]
fn focus_gained_sends_the_local_text() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("copied here");
    assert_eq!(
        sync.focus_gained(&mut local),
        Some(HostRequest::Send("copied here".into()))
    );
}

#[test]
fn an_empty_local_clipboard_sends_nothing() {
    let mut sync = apollo();
    assert_eq!(sync.focus_gained(&mut FakeClipboard::default()), None);
    assert_eq!(sync.focus_gained(&mut FakeClipboard::with("")), None);
}

#[test]
fn focus_lost_fetches_the_host_text() {
    let mut sync = apollo();
    assert_eq!(sync.focus_lost(), Some(HostRequest::Fetch));
}

/// The packets the Host gets for pressing `keys` in order and holding them, as the Stream's keyboard sends them.
fn chord(keys: &[Key]) -> Vec<InputPacket> {
    let mut kb = HostKeyboard::default();
    keys.iter().map(|&k| kb.packet(k, true)).collect()
}

/// What `sync` asks of the Host clipboard for each of `packets`, all sent at `now`.
fn asked(sync: &mut ClipboardSync, packets: &[InputPacket], now: Instant) -> Vec<HostRequest> {
    packets.iter().filter_map(|p| sync.key_sent(p, now)).collect()
}

const SOON: HostRequest = HostRequest::FetchAfter(COPY_FETCH_DELAY);

#[test]
fn a_copy_or_cut_key_combo_fetches_the_host_text_soon() {
    // Wayland (B82): fetched while the window still has focus, as the fetch on focus loss lands too late there.
    let now = Instant::now();
    for keys in [
        &[Key::LeftCtrl, Key::C][..],
        &[Key::RightCtrl, Key::X],
        &[Key::LeftCtrl, Key::Insert],
        &[Key::LeftShift, Key::Delete],
        &[Key::LeftCtrl, Key::LeftShift, Key::C],
    ] {
        let mut sync = apollo();
        assert_eq!(asked(&mut sync, &chord(keys), now), vec![SOON], "{keys:?}");
    }
}

#[test]
fn other_keys_and_combos_fetch_nothing() {
    let now = Instant::now();
    for keys in [
        &[Key::C][..],
        &[Key::LeftCtrl],
        &[Key::LeftCtrl, Key::V],
        &[Key::LeftShift, Key::Insert],
        &[Key::Delete],
        &[Key::LeftCtrl, Key::Delete],
        &[Key::LeftCtrl, Key::LeftAlt, Key::C],
        &[Key::LeftSuper, Key::C],
    ] {
        let mut sync = apollo();
        assert_eq!(asked(&mut sync, &chord(keys), now), vec![], "{keys:?}");
    }
    // Letting go of the C of Ctrl+C is no new copy.
    let mut sync = apollo();
    let up = key_packet(Key::C, false, Modifiers::CTRL);
    assert_eq!(asked(&mut sync, &[up], now), vec![]);
}

#[test]
fn a_held_copy_combo_fetches_once_per_delay() {
    let mut sync = apollo();
    let start = Instant::now();
    let press = key_packet(Key::C, true, Modifiers::CTRL);
    assert_eq!(sync.key_sent(&press, start), Some(SOON));
    // Key repeats while held.
    assert_eq!(sync.key_sent(&press, start + Duration::from_millis(30)), None);
    assert_eq!(sync.key_sent(&press, start + COPY_FETCH_DELAY / 2), None);
    // A copy again once the last fetch is due.
    assert_eq!(sync.key_sent(&press, start + COPY_FETCH_DELAY), Some(SOON));
}

#[test]
fn a_copy_combo_fetches_nothing_without_sync_or_the_read_permission() {
    let now = Instant::now();
    let press = key_packet(Key::C, true, Modifiers::CTRL);
    let mut sunshine = ClipboardSync::new(ClipboardMode::for_host(HostKind::Sunshine, true));
    assert_eq!(sunshine.key_sent(&press, now), None);
    let mut off = ClipboardSync::new(ClipboardMode::for_host(HostKind::Apollo, false));
    assert_eq!(off.key_sent(&press, now), None);
    let mut no_read = apollo();
    no_read.fetched(Err(refused(ClipboardRefusal::NoPermission)), &mut FakeClipboard::default());
    assert_eq!(no_read.key_sent(&press, now), None);
}

#[test]
fn a_fetched_text_lands_locally_and_is_not_echoed_back() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("old");
    sync.fetched(Ok("from the Host".into()), &mut local);
    assert_eq!(local.text.as_deref(), Some("from the Host"));
    assert_eq!(local.sets, 1);

    // Back in the window: the local clipboard holds the Host's text, which must not go back.
    assert_eq!(sync.focus_gained(&mut local), None);
}

#[test]
fn a_sent_text_is_not_taken_back_from_the_host() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("mine");
    let Some(HostRequest::Send(text)) = sync.focus_gained(&mut local) else {
        panic!("expected a send");
    };
    sync.sent(text, Ok(()));

    // The Host now has the same text: fetching it writes nothing locally, and it is not sent again.
    sync.fetched(Ok("mine".into()), &mut local);
    assert_eq!(local.sets, 0);
    assert_eq!(sync.focus_gained(&mut local), None);
}

/// A local clipboard as on Wayland (B127): while the window has no focus it drops what is put on it, and it reads
/// back with LF line ends (smithay-clipboard does both). Without focus it can still be read where the compositor
/// has a data-control protocol (sway), and reads as nothing elsewhere. With `sets_unfocused`, that protocol also
/// takes what is put there without focus (B130).
struct WaylandClipboard {
    text: Option<String>,
    focused: bool,
    reads_unfocused: bool,
    sets_unfocused: bool,
}

impl Clipboard for WaylandClipboard {
    fn text(&mut self) -> Option<String> {
        let text = self.text.as_ref().filter(|_| self.focused || self.reads_unfocused)?;
        Some(text.replace("\r\n", "\n"))
    }

    fn set_text(&mut self, text: &str) {
        if self.focused {
            self.text = Some(text.into());
        }
    }

    fn set_text_unfocused(&mut self, text: &str) -> bool {
        assert!(!self.focused, "only for a window without focus");
        if self.sets_unfocused {
            self.text = Some(text.into());
        }
        self.sets_unfocused
    }
}

/// A Stream in a focused Wayland window.
struct WaylandStream {
    sync: ClipboardSync,
    local: WaylandClipboard,
    /// The Host clipboard's text.
    host: String,
}

impl WaylandStream {
    /// Starts with `local` on this computer's clipboard, sent to the Host when there is any.
    fn start(local: Option<&str>, reads_unfocused: bool) -> Self {
        let mut stream = WaylandStream {
            sync: apollo(),
            local: WaylandClipboard {
                text: local.map(Into::into),
                focused: false,
                reads_unfocused,
                sets_unfocused: false,
            },
            host: String::new(),
        };
        stream.come_back();
        stream
    }

    /// The Host's text is fetched, as after a copy key combo.
    fn fetch(&mut self) {
        self.sync.fetched(Ok(self.host.clone()), &mut self.local);
    }

    /// The window loses focus, and the Host's reply comes after that.
    fn leave(&mut self) {
        self.local.focused = false;
        assert_eq!(self.sync.focus_lost(), Some(HostRequest::Fetch));
        self.fetch();
    }

    /// The window gains focus; what it sends reaches the Host.
    fn come_back(&mut self) {
        self.local.focused = true;
        if let Some(HostRequest::Send(text)) = self.sync.focus_gained(&mut self.local) {
            self.host = text.clone();
            self.sync.sent(text, Ok(()));
        }
    }

    #[track_caller]
    fn both_hold(&self, text: &str) {
        assert_eq!(self.host, text, "the Host's clipboard");
        assert_eq!(self.local.text.as_deref(), Some(text), "the local clipboard");
    }
}

#[test]
fn a_host_text_wayland_dropped_is_put_here_on_return_not_overwritten() {
    for reads_unfocused in [true, false] {
        let mut s = WaylandStream::start(Some("A"), reads_unfocused);
        s.both_hold("A");
        // Copied on the Host from a menu: no copy key combo.
        s.host = "B".into();
        s.leave();
        s.come_back();
        s.both_hold("B");
        // And it stays so.
        s.leave();
        s.come_back();
        s.both_hold("B");
    }
}

#[test]
fn a_menu_copy_is_here_while_away_where_wayland_can_set_without_focus() {
    // B130. Readable without focus or not.
    for reads_unfocused in [true, false] {
        for text in ["B", "one\r\ntwo"] {
            let mut s = WaylandStream::start(Some("A"), reads_unfocused);
            s.local.sets_unfocused = true;
            s.host = text.into();
            s.leave();
            s.both_hold(text);
            // Back in the window: nothing changes, and nothing goes back to the Host.
            s.come_back();
            s.both_hold(text);
            // A text copied here while away still wins.
            s.leave();
            s.local.text = Some("C".into());
            s.come_back();
            s.both_hold("C");
            // So does the old text, copied here again after the Host's landed.
            s.host = text.into();
            s.leave();
            s.both_hold(text);
            s.local.text = Some("C".into());
            s.come_back();
            s.both_hold("C");
        }
    }
}

#[test]
fn a_text_copied_here_before_the_late_reply_is_kept() {
    let mut s = WaylandStream::start(Some("A"), true);
    s.local.sets_unfocused = true;
    s.host = "B".into();
    s.local.focused = false;
    assert_eq!(s.sync.focus_lost(), Some(HostRequest::Fetch));
    s.local.text = Some("C".into());
    s.fetch();
    assert_eq!(s.local.text.as_deref(), Some("C"));
    s.come_back();
    s.both_hold("C");
}

#[test]
fn a_host_text_still_lands_where_the_host_takes_none_from_here() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("A");
    sync.focus_gained(&mut local);
    sync.sent("A".into(), Err(refused(ClipboardRefusal::NoPermission)));
    sync.focus_lost();
    // Copied here on an earlier visit elsewhere: it never goes to the Host, so it does not hold the Host's back.
    local.text = Some("C".into());
    sync.fetched(Ok("B".into()), &mut local);
    assert_eq!(local.text.as_deref(), Some("B"));
}

#[test]
fn a_text_copied_here_while_away_still_wins_on_wayland() {
    for reads_unfocused in [true, false] {
        let mut s = WaylandStream::start(Some("A"), reads_unfocused);
        s.host = "B".into();
        s.leave();
        s.local.text = Some("C".into());
        s.come_back();
        s.both_hold("C");
        // B is not brought back later, even with the first text copied here again.
        s.leave();
        s.local.text = Some("A".into());
        s.come_back();
        s.both_hold("A");
    }
}

#[test]
fn the_old_text_copied_here_again_wins_where_the_host_text_landed() {
    // Not Wayland: a window without focus can set the clipboard.
    let mut sync = apollo();
    let mut local = FakeClipboard::with("A");
    assert!(sync.focus_gained(&mut local).is_some());
    sync.sent("A".into(), Ok(()));
    sync.focus_lost();
    sync.fetched(Ok("B".into()), &mut local);
    assert_eq!(local.text.as_deref(), Some("B"));
    local.text = Some("A".into());
    assert_eq!(
        sync.focus_gained(&mut local),
        Some(HostRequest::Send("A".into()))
    );
}

#[test]
fn a_menu_copy_after_a_key_combo_copy_is_kept_on_wayland() {
    // With and without a text here at the start, and with a Windows Host's line ends.
    for (start, reads_unfocused) in [
        (Some("A"), true),
        (Some("A"), false),
        (None, true),
        (None, false),
    ] {
        let mut s = WaylandStream::start(start, reads_unfocused);
        s.host = "one\r\ntwo".into();
        s.fetch();
        s.both_hold("one\r\ntwo");
        s.host = "B".into();
        s.leave();
        s.come_back();
        s.both_hold("B");
    }
}

#[test]
fn a_host_text_with_crlf_is_not_sent_back() {
    let mut s = WaylandStream::start(Some("A"), true);
    s.host = "one\r\ntwo".into();
    s.leave();
    s.come_back();
    s.leave();
    s.come_back();
    s.both_hold("one\r\ntwo");
}

#[test]
fn a_new_copy_on_either_side_still_syncs() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("first");
    sync.fetched(Ok("first".into()), &mut local);
    assert_eq!(local.sets, 0, "the same text is not written again");

    local.text = Some("second".into());
    assert_eq!(
        sync.focus_gained(&mut local),
        Some(HostRequest::Send("second".into()))
    );
    sync.sent("second".into(), Ok(()));

    sync.fetched(Ok("third".into()), &mut local);
    assert_eq!(local.text.as_deref(), Some("third"));
}

#[test]
fn a_failed_send_is_tried_again_next_time() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("mine");
    sync.sent("mine".into(), Err(refused(ClipboardRefusal::NoStream)));
    assert_eq!(
        sync.focus_gained(&mut local),
        Some(HostRequest::Send("mine".into()))
    );
}

#[test]
fn an_empty_host_clipboard_keeps_the_local_text() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("mine");
    sync.fetched(Ok(String::new()), &mut local);
    assert_eq!(local.text.as_deref(), Some("mine"));
    assert_eq!(local.sets, 0);
}

#[test]
fn texts_over_the_sync_limit_stay_where_they_are() {
    let mut sync = apollo();
    let big = "x".repeat(MAX_SYNC_BYTES + 1);
    let mut local = FakeClipboard::with(&big);
    assert_eq!(sync.focus_gained(&mut local), None);

    let mut local = FakeClipboard::with("mine");
    sync.fetched(Ok(big), &mut local);
    assert_eq!(local.text.as_deref(), Some("mine"));

    // Exactly at the limit still syncs.
    let edge = "y".repeat(MAX_SYNC_BYTES);
    let mut local = FakeClipboard::with(&edge);
    assert_eq!(sync.focus_gained(&mut local), Some(HostRequest::Send(edge)));
}

#[test]
fn no_read_permission_stops_fetching_only() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("mine");
    sync.fetched(Err(refused(ClipboardRefusal::NoPermission)), &mut local);
    assert_eq!(sync.focus_lost(), None);
    assert!(!sync.can_fetch());
    assert_eq!(
        sync.focus_gained(&mut local),
        Some(HostRequest::Send("mine".into()))
    );
}

#[test]
fn no_set_permission_stops_sending_only() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("mine");
    sync.sent("mine".into(), Err(refused(ClipboardRefusal::NoPermission)));
    assert_eq!(sync.focus_gained(&mut local), None);
    assert!(!sync.can_send());
    assert_eq!(sync.focus_lost(), Some(HostRequest::Fetch));
}

#[test]
fn no_stream_yet_or_a_network_error_keeps_syncing() {
    let mut sync = apollo();
    let mut local = FakeClipboard::with("mine");
    sync.fetched(Err(refused(ClipboardRefusal::NoStream)), &mut local);
    sync.fetched(Err(HostError::Http(500)), &mut local);
    assert_eq!(sync.focus_lost(), Some(HostRequest::Fetch));
    assert_eq!(local.sets, 0);
}

#[test]
fn sunshine_syncs_nothing() {
    let mut sync = ClipboardSync::new(ClipboardMode::for_host(HostKind::Sunshine, true));
    let mut local = FakeClipboard::with("mine");
    assert_eq!(sync.focus_gained(&mut local), None);
    assert_eq!(sync.focus_lost(), None);
    assert!(!sync.can_fetch() && !sync.can_send());
}

#[test]
fn the_setting_off_syncs_nothing_with_apollo() {
    let mut sync = ClipboardSync::new(ClipboardMode::for_host(HostKind::Apollo, false));
    assert_eq!(sync.focus_gained(&mut FakeClipboard::with("mine")), None);
    assert_eq!(sync.focus_lost(), None);
}

/// What Paste as typing sends for a clipboard holding `text`.
fn pasted(text: &str) -> Vec<InputPacket> {
    let mut local = FakeClipboard::with(text);
    let packets = paste_as_typing(&mut local, &mut HostKeyboard::default()).unwrap();
    assert_eq!(local.sets, 0, "typing leaves the clipboard alone");
    packets
}

fn is_text(p: &InputPacket) -> bool {
    p.bytes[4..8] == magic::UTF8_TEXT.to_le_bytes()
}

/// A key pressed and let go, with Shift around it when `shift`.
fn tap(key: Key, shift: bool) -> Vec<InputPacket> {
    let held = if shift {
        Modifiers::SHIFT
    } else {
        Modifiers::NONE
    };
    let mut packets = vec![key_packet(key, true, held), key_packet(key, false, held)];
    if shift {
        packets.insert(0, key_packet(Key::LeftShift, true, held));
        packets.push(key_packet(Key::LeftShift, false, Modifiers::NONE));
    }
    packets
}

// B44: Sunshine on Linux types a text packet as Ctrl+Shift+U, hex digits, Enter, so a shell ran "65", "63", ...
#[test]
fn plain_ascii_is_pasted_as_key_presses() {
    use Key::*;
    let want: Vec<_> = [E, C, H, O, Space, P, A, S, T, E, D]
        .into_iter()
        .flat_map(|k| tap(k, false))
        .collect();
    let got = pasted("echo pasted");
    assert!(!got.iter().any(is_text), "a Unicode packet was sent");
    assert_eq!(got, want);
}

#[test]
fn shifted_characters_enter_and_tab_are_pasted_as_key_presses() {
    let want: Vec<_> = [
        (Key::H, true),
        (Key::I, false),
        (Key::Digit1, true),
        (Key::Tab, false),
        (Key::Slash, false),
        (Key::Enter, false),
        (Key::Enter, false),
    ]
    .into_iter()
    .flat_map(|(k, shift)| tap(k, shift))
    .collect();
    assert_eq!(pasted("Hi!\t/\r\n\n"), want);
}

#[test]
fn every_printable_ascii_character_is_pasted_without_a_unicode_packet() {
    let ascii: String = (' '..='~').collect();
    assert!(!pasted(&ascii).iter().any(is_text));
}

#[test]
fn other_characters_are_pasted_as_unicode_packets() {
    let mut want = tap(Key::H, false);
    want.extend(text_packets("é"));
    want.extend(tap(Key::L, false));
    want.extend(text_packets("✓"));
    assert_eq!(pasted("hél✓"), want);
}

#[test]
fn keys_the_host_still_holds_are_let_go_before_the_paste() {
    let mut kb = HostKeyboard::default();
    kb.packet(Key::LeftCtrl, true);
    let mut want = vec![key_packet(Key::LeftCtrl, false, Modifiers::NONE)];
    want.extend(tap(Key::C, false));
    assert_eq!(
        paste_as_typing(&mut FakeClipboard::with("c"), &mut kb),
        Ok(want)
    );
}

#[test]
fn sunshine_fallback_refuses_empty_and_too_long_texts() {
    let mut kb = HostKeyboard::default();
    assert_eq!(
        paste_as_typing(&mut FakeClipboard::default(), &mut kb),
        Err(PasteRefusal::Empty)
    );
    assert_eq!(
        paste_as_typing(&mut FakeClipboard::with(""), &mut kb),
        Err(PasteRefusal::Empty)
    );
    let long = "z".repeat(MAX_TYPING_BYTES + 1);
    assert_eq!(
        paste_as_typing(&mut FakeClipboard::with(&long), &mut kb),
        Err(PasteRefusal::TooLong(MAX_TYPING_BYTES + 1))
    );
    assert!(
        paste_as_typing(
            &mut FakeClipboard::with(&"z".repeat(MAX_TYPING_BYTES)),
            &mut kb
        )
        .is_ok()
    );
}

/// B79's text: 179 bytes, five lines, capitals, every ASCII symbol, a tab and trailing spaces.
const LONG_PASTE: &str = "Hello, World! The QUICK brown Fox #42\n~`!@#$%^&*()-_=+[]{}\\|;:'\",.<>/?\n\tA tab first, two spaces last  \necho \"$HOME\" && ls -la | grep -v x > /dev/null\nLast line: MiXeD 0123456789.\n";

/// Runs `pace` to the end as the session does, each batch at the time it is due: (when, packet) in send order.
fn drain(pace: &mut TypingPace, first: Vec<InputPacket>, t0: Instant) -> Vec<(Instant, InputPacket)> {
    let mut sent: Vec<_> = first.into_iter().map(|p| (t0, p)).collect();
    while let Some(at) = pace.next_at() {
        // Too early: nothing.
        assert!(pace.due(at - Duration::from_micros(1)).is_empty());
        sent.extend(pace.due(at).into_iter().map(|p| (at, p)));
    }
    sent
}

#[test]
fn a_long_paste_is_sent_a_few_keys_at_a_time() {
    let mut kb = HostKeyboard::default();
    let packets = paste_as_typing(&mut FakeClipboard::with(LONG_PASTE), &mut kb).unwrap();
    assert!(packets.len() > 400, "{} packets", packets.len());

    let mut pace = TypingPace::new();
    let t0 = Instant::now();
    let first = pace.typed(packets.clone(), t0);
    assert_eq!(first.len(), TYPING_BATCH, "the first batch goes at once");
    let sent = drain(&mut pace, first, t0);

    // Every packet, in order, none twice.
    assert_eq!(sent.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>(), packets);
    assert_eq!(pace.waiting(), 0);
    // Never more than a batch at a time, and batches at least TYPING_EVERY apart.
    let mut at = Vec::<Instant>::new();
    for chunk in sent.chunk_by(|a, b| a.0 == b.0) {
        assert!(chunk.len() <= TYPING_BATCH);
        at.push(chunk[0].0);
    }
    assert!(at.windows(2).all(|w| w[1] - w[0] >= TYPING_EVERY));
    // And the whole paste still takes about a second at most.
    let took = sent.last().unwrap().0 - t0;
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[test]
fn input_sent_during_a_paste_goes_after_it() {
    let mut kb = HostKeyboard::default();
    let packets = paste_as_typing(&mut FakeClipboard::with("abc"), &mut kb).unwrap();
    let mut pace = TypingPace::new();
    let t0 = Instant::now();
    let first = pace.typed(packets.clone(), t0);
    let click = key_packet(Key::Escape, true, Modifiers::NONE);
    assert_eq!(pace.input(click.clone()), None, "held back behind the typed keys");
    let sent: Vec<_> = drain(&mut pace, first, t0).into_iter().map(|(_, p)| p).collect();
    let mut want = packets;
    want.push(click.clone());
    assert_eq!(sent, want);

    // Nothing typing: other input goes at once.
    assert_eq!(pace.input(click.clone()), Some(click));
    assert_eq!(pace.next_at(), None);
}

#[test]
fn a_second_paste_waits_for_the_first() {
    let mut kb = HostKeyboard::default();
    let one = paste_as_typing(&mut FakeClipboard::with("one"), &mut kb).unwrap();
    let two = paste_as_typing(&mut FakeClipboard::with("two"), &mut kb).unwrap();
    let mut pace = TypingPace::new();
    let t0 = Instant::now();
    let first = pace.typed(one.clone(), t0);
    assert!(pace.typed(two.clone(), t0).is_empty(), "the pace is kept across pastes");
    let sent: Vec<_> = drain(&mut pace, first, t0).into_iter().map(|(_, p)| p).collect();
    assert_eq!(sent, [one, two].concat());
}

#[test]
fn input_held_behind_a_paste_is_not_paced_itself() {
    let mut kb = HostKeyboard::default();
    let packets = paste_as_typing(&mut FakeClipboard::with("abcdef"), &mut kb).unwrap();
    let mut pace = TypingPace::new();
    let t0 = Instant::now();
    let first = pace.typed(packets.clone(), t0);
    // Mouse motion and the like, many packets during the paste.
    let other: Vec<_> = (0..50)
        .map(|_| key_packet(Key::Escape, true, Modifiers::NONE))
        .collect();
    for p in &other {
        assert_eq!(pace.input(p.clone()), None);
    }
    let sent = drain(&mut pace, first, t0);
    let typed_batches = packets.len().div_ceil(TYPING_BATCH);
    let at: Vec<_> = sent.chunk_by(|a, b| a.0 == b.0).map(|c| c[0].0).collect();
    assert_eq!(at.len(), typed_batches, "the other input went out with the last batch");
    let sent: Vec<_> = sent.into_iter().map(|(_, p)| p).collect();
    assert_eq!(sent, [packets, other].concat());
}
