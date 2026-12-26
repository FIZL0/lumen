# T144 The iOS Simulator as a shared tool

T142 found the iOS Simulator busy and could not wait, because lumen had no such shared tool. Task T144 adds it.
A task takes the Simulator with `--needs simulator`. A task that finds it busy or missing waits with
`agent-runner wait-for simulator`.

## What changed

- `runner.toml`: new `[run.tools.simulator]`, label `iOS Simulator`, after `iphone15`. Its check runs iFizBox's
  `tools/ui-sim.sh state`. It exits 0 when free, 75 when busy (line 1 names the holder), and 69 when missing.
- The lock is iFizBox's, so both projects share one.

## Decisions

- No wrapper script. The check is one line in `runner.toml`.
- If iFizBox's script is not there, the check exits 69 with a reason. The runner reads a shell's 127 as unknown,
  not missing.
- iFizBox's page, start and buttons were left out. They are managed from iFizBox's own Tools page entry, and the
  task did not ask for them.

## Checks run on 2026-12-25

- agent-runner's config validation (`tools_problem`) accepts the table.
- The check, run for real: exit 75, line 1 `CO-F33a`. An iFizBox task held the lock.
- With HOME pointed at a folder that does not exist: exit 69, `no Simulator driver at ...`.
- `agent-runner wait-for nosuchtool` in the main checkout, before the merge, does not list simulator. The runner
  reads the main checkout's `runner.toml`. In a scratch clone of this branch
  it does: `the project has: iphone15, simulator, android, mac, apollo` (a clone has no `t490`, a device kept
  outside `runner.toml`).

## Not verified

- The free state (exit 0). Another task held the Simulator throughout.
- A real `wait-for simulator` parking and resuming a session. That needs the entry on main.

Left in place: nothing.
