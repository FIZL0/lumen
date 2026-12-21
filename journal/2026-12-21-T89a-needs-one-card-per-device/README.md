# T89a: one card per device in Needs you (2026-12-21)

A fix is queued in agent-runner on rycs as B1191; nothing changes until it is built.

## What was done

- Read agent-runner's open tasks and the code: agent_runner/outcome_fold.py (same_cause, fold_same_cause), agent_runner/ui_model_need.py (needs_rows, answer), shared_tools.asks, until_watch.asks.
- Queued B1191 with `plan add` (kind B, normal). The task says one card per device for tool-NAME, until-tool:NAME and free-text asks, and sets the edges.
- Files: agent_runner/outcome_fold.py, agent_runner/ui_model_need.py, docs/REFERENCE.md, tests/test_outcome_fold.py (the check).

## Cause found

- Cause (read from the code, not reproduced): outcome_fold.same_cause (F793) only folds two items that share a label, and only out of BLOCKED, CONFIRM, DECIDE. TOOL and UNTIL items never fold, so tool-mac and until-tool:mac stay two cards, and until-tool:t490 stands beside T48.

## Decisions

- Not a duplicate: F793 (done there) folds asks with the same cause but only with the same label. Open B1190 (a recheck on an ask) and F654 (triage mode) are other work.
- The task's own ask leads the card, because it is the one that can be answered. tool- items have no answer buttons.
- An answer is not passed to tool- or until- ids; those clear by themselves.
- Only BLOCKED asks to get the device back fold. Checks and choices that merely name a device do not.
- The text avoids the words that made B1190 link to a wrong old task.
- The terminal lists (`agent-runner needs`, `status`) print each ask on its own line and are left out of the task: it is about the cards on the page.

## Checked

- `agent-runner plan` on rycs lists B1191.

## Not verified

- The fold itself, which B1191 builds.
- The double cards were not reproduced here.
