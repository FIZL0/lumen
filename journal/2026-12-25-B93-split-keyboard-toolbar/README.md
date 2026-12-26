# B93 Keyboard toolbar on top of a split Soft keyboard: fixed, checked in the Simulator

## Result

Fixed. Checked in an iPad mini (A20 Pro) Simulator, iPadOS 27.2, upright, on this desktop. The Simulator streamed
from this worktree's Test host (port 55989, debug log). The final build has no logging. A real iPad is not checked.

The check failed on main (da7151f) before the fix. With the same steps and main's build, the split Soft keyboard
covered the Keyboard toolbar (see Before).

## Before

Main's build at da7151f, unchanged. Split was picked in the hide key's menu. The split keyboard covered all of the
Keyboard toolbar but one or two arrows. Tapping where Esc is gave 0 key packets: the tap hit the emoji key.

`before.jpg`, left to right: docked, split, floating (emoji page, with its keyboard menu open).

## After

Same steps, fixed build. The whole Keyboard toolbar shows on top of the split Soft keyboard. Esc tapped gave 2 key
packets: code 801B, actions 3 and 4, at 06:18:38 UTC on 2026-12-26. Action 3 is press, 4 is release.

`after.jpg`, left to right: docked, split, split dragged up, floating.

## Checks on the final build

- Docked and floating look as before. Docked: the Keyboard toolbar is on top of the keyboard. Floating: the toolbar is
  at the bottom, and Esc works.
- The hide key hides the split keyboard, and the toolbar goes to the bottom. One tap on the Keyboard toolbar's keyboard
  button brings the keyboard back, still split. Done twice in each of 3 runs. The 4th run ended in a lumen crash (see
  Simulator crashes).
- Split dragged up the screen: the toolbar goes to the bottom of the window, uncovered. Esc works.
- Split dragged down until it docks: the toolbar is on top of it again.
- A split keyboard low on the screen, switched straight to Floating: the toolbar goes to the bottom.
- The More keys panel opens above the lifted toolbar. With the keyboard dragged up, both rows fit under it, uncovered
  (`after-more-keys.jpg`).

The spec review asked about low split to Floating: an iPad may post only didChangeFrame there. So the bridge now also
reports the height at didChangeFrame. That was the last change. On that build these were run again and passed: docked,
Split, Esc (2 key packets, 801B, 07:25:13 UTC), hide and show, low split to Floating, More keys, drag up, drag down to
dock. lumen did not crash in these runs (load average about 7). The pictures `after.jpg`, the Esc tap while the keyboard
was dragged up and the one while it floated are from the build before it.

## Cause

KeyboardBridge reported height 0 for any keyboard that did not reach the window's bottom edge. iOS gives a split
keyboard's frame as wide as the window: {0,811,756,336} in a 756x1158 window, so 11 points above the bottom.

## Fix

- The bridge reports the keyboard's height, and the gap between its bottom and the window's bottom.
- `soft_keyboard::clear_height` puts the Keyboard toolbar on top of the keyboard when the gap is under 113 points. That
  room holds the toolbar row, the More keys panel row and the home indicator. Otherwise the toolbar stays at the bottom.
  Unit test: `crates/lumen-app/tests/soft_keyboard.rs`.
- An undocked keyboard's place comes from KeyboardPlaceView, a hidden view pinned to the root view's
  keyboardLayoutGuide with followsUndockedKeyboard.
- `extra_keys.rs` needed no change.

## Tried and failed

- Keyboard notifications only. After a drag, both will and didChangeFrame still give the frame from before the drag.
  The first draft left the toolbar under the dragged keyboard, which was worse than main.
- The window's own keyboardLayoutGuide. It is always empty, (0,0,0,0). It has to be the root view controller's view's.
- Turning followsUndockedKeyboard off and on after a drag. No change.

After a drag, the guide can stop short of the keyboard's last movement, by about 9 to 20 points in the slow Simulator,
until the keyboard is touched again. Keeping room for two rows absorbs that when the toolbar is at the bottom.

## Simulator crashes

lumen crashed often: SIGSEGV, always in wgpu's texture upload during a frame draw. Once, SimMetalHost lost its
connection at a load average of about 350. The crashes are not from this change. In runs of the same steps, main's
build crashed in 3 of 5 runs and the fixed build in 1 of 5. After many crashes the Soft keyboard stopped coming up on
both builds. Shutdown and boot fixed it. Those runs, and a run where the Simulator hung, are not counted.

## Not verified

- A real iPad.
- Landscape.
- Undock without split. It is the same code path, and its frame is also as wide as the window.
- How exact the guide is after a drag on a real iPad.
- iPhone. The phone build compiles. An iPhone still uses only the notifications, with gap 0. Not run.

## Left in place

Nothing. The device was deleted, the Test host and its state were removed, and the Simulator lock was given back.
