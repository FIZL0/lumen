# F33 mobile keys

Task F33 was the soft keyboard toggle and an extra-keys row for phones (docs/mobile.md, "Follow-up build tasks", item 8).

## What changed

- New `crates/lumen-app/src/mobile_keys.rs`, plain logic with no egui code:
  - `ExtraKey` covers Esc, Tab, Ctrl, Alt, Super and the four arrows. `ROW` is the row left to right, with `label`, `key` and `is_modifier`.
  - `char_key` gives the US-layout key for a printable ASCII character, with Shift where needed. A newline maps to Enter.
  - `MobileKeys` holds the soft keyboard shown flag (`toggle_soft_keyboard`, `set_soft_keyboard`) and the sticky Ctrl, Alt and Super latches. `press`, `key` (Backspace and Enter from the soft keyboard) and `commit_text` build the packets.
- Packets go through the existing `keymap::HostKeyboard`, so the modifier byte is right.

## Decisions

- Modifiers are sticky: a tap latches one, a second tap unlatches it. A latched modifier is sent as a whole chord (modifiers down, key down, key up, modifiers up), so no key stays held on the Host.
- Committed text with no latch goes as UTF-8 text packets (`lumen_proto::input::text_packets`, which already exists). A newline is always the Enter key.
- With a latch, each character goes as its US-layout key. A character with no key falls back to text.
- Hiding the soft keyboard drops the latches.

## Checks run

- 12 unit tests in `mobile_keys`, which check the key events sent.

## Review fixes

The spec review found three things, now fixed: a latch applied to every character of a multi-character commit
(IMEs commit whole words), so it now covers only the first; `\r\n` sent Enter twice, now once; a committed
tab went as text, now as the Tab key. The Backspace test now checks the whole chord.
- `cargo fmt` and `cargo clippy` clean.
- `cargo check -p lumen-app --lib --target aarch64-apple-ios --no-default-features` passes.
- `cargo check -p lumen-app --lib --target aarch64-linux-android` fails while building ring's C, because no NDK compiler environment is set for plain cargo. This is not caused by this change.

## Not done

- Drawing the row and wiring IME events wait for the phone shells. egui is only a desktop dependency in `lumen-app`'s `Cargo.toml`, and no Android Gradle project or iOS Swift host exists yet to draw the buttons or call `set_ime_allowed`.

## Not verified

- The row on a real phone or an emulator (there is no phone shell yet).
- The Android target build. ring needs `cargo-ndk` or the NDK environment.
- A live Host receiving the chords. That needs Apollo and is left for a person.
