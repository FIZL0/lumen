# B94 hardware keys from the start of a Stream

## Result

Fixed. In the Simulator, a hardware keyboard now sends keys to the Host from the start of a Stream, on an iPad and
on an iPhone. No tap on the Keyboard toolbar is needed first.

## Bug

On an iPad or iPhone with a hardware keyboard, keys pressed in a Stream did not reach the Host until the
Keyboard toolbar's keyboard button was tapped once.

## Cause

winit 0.30.13's iOS view (`WinitView` in `src/platform_impl/ios/view.rs`) has no `pressesBegan`, so `UIPress` is
not forwarded. It only implements `UIKeyInput` (`insertText:`, `deleteBackward`), and that needs the view to have
the focus. Characters then arrive with `PhysicalKey::Unidentified` (only Backspace has a code), so the shared key
mapping in `shell/keys.rs` cannot use them. lumen does not use this path.

## Fix

Hardware keys arrive as text through the hidden text field in `ios/Sources/KeyboardBridge.swift`, the same path as
the Soft keyboard. The field has the focus for the whole Stream. While the Soft keyboard is hidden, its `inputView`
is an empty view, so no keyboard is drawn.

`crates/lumen-app/src/soft_keyboard.rs` `want_hardware_keys(bool)`, called each turn from
`shell/phone_keys.rs` `take_soft_keyboard`, tells Swift through `lumen_set_hardware_keys_hook` when a Stream
begins and ends. When iOS takes the focus (an iPad's hide key), the bridge reports the Soft keyboard hidden and
takes the focus back with the empty view.

The Rust unit test for `want_hardware_keys` passes (`crates/lumen-app/tests/soft_keyboard.rs`).

This is not a B88 regression.

## Before (failing on main)

Main's code at fac94ea. `keyboard hardware connect` before Connect, then `hello` typed with the Keyboard toolbar
untouched. Test host on port 55989 with the debug log. Count of `begin keyboard packet` lines.

- iPad Pro 13: 0 key packets. After one tap on the toolbar's keyboard button, `b` gave 2.
- iPhone 18 Pro: 0 key packets.

Picture: `ipad.jpg` (first panel) and `iphone.jpg` (first panel).

## After

The fix, same steps, `hello` with the Keyboard toolbar untouched.

- iPad Pro 13: 10 key packets.
- iPhone 18 Pro: 10 key packets.

Picture: `ipad.jpg` (second panel) and `iphone.jpg` (second panel).

iPad Pro 13, hardware keyboard connected in the Stream:

- Hardware keyboard disconnected in the Stream: no keyboard and no bar drawn.
- One tap on the keyboard button brings up the docked Soft keyboard, with iOS's undo/redo/paste bar: `g` gives 2.
  Picture: `ipad.jpg` (third panel).
- Pinched to floating: `h` gives 2. Picture: `ipad.jpg` (fourth panel).
- Floating hidden by the toolbar button, hardware keyboard connected: `x` gives 2.
- Docked again: `g` gives 2.
- Hide key: keyboard gone. One toolbar tap brings it back. Hide key again, then hardware `j`: 2.
- Home and back into lumen, then `k`: 2.
- Stream ended: hardware keys on the Host list send nothing, and the Address field takes `abc`.

iPhone 18 Pro:

- Soft keyboard `g`: 2. Picture: `iphone.jpg` (third panel).
- Turned sideways with the Soft keyboard up: keyboard and toolbar stay up. Turned back, `g`: 2.
- Hidden with the toolbar button, then hardware `z`: 2.

## Limits

Measured on the iPad Pro 13 Simulator:

- Text, Return and Backspace arrive: Backspace gives 2, Return gives 2.
- Up, Left, Esc, Ctrl+C and Tab give 0 packets each. They do not reach the Host.
- A held letter repeats as presses: `a` held 1.5 s gave 24 packets. iOS repeats the letter, each a press and release.

Cmd chords were not tested.

## Fault found and fixed on the way

The first version lost the undo/redo/paste bar on the Soft keyboard for good. Its button groups were first read
after they had been emptied. They are now saved when the field is created.

The spec review found a second one, seen on the iPhone 18 Pro Simulator: Soft keyboard up, hardware keyboard connected
(iOS hides the Soft keyboard and leaves the focus), Stream ended, hardware keyboard disconnected. The Soft keyboard came
up on the Host list. Now the end of the Stream always takes the focus away: the same steps show no keyboard. That final
code was run on the iPhone only: `hello` 10 packets, Soft keyboard `g` 2, hardware `j` 2. The iPad runs above are from
the build before that one line.

## Tried and failed

- The first version, with the undo/redo/paste bar fault above.
- Once, on the first version, a 150 ms tap on the keyboard button did nothing. 250 ms taps always worked. Short taps
  getting lost is known (`docs/iphone.md` Gotchas, B10). Not explained for sure.
- The first Swift build failed with "a C function pointer cannot be formed from a closure that captures context". The
  hook closures used the static properties without naming `KeyboardBridge`. Fixed.

## Not verified

- A real iPad and a real iPhone with a hardware keyboard. Everything above is in the Simulator.
- The iPad turned sideways.
- The split keyboard.
- Cmd+V on a hardware keyboard. It may type the iPad's clipboard into the Host, as the hidden field is a text field.

## Left in place

Nothing. The Simulator devices were deleted, the Simulator lock given back, and the Test host and its state removed.
