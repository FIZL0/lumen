# B42 The Edge menu ends above the Soft keyboard

Result: fixed. The Edge menu now ends at the top of the Soft keyboard, and every button can be tapped or scrolled to.

## The report

Seen on the iPhone 15 Pro, upright, 2026-12-21: with the Soft keyboard up, the buttons below Stats were behind the keyboard.

## Why it happened

`edge_menu::show` laid the sheet out in the whole safe area and did not know the Soft keyboard's height. The Keyboard toolbar did.

## Reproduced

Before the fix, the new tests were run on main's layout (the new `keyboard` parameter ignored, everything else the same). They failed on main's code:

- `every_button_can_be_reached_above_the_soft_keyboard ... FAILED`, "upright: behind the keyboard: [Run(FitPicture), HostCommand(Ask(0)), HostCommand(Ask(1))]"
- `a_host_commands_question_stays_above_the_soft_keyboard ... FAILED`, "upright: behind the keyboard: HostCommand(Run(1))"

The test counts a button as reached when any part of it can be tapped above the keyboard, so it names fewer buttons than the person saw. It lists two Host commands too, so the sheet is taller than on a Sunshine Host.

## The fix

- `show` takes the Soft keyboard's height and ends the safe area at `soft_keyboard::toolbar_bottom`, the same place the Keyboard toolbar ends.
- `shell/draw.rs` passes the height it already has, so the menu follows a sliding keyboard.
- The rows already scrolled when too tall.

## Tests

Both tests pass for the iPhone 15 Pro's size upright (keyboard 336 points) and sideways (209 points), with a finger that taps and drags above the keyboard. With the fix switched off again they fail as above.

The first version of the test did not scroll: egui scrolls under a finger only once it has seen a touch event, so the test sends touch events as the phone does.

## Pictures

From `overlay_pictures` (new state `edge-menu-keyboard`), before and after. The system draws its keyboard over the plain area below the menu.

- Upright, left before, right after: ![upright](before-after-upright.png)
- Sideways, top before, bottom after: ![sideways](before-after-sideways.png)

## Not verified

- On the iPhone 15 Pro itself. The phone was free, but its build needs the Mac, and `ssh mba` timed out (Tailscale: offline, last seen a day ago). Since checked by [B42a](../2026-12-21-B42a-edge-menu-on-iphone/): the menu ends above the Soft keyboard on the phone.
- On Android. `adb devices` listed no Android phone.
