# T89: an ask under Needs you closes itself once fixed (2026-12-21)

Done: a fix is queued in agent-runner as B1190, so a Needs you card closes by itself when the thing it waits on passes a recheck. Nothing changes until B1190 is built.

## What was done

- Queued B1190 in the agent-runner project on rycs (normal, commit 0f40c1d32 there, pushed). A BLOCKED or CONFIRM ask carries a recheck that the runner repeats. On pass the card closes and the task reopens.
- B1190 touches agent_runner/recheck.py (new), asks.py, done.py, done_refusals.py, until_watch.py, land.py, brief.py, docs/REFERENCE.md and tests/test_recheck.py (new; the check).
- T89 was over the size limit, so it was split: T89a one card per device, T89b merge health never asks, T89c left-behind notes, T89d run.tools rematch. Those four are NOT queued on rycs yet; each part does its own.
- Added a queue note to T89a, T89c and T89d with `plan note`, so the queued task avoids the false link described below.

## Decisions

- Read all of agent-runner's open tasks first: no duplicate. The nearest is F654 (a triage mode, waits on a person).
- `done --until` exists there, but it takes the ask off Needs you, so it does not cover this.
- Only `plan add` was allowed there, so B1190 was neither edited nor split.

## What failed on the way

- B1190 came out at size 12 (limit 10). The runner there says it waits to be split and starts in 5 min if it is not.
- Its test field has a false note, "still broken after T69". agent_runner/bug_evidence.py linked() saw the word "still" and took lumen T69 for agent-runner's own T69. The T89 parts carry a note to avoid that.

## Checked

- `agent-runner plan` on rycs lists B1190.

## Not verified

- Whether the false note misleads the B1190 session.
- The recheck itself, which B1190 builds.
