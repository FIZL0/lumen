# T61: triage the Try these by hand list (12 checks down to 10)

## What I did

- Read the runner's list (`.runner/outcome/by-hand.json` in the main checkout, untracked runner state). It held
  12 entries: the ten T60 kept, plus F55's two new checks (the phone UI as a grouped list: Host list, Add a computer
  sheet, pairing sheet, Settings screen). A copy of it as it was is `by-hand-before.json` here.
- F55's iPhone check (the Host list, Add a computer sheet and pairing sheet, `scripts/iphone-check.sh phone`) went
  into docs/checks.md as one line in the iPhone group. T56 runs it with the iPhone rig.
- F55's Android check (the Host list, Add a computer sheet, pairing sheet and Settings screen look right, and Back
  leaves Settings and closes a sheet) went into the Android phone group as one line. It is covered by the third
  Android item on the list, which now also names "the new Host list and sheets, Back leaving Settings and closing
  sheets".
- F55 removed from the list so it does not come back on its own. The B14 entry's text was widened to also say "the
  new Host list and sheets, and Back leaving Settings and closing sheets".
- The list now holds the same ten as after T60: F31, B17, B14, T27, F7, F10, B7, F50, F25, F47. Checked by counting
  the file's checks (10). The `triage` key is left at T61, so the runner clears it when this lands.
- No duplicates or stale checks among the ten: each stands for one device group in docs/checks.md.

## Run what a shared tool can run

Nothing could be run: the T490 cannot be reached (about 1500 min) and the iPhone 15 Pro is not on USB (about 1436
min). The iPhone check is on T56, which already waits for that rig.

## Not verified

- No check was run: both shared tools were offline, and the ten left need a person or a device this machine lacks.
- The list file is runner state outside git; if the runner rewrites it before this lands, the cut may need doing
  again.
