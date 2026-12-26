# F82 hardware keys that are not text

## Result

Not yet checked. The code is written, the unit tests pass, and the Simulator app builds. The check in the iPad Pro 13
Simulator is held by T153, so no Simulator run has been made for this change. This section is filled in after that
check.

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

## Checks still to run

In the iPad Pro 13 Simulator, with the hardware keyboard connected in a Stream and the debug log on:

- Tab: 2 key packets.
- Up: 2 key packets.
- Esc: 2 key packets.
- Ctrl+C: 4 key packets.
- `hello`: 10 key packets.

## Not verified

- Everything in the Simulator. None of the checks above has run yet.
- A real iPad or iPhone with a hardware keyboard.
