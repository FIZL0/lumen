# B94 hardware keys from the start of a Stream: in progress, not yet checked in the Simulator

## Status

In progress. The fix is written and builds for the Simulator. The Rust unit test for `want_hardware_keys`
passes (`crates/lumen-app/tests/soft_keyboard.rs`).

Nothing has been checked in the Simulator yet. Neither the before run on main's code nor the after run. The
Simulator was held by other tasks, first owl-F4, then T221.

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
the Soft keyboard. Since this fix, the field has the focus for the whole Stream. While the Soft keyboard is hidden,
its `inputView` is an empty view, so no keyboard is drawn.

`crates/lumen-app/src/soft_keyboard.rs` `want_hardware_keys(bool)`, called each turn from
`shell/phone_keys.rs` `take_soft_keyboard`, tells Swift through `lumen_set_hardware_keys_hook` when a Stream
begins and ends. When iOS takes the focus (an iPad's hide key), the bridge reports the Soft keyboard hidden and
takes the focus back with the empty view.

Limits, by design of this path: only text, Return and Backspace arrive. By reading the code, not by a test:
arrows, Esc, Ctrl/Cmd chords, and holding a key down do not.

The first Swift build failed with "a C function pointer cannot be formed from a closure that captures context". The
hook closures used the static properties without naming `KeyboardBridge`. This is fixed in the code now.

This is not a B88 regression.

## Next

1. Before run: `target/b94/before/Lumen.app`, built from main's code at fac94ea. Check a hardware keyboard
   in a Stream.
2. After run: `target/b94/after/Lumen.app`, the same check.

Both on an iPad Pro 13 Simulator. Run `keyboard hardware connect` before Connect, then type `hello` without
touching the Keyboard toolbar. Expected: 10 key packets.

Then, with the docked and the floating Soft keyboard: 2 packets per letter.

Also look at:

- No keyboard and no bar drawn when no hardware keyboard is connected.
- The hide key, then a hardware key.
- Leaving the app and coming back.
- A Stream end.

## Not verified

- Everything in the Simulator so far. Neither run has been made.
- A real iPad and a real iPhone.
</content>
