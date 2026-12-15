# T60: triage the Try these by hand list (11 checks down to 10)

## What I did

- Read the runner's list (`.runner/outcome/by-hand.json` in the main checkout, untracked runner state). It held
  12 entries: the ten T55 kept, plus F22 (landed) and B21 (still open, so the runner did not count it: 11).
  A copy of it as it was is `by-hand-before.json` here.
- F22 (Tailscale discovery on a phone, off the home Wi-Fi) went into docs/checks.md as one line in the iPhone group
  and one in the Android phone group. The iPhone one is run by T56 with the iPhone rig (noted on T56); the Android
  one is covered by the third Android item on the list ("the rest of the Android phone group ... discovery").
- B21 (busy-computer restart against Apollo) went into the Apollo group, which T58 runs on T46's Apollo Host (noted
  on T58). Removed from the list so it does not come back on its own when B21 lands.
- The list now holds the same ten as after T55: F31, B17, B14, T27, F7, F10, B7, F50, F25, F47. Checked by
  counting the file's checks (10). The `triage` key is left at T60, so the runner clears it when this lands.
- No duplicates or stale checks among the ten: each stands for one device group in docs/checks.md.

## Run what a shared tool can run

Nothing could be run: `agent-runner status` says the T490 cannot be reached (1466 min) and the iPhone 15 Pro is not
on USB (1403 min). The two moved checks are on tasks that already wait for those tools (T56, T58).

## Not verified

- No check was run: both shared tools were offline, and the ten left need a person or a device this machine lacks.
- The list file is runner state outside git; if the runner rewrites it before this lands, the cut may need doing again.
