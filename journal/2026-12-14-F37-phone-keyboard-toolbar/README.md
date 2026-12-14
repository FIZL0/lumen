# F37: Keyboard toolbar and extra-keys row on the phone Stream screen

Task F37 drew the extra-keys row and the soft keyboard button in the phone Stream screen (docs/mobile.md, "Follow-up build tasks", item 8).

## Summary

The phone Stream screen now has a Keyboard toolbar at its top right: a painted keyboard button that shows and hides the soft keyboard, and, while the soft keyboard is shown, the extra-keys row (Esc, Tab, Ctrl, Alt, Super and four arrows) in front of it. Typed text and Backspace from the soft keyboard reach the Host, and latched Ctrl, Alt and Super go with the next key. Nothing was run on a phone, so the toolbar is checked only headless and by rendered pictures.

## What I did

- New `crates/lumen-app/src/shell/overlay/extra_keys.rs`: the Keyboard toolbar, drawn with egui only on phones (android, ios). The keyboard button sits at the top right of the Stream screen. While the soft keyboard is shown, the extra-keys row sits in front of it and wraps onto a second line on an upright phone. Latched Ctrl, Alt and Super are drawn highlighted. The style is dark whatever the phone's theme. Buttons are 44x36 points.
- New `crates/lumen-app/src/shell/soft_keys.rs`: the glue between the platform and `MobileKeys`.
  - Show and hide: `Window::set_ime_allowed` on Android; `soft_keyboard::set_visible` on iOS, which drives the Swift host's hidden UITextField.
  - Android text: the shell reads `AndroidApp::text_input_state()` in `about_to_wait` while the soft keyboard is shown. When the text is non-empty and nothing is being composed, it sends the text through `MobileKeys::commit_text` and resets the state to empty. `set_ime_editor_info` asks for plain text with no suggestions and no full-screen editor, so most keyboards send each character.
  - `WindowEvent::Ime(Commit)` still goes to `commit_text` for any platform that sends it.
  - iOS typed text and Backspace come through the soft keyboard queue. A waker sends a new `UserEvent::SoftKeys` so the event loop wakes.
  - Key events from the soft keyboard while a modifier is latched go out as one chord through `MobileKeys::key`, and their release is dropped (`SoftKeys::latched_key`).
  - Touch: during a Stream, touch and pointer events go to egui first. A touch that began on the toolbar (its rect and touch ids are kept in `SoftKeys::touch_on_toolbar`), or that egui takes, is not sent to the Host.
  - Ending a Stream hides the soft keyboard. An Android suspend (window dropped) resets it to hidden and drops latches. Losing focus drops latches.
- `crates/lumen-app/src/mobile_keys.rs`: added `MobileKeys::has_latched`.
- Tests:
  - `shell::overlay::extra_keys` (headless egui): only the keyboard button when hidden, at the top right; all 10 buttons on screen and finger-sized; each tap gives its button; latched Ctrl is still tappable; a tap elsewhere does nothing; the text labels have glyphs.
  - `shell::soft_keys`: a latched key chord and its dropped release; touches that begin on the toolbar; typed text and Backspace through latches.
  - An ignored test `extra_keys_pictures` renders the toolbar on the GPU to PNGs. Run it with `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib extra_keys_pictures -- --ignored`. I looked at three pictures (hidden, shown, Ctrl latched): they look right.
- Cross-checks run: `cargo clippy` for `aarch64-linux-android` (NDK 29.0.14206865 clang as CC, CXX and AR) and `aarch64-apple-ios`; `cargo check` for `x86_64-pc-windows-gnu`; desktop `cargo clippy --all-targets`.

## What failed or changed on the way

- The first try used the ← and ⌨ characters as button labels. egui 0.38's built-in fonts have no arrow or keyboard symbols (none of ← ↑ ↓ → ⬅ ➡ ◀ ▶ ▲ ▼ ⌨ are in the Proportional family, which has 1195 characters), so the labels failed the font test. The arrow buttons are now painted triangles and the keyboard button a painted keyboard picture.
- The first picture render looked faded. egui fades a new area in, so the render now runs a second of frames before the capture.
- winit 0.30 does not deliver `WindowEvent::Ime` on Android. It logs GameActivity's TextEvent as "Unknown android_activity input event". So the Android path reads the text state instead of waiting for Ime events.

## Decisions

- The toolbar sits at the top right. The soft keyboard rises from the bottom, and keeping the video above it through `content_rect` insets is not done yet.
- Arrows are painted, not typed as characters, because of the font gap above.
- Android text is read from the text state rather than from winit Ime events.
- Composed text is sent only when composing ends.

## Not verified

- On an Android phone or emulator: showing and hiding the soft keyboard, typing, the toolbar taps. There is no APK until F31 (Android Gradle project) lands.
- On an iPhone or the iOS Simulator: the same. The Mac (`mba`) build was not run in this task. The iPhone check is T4's.
- Whether the system hiding the soft keyboard (Android back key, iOS swipe down) leaves the toolbar out of step. The toolbar would then think it is shown, so the next tap hides (nothing) and a second tap shows. There is no callback from the platform yet.
- A character typed between reading and clearing Android's text state could be lost. The window is tiny; it is not measured.
- Keyboards that compose a whole word (CJK, some Gboard modes) send the word when composing ends.
- T31 (the Android run-time check) stays blocked until F31 lands.
