# T98: triage of the runner's "Try these by hand" list (2026-12-21)

The list went from 17 checks in 14 entries to 10 checks in 9 entries (its limit is 10); the checks moved to the Android, Mac and Apollo groups, and two were merged into groups already on the list.

## What was done

- Changed docs/checks.md: a line for B42a and F67's Android keep-awake (T74a) in the Android phone group; a line for F67's Mac keep-awake and one for the `scripts/iphone-check.sh` build and host steps (T97; T75a) in the Mac group; a line for B69 (T58) in the Apollo group; and a T98 paragraph under "On the runner's list".
- The list before the change is kept in this folder as by-hand.before.json.

## Where each entry went

| Where | Entries |
|---|---|
| Kept on the list (9 entries, 10 checks) | B7 speakers; F50 Wake a sleeping computer; F56 touch feel on the iPhone; B26 Wi-Fi to mobile data; T56 iPhone sound and home indicator swipe (two checks, one entry); B44 Paste as typing on the person's own Linux computer; B39 iPad (with B41's 120 Hz line); F62 on Windows (with F67's Windows keep-awake); B68 phone upright, Resolution at Follow window, Sunshine Host (waiting for the rig) |
| Merged | B41 into B39's iPad line; F67's Windows check into F62's Windows line |
| Moved to T74a (Android phone) | B42a Edge menu with the Soft keyboard up; F67's Android keep-awake |
| Moved to T75a (Mac) | F67's Mac keep-awake; T97's `scripts/iphone-check.sh` build and host steps with the Mac answering (the build step was already on T75a, so half a duplicate) |
| Moved to T58 (Apollo on the T490) | B69 pairing with Apollo's one-time PIN when the Host's first saved address is dead |

## What failed

- Nothing failed. Nothing was run, so there was no result to fail.
- B68 is waiting for the iPhone 15 Pro rig, which B72 held when T98 started.

## Not verified

- The kept checks were not run.
- The moved checks have not run yet: the Mac is off, no Android phone is attached, and the Apollo Host on the T490 is offline.
- That the runner's page shows the new list after this lands.
