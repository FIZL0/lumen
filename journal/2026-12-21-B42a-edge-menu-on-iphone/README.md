# B42a The Edge menu above the Soft keyboard, checked on the iPhone

Result: fixed. On the iPhone 15 Pro, the Edge menu now ends above the Soft keyboard and Cancel is whole. This is the iPhone check that [B42](../2026-12-21-B42-edge-menu-over-keyboard/) could not run.

## Why this task existed

B42's code and tests landed in dd7b083, but its session ended before `done`. Its docs/ux.md line, journal and pictures stayed on branch `leftover/B42`. This task brought them in and ran the check. No code changed here. Taking docs/ux.md whole from that branch would have dropped B45's newer line, so only B42's sentence was added by hand.

## Reproduced before the fix

- Offline: with the Soft keyboard height ignored in `edge_menu.rs` (the layout from before dd7b083), `every_button_can_be_reached_above_the_soft_keyboard` and `a_host_commands_question_stays_above_the_soft_keyboard` failed. With the fix, all 6 edge_menu tests pass.
- On the iPhone 15 Pro (iOS 27): the phone still had B40's build. With a Stream from the Test host and the Soft keyboard up, the Edge menu's buttons below Stats, Cancel included, were behind the keyboard, and Stats was partly covered, as reported.

## After the fix

Same phone, same steps (a swipe in from the left edge opens the menu), this branch's build:

- Upright: the menu ends above the Soft keyboard, Cancel whole. Fit picture is partly cut until the rows are dragged up. Dragged up, it shows whole; tapping it closes the menu, as running an action does.
- Ctrl+Alt+Del, behind the keyboard before, reached the Host. The Host's log shows Ctrl, Alt and Delete pressed and released.
- Sideways: two columns, about one and a half rows at a time, Cancel above the Soft keyboard. The picture shows the rows part-way through their scroll, kept from upright.

Pictures in this folder: `iphone-upright-before-after-scrolled.jpg` (left before, middle after, right after with the rows dragged up) and `iphone-sideways-after.jpg`.

## How it was run

The Mac did not answer ssh, so the app was built on Linux with B40's scratch recipe, linked as SDK 27.1. The Test host was bound to the LAN address.

Things that went wrong on the way: WebDriverAgent did not answer for a moment after the install, then did. `scripts/iphone-check.sh`'s text recognition found no words on the menu's buttons, so taps used fixed places.

## Left behind

- The iPhone has this branch's lumen build over B40's.
- The Host added for the check was forgotten again.
- The phone's lock was released and the Test host stopped.

## Not verified

- A real Android phone (`adb devices` listed none).
- An Apollo Host's Host commands in the Edge menu on the phone. The Test host is Sunshine; the offline tests cover them.
- Dragging to the last rows (Ctrl+Alt+Del, Portrait, Fit picture) sideways on the phone. The offline test reaches them.
- An Xcode build of the app (the Mac did not answer).
