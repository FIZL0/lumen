# T178: the stopped Apollo test host check passes

## What and why

- T176 could not check what `agent-runner status` shows while the VM is stopped, because the runner runs the main checkout's `scripts/apollo-host/tool.sh`, which only had the change after the merge.
- T178 runs that one check now that T176 is on main.

## Checks

- The main checkout's `scripts/apollo-host/tool.sh` is identical to this branch's (diff).
- `docker inspect -f '{{.State.Status}}' windows-vm` prints `exited`.
- The main checkout's tool.sh prints `free (stopped: run scripts/apollo-host/up.sh)`, exit 0.
- `agent-runner status`, on its Tools line, prints `Apollo test host: free`; no task is listed as waiting for it.

## Result

- The check passes. No code, config or docs change was needed.
- The VM was not started. Nothing failed along the way.

## Not verified

- The runner starting a `--needs apollo` task while the VM is stopped: no such task was seen waiting or starting during this check, so it stays unverified.
