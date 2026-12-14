//! Clipboard sync (`lumen_app::clipboard`) with a fake local clipboard: a received text is not echoed back, texts
//! over the size limits stay where they are, the Host's permission refusals stop a direction, and plain Sunshine
//! syncs nothing while Paste as typing types the text.

use lumen_app::clipboard::{
    Clipboard, ClipboardMode, ClipboardSync, HostRequest, MAX_SYNC_BYTES, MAX_TYPING_BYTES,
    PasteRefusal, paste_as_typing,
};
use lumen_proto::http::{ClipboardRefusal, HostError, HostKind};
use lumen_proto::input::text_packets;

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

#[test]
fn sunshine_fallback_types_the_clipboard() {
    let mut local = FakeClipboard::with("héllo ✓");
    let packets = paste_as_typing(&mut local).unwrap();
    assert_eq!(packets, text_packets("héllo ✓"));
    assert!(!packets.is_empty());
    assert_eq!(local.sets, 0, "typing leaves the clipboard alone");
}

#[test]
fn sunshine_fallback_refuses_empty_and_too_long_texts() {
    assert_eq!(
        paste_as_typing(&mut FakeClipboard::default()),
        Err(PasteRefusal::Empty)
    );
    assert_eq!(
        paste_as_typing(&mut FakeClipboard::with("")),
        Err(PasteRefusal::Empty)
    );
    let long = "z".repeat(MAX_TYPING_BYTES + 1);
    assert_eq!(
        paste_as_typing(&mut FakeClipboard::with(&long)),
        Err(PasteRefusal::TooLong(MAX_TYPING_BYTES + 1))
    );
    assert!(paste_as_typing(&mut FakeClipboard::with(&"z".repeat(MAX_TYPING_BYTES))).is_ok());
}
