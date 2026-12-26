# T147 The iOS Simulator's free state

T144 could not run the free state of the Simulator check, because another task held the lock. T147 runs it.
The check is `[run.tools.simulator]` in `runner.toml`. It exits 0 when the Simulator is free.

## Checks run on 2026-12-25

- 21:46:22 to 21:47:12 (EST): the check command, read out of `runner.toml` and run with `sh`, 7 times. Every time
  it exited 75, with line 1 `CO-F33a`. An iFizBox task holds the lock.
- From iFizBox's `tools/sim/lock.sh`, read in code and not observed: `state` prints `free` and exits 0 when there
  is no lock, or the lock is stale (unused for 30 minutes), simbox is installed, and simbox lists the device.
  Otherwise it exits 69.

## Not verified

- The free state (exit 0). The Simulator was still busy at every run.
- A real `agent-runner wait-for simulator` park and resume. The `[run.tools.simulator]` entry is now on main, so
  this is the next step. Its outcome is not known yet.

Left in place: nothing. `runner.toml` is unchanged.
