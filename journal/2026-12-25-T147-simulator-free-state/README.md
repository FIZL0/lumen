# T147 The iOS Simulator's free state

T144 could not run the free state of the Simulator check, because another task held the lock. T147 runs it.
The check is `[run.tools.simulator]` in `runner.toml`. It exits 0 when the Simulator is free.

## Checks run on 2026-12-25

- 21:46:22 to 21:47:12 (EST): the check command, read out of `runner.toml` and run with `sh`, 7 times. Every time
  it exited 75, with line 1 `CO-F33a`. An iFizBox task holds the lock.
- 21:47:38: an eighth run also exited 75, `CO-F33a`. Then `agent-runner wait-for simulator` said the Simulator
  was held by `CO-F33a` and gave up the slot. The runner later resumed the same session in the same worktree,
  saying the Simulator was free. So a real park and resume works.
- 22:58:00 to 22:58:03 (EST), the same check command from `runner.toml`:
  - before any lock was taken: exit 0, line 1 `free`.
  - after `tools/ui-sim.sh lock lumen-T147`: exit 75, line 1 `lumen-T147`.
  - after `unlock lumen-T147` (with `IFIZBOX_UI_TIDY=0`, since the device was not used): exit 0, `free` again.
- From iFizBox's `tools/sim/lock.sh`, read in code: `state` prints `free` and exits 0 when there is no lock, or
  the lock is stale (unused for 30 minutes), simbox is installed, and simbox lists the device. Otherwise it exits 69.

## Result

The check works as registered: it exits 0 when the Simulator is free and 75 when it is held. `runner.toml`
needed no change.

## Not verified

None.

Left in place: nothing. The lock was released, and `runner.toml` is unchanged.
