# T168: app-user start hung in an agent-runner session, and T161 had already fixed it

Outcome: no code change in this branch. The fix landed in T161 (commit 9a82879, 2026-12-27), and it was checked here.

## What happened

- `scripts/app-user.sh start` hung for 5 minutes in an agent-runner session, then said "lumen did not start". Found and filed during B109.
- Cause: the systemd service got the caller's PATH, with agent-runner's docker wrapper first, but not the AGENT_RUNNER_CONTAINER_* variables. Without AGENT_RUNNER_CONTAINER_SHIMS the wrapper calls itself forever.

## What changed

- Nothing in code. This branch adds only this journal file.
- The fix is in T161: the script passes every AGENT_RUNNER_CONTAINER_* variable to the service with `--setenv`.

## Checked here (2026-12-27, agent-runner session)

- The cause still reproduces: with the variable unset, `docker container inspect nope` runs until the 10 s limit. With it set, it answers in 0.05 s.
- `scripts/app-user.sh start` opened lumen in 38 s, release build included. The screenshot shows the Host list with lumen-test-host online.
- The service had all five variables (CPUS, MEMORY, RUN, SHIMS, SLOT). The lumen-test-host-app container had the runner's limits (8 CPUs, 16368455680 bytes of memory).
- `scripts/app-user.sh stop` exited 0. The service and the lumen-test-host-app container were gone.
- `scripts/audio-check.sh` is the only other user of systemd-run. It uses --scope, which keeps the caller's environment, so by reading it does not have this problem (read, not run).

## Not verified

- `start fresh` and `start apollo` were not run. They go through the same systemd-run call.

## Left alone

- The wrapper looping without its variables is agent-runner's own bug, as T161's journal says.
