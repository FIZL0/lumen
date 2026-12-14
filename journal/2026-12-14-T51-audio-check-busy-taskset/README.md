# T51: audio-check.sh busy stretch fails when a lumen thread ends

With `BUSY_TARGET=all`, `scripts/audio-check.sh` could fail at the busy stretch with `taskset: failed to get pid N's affinity: No such process` (seen in B19). `taskset -a -cp` walks lumen's threads and stops with an error when one ends in the middle of the walk. Under `set -e` that ended the check.

## What I did

- Added a function `pin_lumen` to `scripts/audio-check.sh`. It walks `/proc/<lumen pid>/task` and runs `taskset -cp` on each thread, ignoring a thread that has already ended. It fails only if lumen itself has ended or its main thread cannot be pinned.
- Both the pin before the busy stretch and the un-pin after it use `pin_lumen`.
- I chose this over retrying `taskset -a`. Lumen may keep starting and ending threads, so a retry could hit the same race again. A thread created during the walk inherits its creator's CPUs.
- Ran `BUSY_TARGET=all scripts/audio-check.sh` three times in a row on this desktop (Docker Test host). All three passed with exit 0 and printed `OK: the 1000 Hz tone was found, with no gap over 50 ms`.

## Not changed

- The `BUSY_TARGET=audio` path still pins each audio thread with `taskset -cp "$cpu" "$t"` in the audio-thread loop at the start. It can still fail on an audio thread that ends between the listing and the pin. That path was not reported failing, so I left it out of scope.

## Not verified

- That the original race can no longer happen. It was intermittent and I did not reproduce it before the fix. The three passes show that the check passes, not that the race was hit and survived.
