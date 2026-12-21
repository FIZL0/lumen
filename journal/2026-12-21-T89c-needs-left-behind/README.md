# T89c: left-behind notes never make a Needs you card (2026-12-21)

A fix is queued in agent-runner on rycs as B1192; nothing changes until it is built.

## What was done

- Read the open tasks there, agent_runner/outcome_triage.py, agent_runner/outcome.py, agent_runner/brief.py, agent_runner/bug_evidence.py and tests/test_outcome_triage.py.
- Queued B1192 with `plan add` (kind B, normal).
- Files: agent_runner/outcome_triage.py, agent_runner/outcome.py, agent_runner/brief.py, tests/test_outcome_triage.py (the check).

## Cause found

- Cause (read from the code and reproduced, see Evidence): T75 ended partial with follow-ups filed, by-hand checks and a leftover. settle turns partial into fixed, then left_behind_only says no because by_hand is set, and settle empties by_hand a few lines later. So the leftover alone stays and makes the card, and settle_backlog skips it from then on because it is settled and acted. F791's test only had a leftover with nothing beside it.
- Evidence: T75's `done` command in its session log had --result partial, --filed, by-hand skipped checks and --leftover. Run in a scratch script against the installed agent-runner 0.133.0 (settle then act, plan add faked), that shape gives a card, and so does a fixed outcome with by-hand checks or with a next idea beside a leftover. A leftover alone, or a partial with a filed follow-up and a leftover but no by-hand checks, gives none. So it reproduces on 0.133.0, and an old version is not the cause: F791 is in v0.128.0 (2026-12-15), T75 landed 2026-12-17 (the version lumen's run used that day is not in its log).

## Decisions

- Not a duplicate: open B1190, B1191 and C108 are other work.
- A leftover beside a real ask (not possible with nothing to try, a check that could not be queued) stays part of that card, because the card is there for the ask.
- Old settled files are cleared too, else T75's card would stay.
- The wrong words in the brief and in the line `done` prints are in the task, which the brief for T89c did not ask for by name.

## Checked

- `agent-runner plan` on rycs lists B1192 (commit aab8f2c73 there, pushed). Its text has no wrong link to an old task,
  and `plan add` gave no warning that it is too big.

## Not verified

- The new behaviour itself, which B1192 builds.
- T75's card stays in lumen until that lands and is installed, or until the person closes it.
