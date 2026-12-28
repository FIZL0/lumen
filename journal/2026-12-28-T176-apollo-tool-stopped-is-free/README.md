# T176: a stopped Apollo test host is free

## What and why

- `scripts/apollo-host/tool.sh` exited 69 (missing) while windows-vm was stopped, so the runner never started a `--needs apollo` task.
- That task is the one meant to run `up.sh`, so the Apollo test host could never come up by itself. T173 waited on it on 2026-12-28.
- Now: if host.env exists and the container is `exited` or `created`, the tool exits 0 with `free (stopped: run scripts/apollo-host/up.sh)`.
- 69 stays for: never set up (no host.env), container not found, running but no answer or not serverinfo XML, any other docker state (paused, dead).
- The docker state is read before serverinfo, since a stopped VM's bridge address may belong to another container. The tool only runs `docker inspect` and curl.
- `runner.toml`: the comment is corrected, and the `connect` line no longer says "Nothing to do".

## Checks

- Real windows-vm stopped: exit 0 with the line; container still `exited` with the same FinishedAt afterwards.
- APOLLO_HOST_STATE at an empty folder: 69.
- Stand-in docker command and local web server: container gone 69, paused 69, running but silent 69, running and answering serverinfo 0 with the version, answering without XML 69.

## Not verified

- `agent-runner status` no longer listing the Apollo test host as missing: the runner runs the main checkout's tool.sh, so this shows only after the merge.
- The real VM running: not started, since the task did not hold the tool; that path was tried with the stand-ins only.
- shellcheck: not installed here, so not run.
