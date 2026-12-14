# T52: live check of pairing with Apollo's one-time PIN (F46)

Blocked: waits on T46 (Apollo test host on the T490).

## What I did

- Looked for an Apollo Host an agent may use. ~/.claude/ACCESS.md lists only the `windows-vm` container on
  this desktop, which agents may not start (AGENTS.md). docs/checks.md says the Apollo checks wait on T46,
  which puts an Apollo Host on the T490 test bench.
- `agent-runner plan T46`: not built yet; it waits for the T490 to come back online.
- So the check cannot run now. Blocked with `--after T46`; it reopens when T46 lands.

## Not verified

- Pair with a real Apollo Host using its one-time PIN: no Apollo Host is reachable by agents until T46 lands.
