# R65a: Host gone, then the real iPhone turned

## Log

- 2026-12-28: read R65's journal and `iphone-turn-check.sh`. `ui-15.sh state` said the iPhone 15 Pro was locked by
  another project's task (`owl-T12`), so waiting for the phone. Nothing built or run yet.
- Resumed with the phone free. Built (on the Mac) and signed the IPA, started the Test host on the LAN address.
- Wrote `turn-check.sh` (beside this file) from R65's never-run script, fixing what reading it showed: the pinch
  was off the sideways screen, the device log was never started for a run, lumen was not terminated before a
  launch, and the keyboard button's place now follows T157. It also taps after each run. Not run yet: by the time
  it took the lock, another task (`B764`) held the phone. Test host stopped; waiting again.

## Not verified

- Everything this task asks: waiting for the phone.
