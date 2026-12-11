# F18 needs-you-asks build

## What was done

- Read the K2 concept doc (`docs/research/needs-you-asks.md`, concept page for fewer Needs-you asks).
- Found that agent-runner is a separate public repo (github.com/FIZL0/agent-runner). It is installed by uv from GitHub and worked by its own run and plan.
- Cloned agent-runner to the session scratchpad to find the exact files for each change.
- Wrote the build split into four agent-runner tasks (B1 to B4) in `docs/research/needs-you-asks.md`, under "Build (F18, option B approved 2026-12-10)".

## What failed

- `agent-runner plan add`, run from the agent-runner clone, is refused from a lumen slot. The refusal: "the current directory is in ar ..., but this slot works on lumen".
- Did not push to agent-runner's main. That bypasses its own run and gate.
- Did not open GitHub issues on agent-runner. Its `issues_watch = true` would turn them into tasks. That publishes outside git, and the brief forbids it unless the person says so.

## Outcome

Blocked. The four agent-runner tasks need a person's yes to open the issues, or they must be filed by hand.

**Not verified**: none of the agent-runner behaviour, because nothing was built there.

## Reopened 2026-12-10

The person answered: no issues needed. The control session queued the four tasks straight into agent-runner's
plan as F744 (B1), F745 (B2), F746 (B3) and F747 (B4). Recorded that in `docs/research/needs-you-asks.md` and
closed F18 with nothing more built in lumen.

**Not verified**: the agent-runner behaviour itself; it is built and checked by F744-F747 in agent-runner's own run.
