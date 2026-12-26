# T139: Audio check with BUSY_TARGET=all

## What was done

T135 moved the point where `busy_start` is taken to before the setup that moves and pins lumen's audio threads.
The check for `BUSY_TARGET=all` (all of lumen starved, not only its audio threads) was skipped then. This task ran it.
No script change was needed.

I also updated the stale result in `docs/audio-check.md`. Its `BUSY_TARGET=all` bullet still says it failed twice
(2026-12-14, B18). That history stays. The bullet now says that since F54 lumen starts the Stream again, and that on
2026-12-25 (T139) the check passed three times in a row with no gap before or after.

## Check

I ran `BUSY_TARGET=all scripts/audio-check.sh` on this desktop on 2026-12-25, with main at daad8fd and the other
settings at their defaults. The desktop was under load from other work (load average about 22 before the start).
The run was repeated 3 times in a row. All 3 passed (exit 0), with 0 gaps (not even 10 ms) in both windows.

Each time the tone was at -9.0 dBFS on both channels, with 1.000 of the energy at the tone. lumen logged 1
`lumen_audio` warning per run.

- run 1: before 4.5-9.4 s (1000.4 Hz), after 23.5-31.7 s (997.7 Hz), 10900 ms silent during the busy stretch and
  the 8 s after
- run 2: before 4.4-9.2 s (1000.0 Hz), after 23.3-31.3 s (999.9 Hz), 10640 ms silent
- run 3: before 4.4-9.2 s (1000.4 Hz), after 23.2-31.3 s (1001.0 Hz), 10670 ms silent

The silence during the busy stretch is expected, so it is measured and not judged. The Test host container and the
null sink were gone after the last run.

## Tried that failed

None.

## Not verified

None.
