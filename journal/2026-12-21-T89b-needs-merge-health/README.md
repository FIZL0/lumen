# T89b: merge health never asks the person (2026-12-21)

A change is queued in agent-runner on rycs as C108; nothing changes until it is built.

## What was done

- Read the open tasks there and agent_runner/merge_health.py, its tests, project_hosts.py, hosts.py, plan_drop.py.
- Queued C108 with `plan add` (kind C, normal). Commit 32ead4a58 there, pushed.
- Files: agent_runner/merge_health.py, docs/REFERENCE.md, tests/test_merge_health.py (the check).

## Cause found

- Cause (read from the code, not reproduced): run_check files an R task blocked on a DECIDE in whichever project ran the check, and nothing closes it when a later check is clean.
- Evidence in the logs on this desktop: lumen's run.log has the ask R47 at 2026-12-20 08:50:48; sunbird's run.log has B125 landed on main at 08:56:52.

## Decisions

- Not a duplicate: agent-runner's own R51 is one such ask, not work on this.
- A finding must be seen by two checks, the second after 30 minutes, before a look is queued. That would have kept B125 quiet.
- Looks are dropped only when that run's log was read, so a host that is off clears nothing. A look a slot is on is left alone.
- With no agent-runner project reachable: a log line and the report page only.
- Old open asks (such as R51 there and R47 here) are dropped by the first check after the upgrade, in each project whose run does a check.
- These choices are in C108's text and were not in the brief.
- Left as is: the runner there says C108 is too big for one session (size 19, limit 10) and asks to split it. Only one plan add was allowed, so it was neither split nor edited; B1190 (from T89) was in the same position.

## Checked

- `agent-runner plan` on rycs lists C108.

## Not verified

- The new behaviour itself, which C108 builds.
- How the runner there splits C108.
- Lumen R47 stays open here until then, or until the person answers it.
