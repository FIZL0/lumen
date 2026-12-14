# F12 clipboard sync

Task F12 syncs the clipboard with Apollo Hosts, text both ways. Copied text on the Client goes to the Host, and text copied on the Host comes back. On desktop it uses arboard, and on phones the platform clipboard. Sync is gated by a setting and by the Host's permissions. A plain Sunshine Host gets the Paste as typing key combo instead.

## What changed

- `crates/lumen-app/src/clipboard.rs` (new):
  - The `Clipboard` trait has `text` and `set_text`.
  - `ClipboardMode::for_host(kind, setting)` gives Sync only for an Apollo Host with the setting on. Otherwise it gives TypeOnly.
  - `ClipboardSync` is the engine. It does no IO.
    - `focus_gained` (Stream start or window focus) returns `HostRequest::Send` with the local text.
    - `focus_lost` returns `HostRequest::Fetch`.
    - `sent` and `fetched` take the Host's replies.
  - Loop suppression: it remembers the last text both sides agreed on (`last_synced`). It never sends or writes that text again. So a received text is not echoed back, and a sent text is not taken back.
  - Size limits:
    - `MAX_SYNC_BYTES` is 1 MiB in either direction. Longer text stays where it is.
    - `MAX_TYPING_BYTES` is 16 KiB for Paste as typing. Longer text is refused, not cut.
  - Permissions:
    - A 401 (`ClipboardRefusal::NoPermission`) stops that direction for the rest of the Stream.
    - A 403 (`NoStream`) and network errors keep trying.
  - `paste_as_typing` gives the text input packets for any Host.
  - Timing follows Artemis's smart clipboard sync. Local text is sent when the window gains focus and when the Stream starts. Host text is fetched when the window loses focus. There is no polling of the Host.
- `system_clipboard(&mut egui_winit::State)` in the same module gives the platform clipboard:
  - Desktop goes through egui-winit's clipboard, which is arboard (smithay-clipboard on Wayland). egui's own copy and paste share it, so no new desktop dependency was needed.
  - Android calls ClipboardManager over JNI, using jni 0.21 and ndk-context. Both were already in Cargo.lock through winit and android-activity.
  - iOS uses the general UIPasteboard, through objc2-ui-kit 0.3 with the `UIPasteboard` feature.
  - Cargo.lock got 4 new edge lines and no new packages.
- `crates/lumen-app/src/config.rs`: new setting `clipboard_sync`, default on.
- `crates/lumen-app/src/shell/mod.rs`:
  - `Streaming` has a `clipboard` field.
  - `UserEvent::Clipboard(ClipboardReply)` carries the replies back to the event loop.
  - The requests run on the tokio runtime, through `HostClient::clipboard_text` and `set_clipboard_text`.
  - Spec review: each Host clipboard request used to run as its own task. So a Send (window gains focus) and a Fetch (window loses focus) could overlap. The fetch could then return the Host's old text after the send was asked for, overwriting what the person just copied here. Fixed: one clipboard worker task per Stream (`LumenApp::clipboard_worker`, `Streaming.clipboard_queue`) makes the requests one at a time, in order. It ends when the Stream is dropped.
  - The Paste as typing action now goes through `clipboard::paste_as_typing`. Phones use the system clipboard, and huge texts are refused.
- Settings screen: a checkbox "Clipboard: Sync copied text with Apollo".
- Glossary (`GLOSSARY.md`): added the terms Clipboard sync and Paste as typing.
- Test: `crates/lumen-app/tests/clipboard.rs`, 17 tests, run against a fake clipboard.

## Checks run

- `cargo test -p lumen-app --test clipboard` passes, 17 tests.
- `cargo clippy -p lumen-app --tests` is clean.
- `cargo check -p lumen-app --target aarch64-apple-ios` is clean.
- `cargo check --target aarch64-linux-android` is clean, with NDK 29 clang.

## Hiccups / what failed

- The first Android check failed because `CXX_aarch64_linux_android` was not set. android-activity's C++ needs it. `scripts/check-targets.sh` sets only `CC`. Setting `CXX` to the NDK clang++ fixed it.
- A borrow error in `send_local_clipboard`: the clipboard temporary held `&mut self.win`. Binding the request first fixed it.

## Not verified

- Against a real Apollo Host. The person's Apollo is in the windows-vm container, and agents must not start that container. So it is not yet shown that text goes both ways, or that a Client without clipboard permission gets 401 and stops.
- On a real Android phone and iPhone. There is no device here. The JNI and UIPasteboard code only compiles.
- Whether winit sends `Focused(true)` and `Focused(false)` on Android and iOS when the app goes to background and foreground. The sync timing depends on it.
- Windows and macOS builds. The desktop code path is the same cfg arm as Linux, and it is not cross-checked.
- On Android 10 and later an app cannot read the clipboard while it is in the background. So the local read in `fetched` returns nothing then. Setting the clipboard still works, so the Host's text still lands.
- On iOS, reading UIPasteboard each time the app comes back shows the system "pasted from" notice every time. Both items need a real device to judge.
- Follow-up idea: a "Fetch Host clipboard now" key combo for phones, since focus events may be rare there.
