# T44: triage the by-hand checks into docs/checks.md

## What I did

- Read the runner's by-hand list (`.runner/outcome/by-hand.json`, 77 checks from 61 tasks) and compared each check with
  the journals of later tasks and with main at a89db93: T4a (iPhone rig passes over Tailscale), T11 and T13 (Metal
  and CI macOS), T17, T21, T24 and T26 (Apollo runs before the windows-vm ban), T28 and T35 (Stream sound), T34
  (Simulator safe area), plus `scripts/iphone-check.sh` (it taps Connect without Refresh, B9) and
  `crates/lumen-decode/src/lib.rs` (iOS decodes with VideoToolbox, so T4a's Stream covers F30).
- Wrote docs/checks.md: 46 remaining lines in 9 groups (iPhone, Android phone, Apollo, Mac, Windows computer, this
  desktop at the keyboard, Ears, a Host with two Host displays, and agents can run now). Merged duplicates name every
  task id. The 27 covered checks are listed at the end with the task that covered them, so all 77 are accounted for.
- Filed T48 (F24a's opening cost on the T490) and T49 (B16 and F39 on the Android emulator) for the checks agents
  can run without a person.

## Decisions

- Groups beyond the brief's five: Windows computer, this desktop at the keyboard, a Host with two Host displays, and
  agents can run now. Those checks fit none of the five.
- Per-OS checks (sound, discovery, key repeat, input grab) are split into one line per device group, so each group
  is complete for whoever has that device.
- T7 (GPU tests on phone adapters) counted as covered: the colour tests passed on Linux and Metal, and phone pictures
  are checked in a Stream instead.
- B11 stays in the iPhone group: T4a decoded the right key presses, but nobody saw the words on a Host's screen.
- Spec review: B11 moved back from covered (above), F8's mobile part named on T7's covered line, a line naming the
  shelved plan tasks T38 and T39 removed (not in the by-hand list), and the per-device split explained in the
  doc's intro. Kept the extra groups and the two filed tasks (T48, T49), which the triage needed.
- I wrote docs/checks.md myself, not through the docs subagent: the triage is the deliverable, and handing it over
  would have meant passing every finding along.

## Not verified

- Whether the Test host encrypts video: F24a's live encryption check stays under Apollo.
- Whether T4a's Stream ran with audio on: B12's hearing check stays in the iPhone group either way.
