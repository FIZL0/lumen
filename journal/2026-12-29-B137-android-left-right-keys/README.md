# B137: a hardware keyboard's Left, Right, Home and End did not reach the Host with the Soft keyboard up

Result: fixed, and checked on the Android 14 emulator (AVD hst34, x86_64) against the Test host, with the debug log.
The Soft keyboard was Android's own LatinIME keyboard. No real phone was used.

Date: 2026-12-29
Branch: task/B137

## Bug

During a Stream on Android, with the Soft keyboard up, a hardware keyboard's Left, Right, Home and End did not reach
the Host. Up and Down did. The task guessed the Soft keyboard app. The cause is GameActivity's editor instead.

Reading the bytecode of games-activity 4.4.0 with javap shows it. The editor's InputConnection (gametextinput) has a
key listener, InputConnection.onKey, which runs processKeyEvent. It is active only while the Soft keyboard is up. It
takes the press of Left, Right, Home and End to move its own cursor in the hidden text field, and it returns
"handled". So the native side never gets the press. Up and Down fall through to lumen.

## Reproduction (before the fix)

Run on main's code, from the branch start 6c86a622, with the check failing. Soft keyboard up, `adb shell input keyevent N`,
and the key codes read from the Test host's log (press then release):

- Up 8026, Down 8028, Delete 802E, Backspace 8008, Tab 8009, A 8041.
- Left, Right, Home and End: nothing arrived.
- With the Soft keyboard hidden, all ten arrived: Left 8025, Right 8027, Home 8024, End 8023.
- In lumen's own Address field (Add a computer), three Lefts did not move the cursor (left half of field-before-after.jpg).

## Fix

- `android/app/src/main/java/app/lumen/MainActivity.java` overrides dispatchKeyEvent. It hands Left, Right, Home and End
  straight to the activity's key handling, before the editor's listener.
- Home and End are included because the same listener took them, as seen in the same check.
- The two Rust files the task named needed no change. The press never got to Rust.

## Checks after the fix

Same check, passing on the Android 14 emulator:

- Soft keyboard up: all ten keys arrive, press and release: 8025, 8026, 8027, 8028, 8024, 8023, 802E, 8008, 8009, 8041.
  The same with the Soft keyboard hidden.
- Shift+Left held together (`input keycombination 59 21`) sends 80A0 and 8025.
- Ctrl on the Keyboard toolbar, then a hardware Right, arrives as one Ctrl+Right chord (80A2, 8027).
- A tap on q on the Soft keyboard still types (8051).
- In the Address field, three Lefts move the cursor three characters (right half of field-before-after.jpg).

No unit test. The code is Java in the activity, the project has no Java tests, and the gate cannot run Android code.
The emulator check is the test.

Tried and failed: none worth noting, except that the first `am start` right after boot was lost. Start lumen again.

## Not verified

- A real Android phone with a real hardware keyboard. None was on USB, and T74a waits for one.
- Other keyboards, such as Gboard or Samsung's. They are not on this emulator image.

## Left in place

Nothing. The emulator (read-only session) and the Test host are stopped.
