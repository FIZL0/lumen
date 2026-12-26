# B93 Keyboard toolbar under the split Soft keyboard

## State (work in progress)

Nothing is checked in the Simulator yet: T148 held its lock. Both Simulator apps are built, in `target/b93/`:

- `before.app`: main's code at da7151f, unchanged.
- `draft.app`: the draft fix, with a temporary `NSLog("B93 …")` in `KeyboardBridge.reportHeight`.

Next, in the iPad mini Simulator: the before picture with `before.app`; then `draft.app`, reading what frames iOS
gives for docked, undocked, split, dragged, floating and hidden (`x86sim log show --match B93`); correct the draft
by that; take the NSLog out; run the Check on the final build.

## Draft

The bridge also reports how far the keyboard's bottom is above the window's bottom (the gap), and on an iPad also at
didChangeFrame. `soft_keyboard::clear_height` lifts the Keyboard toolbar onto the keyboard when there is no room for
both of its rows below it. This assumes that a split keyboard's frame is as wide as the window. Not measured yet.

## Not verified

- Everything in the Simulator, so far.
