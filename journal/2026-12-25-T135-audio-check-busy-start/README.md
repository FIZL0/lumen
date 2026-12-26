# T135: Audio check takes the busy stretch's start before its own setup

## What was done

`scripts/audio-check.sh` took `busy_start` only after lumen's audio threads had been moved into the threaded
cgroup and pinned to one CPU. A short gap caused by that move then fell at the end of the 'before the busy
stretch' window. In T134's first run that was a 90 ms gap at 10.35 s, with the window ending at 10.4 s.

Now `busy_start` is taken first thing in the busy branch, before the setup for either `BUSY_TARGET`. The
'before' window therefore ends before the move, and any gap from the move falls in the busy stretch, which is
only measured and never fails the check.

## Check

I ran `scripts/audio-check.sh` (with its defaults: BUSY_TARGET=audio, 6 s busy) 3 times in a row. All 3 passed,
with 0 gaps in both windows:

- run 1: before 4.5-9.5 s, after 17.6-25.7 s, OK
- run 2: before 4.7-9.6 s, after 17.8-26.0 s, OK
- run 3: before 5.1-10.1 s, after 18.2-26.2 s, OK

## Tried that failed

None.

## Not verified

- I did not run `BUSY_TARGET=all`. It shares the same change, and the task's check names only the default run.
