# T68: Triage the Try these by hand list

The list (`.runner/outcome/by-hand.json` in the main checkout, git-ignored runner state) held 13 checks, over
`[run] by_hand_max` (10). It now holds 9.

## What I did

- Merged R31's "hidden home indicator on a real iPhone" into F57's home indicator check (the same check) and
  moved it into the iPhone group of docs/checks.md. F57 is still open, so the check cannot pass yet.
- Dropped R28's "whether the sideways viewer is fixed on the phone": a watcher's note, too vague to run. R31
  settled the question (edge to edge, hide the indicator), so the home indicator line covers it.
- Moved T67's "move a phone between Wi-Fi and mobile data during a Stream" into the iPhone group. T67 is still
  open (its offline test comes first), and the B26 it named does not exist in the plan.
- Kept F56's pinch to zoom on the list: it needs two real fingers, which the iPhone rig cannot make. Also
  added it to the iPhone group for completeness.
- Kept the other 8 as they were (Android phone, MacBook Air, Windows computer with a GPU, this desktop at the
  keyboard, speakers, a sleeping LAN Host, a two-display Host, a 4:4:4 Host): each needs a person or hardware
  this machine lacks.
- Noted on T56 (which runs the iPhone group with the rig) the three new lines.
- Nothing ran on a shared tool: the iPhone 15 Pro is not on USB (T56 has waited on it for hours), and no
  check is about the T490.

A copy of the list before the edit is in the session scratchpad (not kept).

## Not verified

none: the list was counted after the edit (9 items, 9 checks).
