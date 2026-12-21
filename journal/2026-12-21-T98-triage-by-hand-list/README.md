# T98: triage of the runner's "Try these by hand" list (2026-12-21)

The list went from 17 checks in 14 entries, plus B72's, which landed during the task, to 10 checks in 9 entries (its limit is 10). B68 passed on the iPhone 15 Pro and left the list. Other checks moved to the Android, Mac and Apollo groups, and two were merged into groups already on the list.

## What was done

- Changed docs/checks.md: a line for B42a and F67's Android keep-awake (T74a) in the Android phone group; a line for F67's Mac keep-awake and one for the `scripts/iphone-check.sh` build and host steps (T97; T75a) in the Mac group; a line for B69 (T58) in the Apollo group; a T98 paragraph under "On the runner's list"; and a T98 paragraph at the end for B68's pass.
- Added plan notes to T74a, T75a and T58 for the moved checks.
- Edited the live list: B68 left it, and B72 is on it.
- The list before and after the change is kept in this folder as by-hand.before.json and by-hand.after.json.
- The two merged lines are not duplicates: each joins checks for one device, so a person does them in one sitting, but every check is still there to do.

## Where each entry went

| Where | Entries |
|---|---|
| Run on the iPhone (passed) | B68 phone upright, Resolution at Follow window, Sunshine Host; left the list |
| Kept on the list (9 entries, 10 checks) | B7 speakers; F50 Wake a sleeping computer; F56 touch feel on the iPhone; B26 Wi-Fi to mobile data; T56 iPhone sound and home indicator swipe (two checks, one entry); F62 on Windows (with F67's Windows keep-awake); B39 iPad (with B41's 120 Hz line); B44 Paste as typing on the person's own Linux computer; B72 (kept, new: on the person's own iPhone over Tailscale, where the Stream froze) |
| Merged | B41 into B39's iPad line; F67's Windows check into F62's Windows line |
| Moved to T74a (Android phone) | B42a Edge menu with the Soft keyboard up; F67's Android keep-awake |
| Moved to T75a (Mac) | F67's Mac keep-awake; T97's `scripts/iphone-check.sh` build and host steps with the Mac answering (the build step was already on T75a, so half a duplicate) |
| Moved to T58 (Apollo on the T490) | B69 pairing with Apollo's one-time PIN when the Host's first saved address is dead |

## What failed

- Nothing failed.

## Pictures

- iphone-turn.jpg: one sheet of 13 screenshots. Top row: upright, with the desktop filling the 1179 px width, then six after turning sideways. Bottom row: six after turning back. Each six are about 0.35 s apart.

## Not verified

- Turning by a real hand: the turns went through WebDriverAgent's orientation endpoint.
- The person's own iPhone: B68 ran on the rig's iPhone 15 Pro only.
- The kept checks were not run.
- The moved checks have not run yet: the Mac is off, no Android phone is attached, and the Apollo Host on the T490 is offline.
- That the runner's page shows the new list after this lands.
