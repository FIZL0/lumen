# F42 phone keyboard

Task F42 built the phone keyboard pieces of option A in docs/ux.md: a keyboard handle, a three-finger tap that opens the soft keyboard, and a ⋯ button on the keyboard toolbar with the person's Key combo buttons and F-keys.

## What changed

- `crates/lumen-app/src/mobile_keys.rs` has `KeyboardHandle`, the plain logic for the handle: where it sits, the drag, the clamp and the switch to the nearer side. It is shown only while the soft keyboard is hidden.
- `crates/lumen-app/src/shell/overlay/handle.rs` draws the handle: a round 44-pt button with a keyboard drawing on the phone Stream screen. A tap opens the soft keyboard. A drag moves it, and on release it rests on the nearer edge at the same share of the way down.
- The old lone keyboard button is gone. The toolbar at the top right now has ⋯ in front of the keyboard button while the keyboard is up.
- ⋯ opens the More keys panel under the row. It has one button per action the person's bindings give a Key combo, in this order: End Stream, Next display, Stats, Paste as typing, Ctrl+Alt+Del, Portrait. Then F1 to F12. Input grab and Fullscreen are left out on a phone.
- The three-finger tap now shows or hides the soft keyboard. The gesture command is named `keyboard` (`TouchCommand::ToggleKeyboard` in `crates/lumen-input/src/gestures.rs`, `TrackpadOutput::ToggleKeyboard` in `crates/lumen-input/src/touch.rs`). In the bindings file, `[gestures]` with `three_finger_tap = "middle_click"` brings the middle click back.
- docs/ux.md and docs/mobile.md now describe the handle, the three-finger tap and the panel.

## Decisions

- Combo buttons are the person's own bound Key combos, not free-form chord buttons. An unbound action has no button, so the panel only shows what the person set up.
- Input grab and Fullscreen are left out of the panel on a phone.
- F-keys go with the latched modifiers, so Alt then F4 sends Alt+F4. Ctrl+Alt+Del is sent to the Host as that key chord. On desktop the Key combo for it is still "not built yet" in `run_action`. Other combo buttons run the same action as their Key combo.
- The panel stays open between taps, and hiding the keyboard closes it.
- The handle is hidden while the keyboard is up, because the toolbar has the hide button.
- The handle position is kept for the Stream only and is not saved to the settings file. It keeps its share of the way down when the phone turns.
- The three-finger tap is named `keyboard` in the bindings file. `three_finger_tap = "middle_click"` keeps the old behaviour.

## What failed along the way

rustfmt reflowed lines in `lumen-input`'s `gestures.rs` that this change did not touch. That file is not rustfmt-formatted. The file was restored and only the edits were applied again, so the diff holds nothing but the change.

## Checks run

- 11 tests in `crates/lumen-app/tests/phone_keyboard.rs`: the more keys set, the bindings it follows, F-key and latched packets, Ctrl+Alt+Del packets, panel open and close, and the handle's default, drag, clamp, side switch and rotation.
- Unit tests in `shell/overlay/handle.rs` (a tap opens, a drag to the left edge) and `shell/overlay/extra_keys.rs` (the ⋯ panel lays out under the row, stays on screen and is tappable). All pass.
- Pictures from `LUMEN_SHOT_DIR=<dir> cargo test -p lumen-app --lib extra_keys_pictures -- --ignored`, rendered on the desktop GPU. There are four: hidden (the handle), shown, Ctrl latched, and the More panel. I looked at them. The handle sits on the right edge just below the middle, and the panel wraps under the row on a 390-pt-wide upright phone.

## Not verified

These need a phone build and a person, so they are left for the by-hand check:

- Dragging the handle with a real finger on a phone (iPhone 15 or Android).
- A three-finger tap opening the soft keyboard on a device.
- How the More keys panel sits above a real soft keyboard.

The iPhone rig exists (`scripts/iphone-check.sh`), but the look on a device is a separate by-hand step.
