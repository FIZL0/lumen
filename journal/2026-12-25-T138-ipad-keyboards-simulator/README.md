# T138 iPad keyboards in the Simulator: checked on this desktop

## Result

Passed in the Simulator. B39's iPad check passed in an iPad Pro 13-inch (M5) Simulator, iPadOS 27.2, on this desktop
(simbox/x86sim). The Simulator streamed from a Test host of this worktree (port 55989). A real iPad is not checked.

The Simulator build needed a fix first: lumen quit at launch in every iOS Simulator (see below).

## What was checked

`upright.jpg`, left to right:

1. Hardware keyboard connected. `hello` typed on it and shown in the Host's terminal. Keyboard toolbar at the bottom.
2. Floating Soft keyboard. Keyboard toolbar at the bottom.
3. Floating keyboard dragged up and to the right. Keyboard toolbar still at the bottom.
4. Docked Soft keyboard. Keyboard toolbar on its top edge.

`sideways.jpg`: hardware keyboard, then floating keyboard. Keyboard toolbar at the bottom in both.

## Found: letters typed on the floating keyboard are lost

Not part of this check, and not fixed here: filed as B88. A `g` tapped on the docked Soft keyboard reached the Host. After
the pinch that floats the keyboard, an `h` tapped on it did not (no key packet in the Host's debug log). iOS posts
willHide and didHide when the keyboard starts to float, and no didShow after it. So lumen takes the Soft keyboard as
hidden and drops what is typed. One tap on the Keyboard toolbar's keyboard button, with the floating keyboard up, and
the next `h` arrived.

## Timing

One screenshot about 4 s after the pinch that floats the keyboard still showed the Keyboard toolbar at the docked
height. The floating keyboard's own keys were still blank then. The next picture, at least 3 s later, had the
Keyboard toolbar at the bottom. The Simulator is slow (it runs translated code), so how fast the row drops on a real
iPad is not known.

## Fix: lumen quit at launch in the Simulator

Every iOS Simulator run ended with `-[CAMetalDrawable addPresentedHandler:]: unrecognized selector`. The Simulator
SDK's MTLDrawable.h does not declare that method. Now `pacing::DRAW_ON_ARRIVAL` is false when `target_abi` is "sim"
(`crates/lumen-app/src/shell/pacing.rs`), and `crates/lumen-app/src/shell/screen_time.rs` does not watch the drawables
there. The Simulator then draws as the desktop does. Nothing changes on a real iPhone or iPad.

## Build

- `scripts/build-ios-linux.sh` got `--simulator [OUT_APP]`. The default target is `target/ios-linux-sim/Lumen.app`.
- The Mac was off. The SDK was an iPhoneSimulator 26.2 SDK already on this desktop, in `~/.local/share/hst-ios`, given
  with `IOS_SDK`. No SDK was copied to `~/.local/share/ios-sdk`, because `check-targets.sh` takes the newest SDK there.
- The phone build still builds after the change.

## Tried and failed

- `x86sim type` found no focused text field in lumen. The text goes through a hidden field. Keys were sent with
  `x86sim key` instead.
- `x86sim tap X Y` takes pixels, not points. Taps were sent as `long-press X Y --ms 250`, in points.
- The Simulator SDK could not come from the Mac. ssh timed out.

## Not verified

- The split keyboard and the shortcut bar of a hardware keyboard on a real iPad. The Simulator showed no bar.
- How quickly the Keyboard toolbar drops on a real iPad.
- The Simulator build through Xcode. The Mac was off.

## Left in place

Nothing. The Simulator device `lumen-ipad` was deleted, iFizBox's Simulator lock was given back, and this worktree's
own Test host was removed.
