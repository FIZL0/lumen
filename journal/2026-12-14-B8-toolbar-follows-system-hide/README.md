# B8: the Keyboard toolbar follows the system hiding the soft keyboard

## What was wrong

- On the phone Stream screen, the Keyboard toolbar could fall out of step with the soft keyboard. When the system
  hid the keyboard (Android back key, iOS swipe down or the hide key), the toolbar still thought it was shown.
- The next tap on the keyboard button then did nothing useful: it "hid" a keyboard that was already hidden.
- Modifiers latched on the toolbar (Ctrl, Alt, Super) stayed latched.
- F10's check missed this. It covered host-list persistence, resolution negotiation unit tests, and a live-check
  script that streams for 10 s. None of it touched the soft keyboard. The Keyboard toolbar came later, in F37, and
  F37's tests only drove the toolbar's own toggle. Nothing listened for the platform's own hide.

## What I did

- `SoftKeys::platform_visibility(shown)` in `crates/lumen-app/src/shell/soft_keys.rs` takes the platform's report.
  A hide after the platform has said shown, while the toolbar thinks it is shown, sets the toolbar hidden and drops
  its latches, swallowed keys and touches. A hide reported before the platform has ever said shown (keyboard not up
  yet) is ignored.
- `SoftKeys::toggle()` restarts the platform tracking, so a late hide of the previous keyboard cannot hide a new one.
- `shell/mod.rs` (`about_to_wait`) feeds `platform_visibility` on every loop on phones, from
  `soft_keys::take_platform_visibility`.
  - Android: polls GameActivity's C function `GameActivity_isSoftwareKeyboardVisible`, which follows the IME window
    insets. winit 0.30 drops the InsetsChanged event and android-activity 0.6 has no insets API, so polling is the
    route that works.
  - iOS: `KeyboardBridge.swift` observes `keyboardDidShow` and `keyboardDidHide` and calls a new C function,
    `lumen_soft_keyboard_visible(bool)` (declared in `lumen.h`, handled by `report_visible` and `drain_visibility`
    in `soft_keyboard.rs`). When asked to show while its hidden text field still has focus (the person hid the
    keyboard without the field losing it), it resigns and becomes first responder again, so the next show brings
    the keyboard back.
- Spec review: a first version listened to `keyboardWillHide` and resigned the field there; the reviewer pointed
  out that a rotation or an undocked iPad keyboard can send WillHide for a keyboard that stays. Changed to
  `keyboardDidHide`, with the resign moved into the show path.
- Reports that arrive from outside a Stream are drained and dropped.

## Checks run

- Reproduction before the fix: two tests were added in `crates/lumen-app/src/shell/soft_keys.rs`,
  `a_platform_hide_resets_the_toolbar_and_its_latches` and `hiding_from_the_toolbar_ignores_the_platforms_late_hide`.
  Run against main, where `SoftKeys::toggle` was main's toggle and `platform_visibility` was a no-op stub (main has
  no hook at all), `cargo test -p lumen-app --lib soft_keys` gave 3 passed, 2 FAILED. Both failures were
  `assertion failed: sk.platform_visibility(false)` (line 220 and line 241). After a platform hide, the toolbar still
  said shown with Ctrl latched. That is the bug.
- After the fix: the same command gives 5 passed, 0 failed.
- Android cross-build: `cargo build -p lumen-app --lib --target aarch64-linux-android` links with NDK 29 clang.
  `llvm-nm` shows `GameActivity_isSoftwareKeyboardVisible` defined in `liblumen_app.so`, with no undefined
  GameActivity symbols.
- iOS cross-check: `cargo check -p lumen-app --lib --target aarch64-apple-ios --no-default-features` passes.

## Tried and failed

- Nothing.

## Not verified

- Android: on a real phone or emulator, pressing back with the keyboard up and seeing the toolbar reset. This needs a
  Stream with a Host, and an emulator is not set up for a Stream.
- iOS: the swipe-down and hide-key paths on an iPhone. The Swift code was not compiled, because there is no Xcode on
  Linux, so it is not known that it compiles or that the observers fire.
- iOS with a hardware keyboard: not checked whether an attached hardware keyboard fires `keyboardDidHide`, and so
  whether it hides the toolbar.
