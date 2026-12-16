# T65: Triage the Try these by hand list

The list (`.runner/outcome/by-hand.json` in the main checkout, git-ignored runner state) held 11 checks,
over `[run] by_hand_max` (10). It now holds 8.

## What I did

- B25 (iPhone held upright with Follow device): moved into the iPhone group of docs/checks.md. The iPhone 15
  Pro rig is a shared tool, and T56 runs that group with `scripts/iphone-check.sh` once the phone is on USB
  again. It is off USB now (3 tasks wait for it), so I could not run it here.
- B21 (busy-restart notice readable on Apollo): a repeat. The Apollo group already holds the busy-computer
  restart check (T60 moved it there); I added "long enough to read" to that line. Agents never use the
  windows-vm, and T58 runs the Apollo group once T46's Apollo Host on the T490 is up.
- B23 (hardware 4:4:4 decode on a newer Intel GPU): already in the 4:4:4 group under F51; added B23's id.
  Neither this desktop's AMD GPU nor the T490's UHD 620 has a 4:4:4 decoder, so no tool here runs it.
- Kept the other 8 as they were (Android phone, MacBook Air, Windows computer, this desktop at the keyboard,
  the speakers, Wake-on-LAN, two Host displays, 4:4:4 Host): each needs a person or hardware this machine
  lacks.
- Noted the cut under **On the runner's list** in docs/checks.md.

A copy of the list before the edit is in the session scratchpad (not kept).

## Not verified

- B25's upright check on the iPhone: the iPhone 15 Pro is not on USB; T56 runs it with the rig.
- The list count was checked after the edit (8 checks, valid JSON).
