# F13 system-key grab

Date: 2026-12-14. Task F13 makes Super, Alt+Tab and Ctrl+Esc reach the Host while Input grab is on. The
code is in `crates/lumen-app/src/grab/` (commit b49bb7d on branch task/F13).

## What changed

- New module `crates/lumen-app/src/grab/`:
  - `mod.rs`: the `GrabBackend` trait (`name`, `grab`, `release`, `take_captured`) and the `SystemKeyGrab`
    state machine. It holds the backend grab exactly while Input grab is wanted and the window has focus.
    It remembers keys pressed while wanted. When the grab ends (Input grab off, or focus lost), it returns a
    key-up for every held key. Also `GrabStatus` (Off, Active, Suspended, Failed), a `NoGrab` backend for
    Android, iOS and unknown platforms, `HookFilter` for Windows and macOS, and `platform_backend(window,
    waker)`, which picks the backend from winit's raw handles.
  - `HookFilter` takes every press. It takes a release only when its press was taken, so a key held from
    before the grab is released through the system and not stuck on the Host.
  - `wayland.rs`: keyboard-shortcuts-inhibit (`zwp_keyboard_shortcuts_inhibit_manager_v1`) on its own event
    queue over winit's `wl_display` (`Backend::from_foreign_display`), binding its own `wl_seat`. The mouse
    part (pointer constraints, relative pointer) is not here: winit's `set_cursor_grab(Locked)` already uses
    those, so the shell keeps that part.
  - `x11.rs`: `XGrabKeyboard` with `owner_events=True`, through x11-dl on winit's Xlib display.
  - `windows.rs`: a `WH_KEYBOARD_LL` hook that takes every key while lumen's window is the foreground window.
    It skips injected events, maps the scan code (plus 0xE000 for extended keys) through winit's
    `PhysicalKey::from_scancode`, queues the keys, and wakes the event loop with the new `UserEvent::GrabKeys`
    so the shell collects them.
  - `macos.rs`: a `CGEventTap` (session tap, head insert) on keyDown, keyUp and flagsChanged, with
    hand-written CoreGraphics, CoreFoundation and ApplicationServices FFI (no new crates). Modifier presses
    and releases come from the device-dependent flag bits. The tap is re-enabled when macOS turns it off.
    On the first grab it asks for Accessibility with `AXIsProcessTrustedWithOptions` (prompt). After that, a
    refused grab is `GrabError::NeedsPermission` with a hint.
- `crates/lumen-app/src/shell/mod.rs`:
  - `set_grab` also calls `set_system_grab`. The key-ups it returns go through `stream_key`, which is
    idempotent: the Key combo engine and `HostKeyboard` only send a key-up for a key the Host holds.
  - `stream_key` notes each key in the grab.
  - A refused grab shows "System keys stay local (...)" in the Stream status.
  - The grab is dropped in `exiting()` and on Android suspend, because it holds raw handles into the window
    and display.
  - On focus loss, the Key combo engine's grab is now turned off too. Before, the shell dropped the cursor
    grab but the engine still sent Super to the Host.
- `Cargo.toml` and `Cargo.lock`:
  - Linux: wayland-client, wayland-backend (client_system), wayland-protocols (client and unstable), x11-dl.
  - Windows: windows-sys 0.52.
  - All of these are already in `Cargo.lock` through winit. The lock file only gained edges.
- `crates/lumen-app/tests/grab.rs`: 11 tests with a fake backend. They cover grab on and off, key-ups on
  release, focus loss and return, a refused grab, captured keys, drop releasing keys, `NoGrab`, and
  `HookFilter`.

## Decisions

- Detectable auto-repeat on X11 needs nothing new. winit 0.30.13 already calls `XkbSetDetectableAutoRepeat`
  when it opens an X11 window (`src/platform_impl/linux/x11/window.rs`, about line 519). This answers the
  F10 note and T18.
- Windows and macOS keep the grab state in the hook or tap, not in winit. The Key combo engine still tracks
  keys itself, so combos work while grabbed.

## Checks run

- `cargo test -p lumen-app --test grab`: 11 pass.
- `cargo clippy` for Linux and for `x86_64-pc-windows-gnu`: clean.
- `cargo check` for `aarch64-apple-ios` and `aarch64-linux-android` (with the NDK clang environment): clean.
- macOS: the full crate cannot be checked on this machine, because ring's C build needs the Apple SDK's
  `TargetConditionals.h`. Instead, `grab/mod.rs` was checked for `aarch64-apple-darwin` in a scratch crate
  that includes it by `#[path]`, with winit 0.30.13. That check is clean.

## Tried and failed

- `cargo check -p lumen-app` for `aarch64-apple-darwin` fails while building ring's C code, because the
  Apple SDK is missing. Setting `CC=clang` does not help.

## Not verified

- No backend ran against a real desktop. That needs a live Stream to a Host and the keyboard of the person
  at the desktop. No real Host was used in the tests, and the Apollo VM must not be started. Each backend
  needs a person to check it on a real desktop: Wayland (Hyprland, GNOME, KDE), X11, Windows and macOS. For
  each: start a Stream, turn Input grab on (Ctrl+Alt+Shift+Z), press Super, Alt+Tab and Ctrl+Esc, and see
  them act on the Host and not locally. Then turn Input grab off and check that nothing stays stuck.
- X11: whether `XGrabKeyboard` on the focused window makes winit report a focus change. If it does, the
  grab ends at once. The X server code suggests no focus events when the grab window is the focus window,
  but this is unchecked.
- Windows and macOS: while the hook or tap holds the keys, winit sends no `ModifiersChanged`. The shell now
  keeps the modifier state from the captured keys (`modifier_state`), so the Key combo cheat sheet should
  still show while the prefix is held. Not seen running.
- Wayland: `grab` returns Ok after one roundtrip even if the compositor has not sent `active` yet (GNOME
  asks the person first). The status then says Active while the system still keeps its keys; only a log
  line tells.
- Focus loss turns Input grab off (as the shell did before), so `SystemKeyGrab`'s Suspended state (grab back
  with focus) is only reached in tests, not in the app.
- macOS permission prompt flow: not seen.
