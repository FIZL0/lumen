# T91: triage of the runner's "Try these by hand" list (2026-12-21)

The list went from 28 checks in 24 entries to 9 (its limit is 10); the iPhone 15 Pro rig ran six checks that day and found one new bug, B70: lumen stays dark when the iPhone is in light mode.

## What was done

- Ran the checks by hand on the iPhone 15 Pro rig (iOS 27.0.1). lumen was the build B40 installed (main at a44e784 plus B40, with F64a to F64e, B38b and F62). The Test host ran on this desktop with `TEST_HOST_ENCODER=vaapi`, reached over the LAN, and `scripts/iphone-check.sh` was sourced to drive the phone.
- Put the phone back: Reduce Motion off, dark appearance, Frame rate 60, lock released, Test host removed. Left: the phone's lumen is still paired with the removed Test host, which it already had.
- Changed the plan: added B70 (the iOS light-mode bug); added notes to T58, T75a, T74a, T78 and T69 with the checks moved to each.
- Changed docs/checks.md (the T91 paragraph, the passed list, the moved lines and B70) and docs/ux.md (the three lines that said "not yet on a phone").

## Passed on the iPhone

- Dark look, all laid out right and clear of the Dynamic Island: F64a, F64b, F64c and F64e (Host list while it looks and after, Settings, Frame rate list, Add a computer, pairing sheet, connecting box, Keyboard toolbar, Edge menu).
- F64e and B39: dragging the key row sent 0 key packets to the Host; a tap on Esc sent 2.
- F62: Frame rate at Match this screen gave screen_millihertz=120000 (fps=120), and the stats show 120 fps.
- F64a Reduce Motion: with it on, three screenshots of the searching Host list are pixel-identical where the skeleton rows and spinner are; with it off they differed (1340 and 481 pixels).
- B38b: a three-finger swipe up showed Stats in the first screenshot after it.

## Where each entry went

| Where | Entries |
|---|---|
| Kept on the list (9) | B7 speakers; F50 Wake a sleeping computer (now with B45's restart of a real computer during a Stream); F56 touch feel on the iPhone (now with F64d's slides and F64b's flick); B26 Wi-Fi to mobile data; T56 iPhone sound; T56 home indicator swipe; F62 on Windows (now with F64a's Animation effects off and B33's decoder name); B39 iPad; B44 Paste as typing on the person's own Linux computer |
| Run on the iPhone (above) | F64a, F64b, F64c, F64e, B38b, F62's iPhone part |
| Moved to T58 (Apollo) | F59, B46, B47, B48, B44's Apollo part |
| Moved to T75a (Mac) | B33, F64a's reduce motion |
| Moved to T74a (Android) | B39, F64a, F64b, F64c, F64e |
| Moved to T78 | B37 (Ctrl+Alt+Del from the Edge menu; the build on the phone was older than B37); F64c's PIN skeleton |
| Moved to T69 | B40's Xcode build and open |
| Dropped | B38a (it only measured; T94 reads the numbers on the phone); R55 (a duplicate of B44) |

## What failed

- New bug B70 (normal): lumen stays dark when the iPhone is in light mode, both when the setting changes while lumen runs and after a relaunch. The iOS keyboard is light. Cause: winit 0.30's `Window::theme` returns None on iOS ("ignored on iOS"), and `crates/lumen-app/src/shell/app_events.rs` passes that to `egui_winit::State::new`. docs/ux.md says light and dark follow the device.
- Clicking the Reduce Motion switch by its WebDriverAgent element did not toggle it (value stayed 0), so that first run was thrown away. Tapping the switch at the right end of its row did toggle it.
- Not caught: the PIN skeleton. The PIN was already in the first screenshot.
- T69 was blocked on the rig's revoked certificate. The rig works, so T91 reopened it; T78 follows it.
- Tool states: the Mac did not answer ssh; the Apollo test bench was offline; no Android phone was attached.

## Pictures

- iphone-dark.jpg: the dark look on the phone: Host list, Settings, a Stream with the Keyboard toolbar and the Edge menu, and the searching Host list with its skeleton rows.
- iphone-light-mode-stays-dark.jpg: the phone in light mode with lumen still dark (B70): the Host list and the Add a computer sheet, with the light iOS keyboard below.

## Not verified

- That the runner's run page shows the 9 entries after this lands.
- That the kept 9 still hold as written; they were not run today.
- The moved checks: none of them has run yet.
- The light look on a phone: B70 is open.
- The PIN skeleton: not caught.
- B38b's own redraw request: Stream frames also redraw, so the Stats screenshot does not prove the gesture caused it.
