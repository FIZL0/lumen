# T63: live check tolerates a loaded machine

## What I did

- `lumen live-check` (`crates/lumen-app/src/live_check.rs`): the averages (and so `--min-fps`) now leave out the
  first second (as before) and the last one. R26's log shows why the last: the stop came at 11.2 s instead of
  10 s (the process was starved), and the window that closed then was a 0 fps tick. Windows that close after
  the stop (the teardown) are left out too (`streamed_windows`). Unit tests: `summary_skips_the_first_and_last_second`,
  `summary_leaves_out_the_windows_after_the_stop` (R26's run 1 shape: was 54.1, now 60.0).
- The brief named only `scripts/live-check.sh`, but the average is computed in the binary, so the fix had to go
  there; computing a second average in the script from the printed lines would have duplicated it.
- `scripts/live-check.sh --test-host`: warns (does not fail) when the 1-minute load average exceeds `nproc`.
- Review: it noted that a normal run now drops the last full streamed second as well as the teardown windows.
  Kept on purpose: in R26 the 0 fps tick closed *before* the (late) stop, so only dropping the last streamed
  window catches it; teardown ticks after the stop are a separate case. One good second less in a 10 s average
  costs nothing. The plain (non --test-host) live check gets the same averaging.

## Check

Runner script: scratchpad `run.sh` (own container `lumen-test-host-t63`, port 59389), `cargo test --workspace`
in a separate cold target dir started 5 s before each run. Controlled load (in place of stress-ng, which is not
installed): 16 busy shell loops, one per core.

| run | load1 at start | worst second | average | result |
|---|---|---|---|---|
| cargo 1 | 51 | 60 fps, 0 dropped | 60.0 | OK |
| cargo 2 | 97 | 60 fps, 0 dropped | 60.0 | OK |
| cargo 3 | 105 | 54 decoded, 2 dropped (6 in the first) | 59.5 | OK |
| cargo 4 | 70 | 60 fps, 0 dropped | 60.0 | OK |
| cargo 5 | 146 | 60 fps, 0 dropped | 60.0 | OK |
| busy loops 1 | 31 | 5 + 2 dropped | 59.9 | OK |
| busy loops 2 | 35 | 0 dropped | 60.0 | OK |

All 7 passed, every one printed the load warning (the machine was already above 16 cores from other agents'
gates). No 0 fps tick showed up this time, so the new last-second rule was exercised only by the unit test with
R26's numbers. The controlled load gave a couple of dropped frames and slower decode/latency (9 ms vs 4-5), not
a stall: load makes the first seconds rougher but did not reproduce R26's stall here.

## Not verified

- The stall itself under the new rule on a live run (it did not recur in 7 loaded runs; covered by the unit test
  built from R26's log).
- stress-ng was not installed; plain busy loops stood in for it.
- Real Apollo host (`windows-vm` is never started by agents).
