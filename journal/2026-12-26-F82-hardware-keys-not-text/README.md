# F82 hardware keys that are not text

## Result

Fixed, checked in the iPad Pro 13 Simulator (iPadOS 27.2).

## Bug

On an iPad or iPhone with a hardware keyboard, Tab, the arrows, Esc and Ctrl chords did not reach the Host. B94 measured
0 key packets for them. The hidden text field passes on text only, so keys that type nothing were lost.

## Fix

`KeyCaptureField` in `ios/Sources/KeyboardBridge.swift` overrides `pressesBegan`, `pressesEnded` and
`pressesCancelled`. It offers each `UIKey.keyCode` to Rust through `lumen_hardware_key`. A key that Rust takes is not
passed to the text field, so it is not typed twice.

The rules are in `crates/lumen-app/src/hardware_keys.rs`. The tests are in `crates/lumen-app/tests/hardware_keys.rs`.

- Keys that type nothing are key presses: Tab, Esc, arrows, F keys, Home, End, PgUp, PgDn, Insert and Delete. So is any
  key with Ctrl.
- Letters, digits and punctuation stay text, in the person's layout. This holds with Shift or Alt (Option), which choose
  the character.
- Return and Backspace are text alone. With a modifier, such as Shift+Return, they are key presses.
- Ctrl goes to the Host at once. Shift and Alt go only when a taken key needs them, and they are lifted before text.
- Command, and keys pressed with it, stay with iOS.
- Caps Lock and Num Lock are not sent. Their effect is already in the text.

Taken keys go through the same queue as text, as a new `SoftKey::Key`, then through `stream_key`, as a computer's keys
do. Key combos should therefore work too.

Every held key is let go when the field loses focus, when lumen leaves the front (`willResignActive`), and when the
Stream ends.

## After

Measured in the Test host's debug log (port 54989), as key packets.

- Tab 2, Up 2, Esc 2, Ctrl+C 4, `hello` 10. These are the task's targets. Before, per B94, the first four were 0.
- Return 2, Backspace 2, Shift+H 4, Shift+Tab 4, Alt+Tab 4, Ctrl+A 4, Ctrl+H 4, Ctrl+Shift+Left 6, F5 2.
- Option+L: no key packet, one unicode packet (¬).
- Cmd+C and Cmd+V: 0.
- Shift held while pressing Tab, then h: 8. Shift is lifted before the h, which brings its own Shift.
- Up held 1.5 s: 2 packets, and the Host repeated the arrow itself.
- Key combo Ctrl+Alt+Shift+S turned Stats on. S did not reach the Host (picture: `ipad.jpg`).
- Ctrl held, then Home: the Host got Ctrl's release. Back in lumen, h gives 2.
- With the toolbar's keyboard button tapped (hardware keyboard connected, so iOS draws no Soft keyboard): `hello` 10, Tab 2, Ctrl+C 4.
- Hardware keyboard disconnected: the Soft keyboard comes up as before.
- lumen's own Address field took 127.0.0.1:54989 from the hardware keyboard, as before.

The full test gate passed (`cargo test --locked --workspace`) on the committed code.

## Limits

- Alt+letter types the iPad's special character instead of an Alt chord.
- Command does not go to the Host as Super.

## Not verified

- A real iPad or iPhone.
- The iPhone Simulator (same code, not run).
- Non-US hardware layouts.
- Cmd+V with text on the iPad's clipboard (the Simulator's clipboard was not filled).

## Left in place

Nothing: Simulator device deleted, lock given back, Test host and its state removed.

## Tried and failed

- The x86sim `key` command does not know the names `f5`, `shift` and `ctrl` for a single key. Use HID usage numbers (62, 225, 224).
