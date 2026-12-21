# T89d: a new or changed [run.tools] entry reaches the asks it answers (2026-12-21)

A fix is queued in agent-runner on rycs as B1193; nothing changes until it is built.

## What was done

- Read there (agent-runner on rycs, main at aab8f2c73 when read): plan/TODO.md (open tasks), agent_runner/outcome.py (the by-hand and tool functions and on_done), outcome_triage.py (settle, settle_hand, settle_backlog, act), outcome_limits.py, until_watch.py, land.py (reopen_until), shared_tools.py (its function names), settings_live.py (its header), tests/test_outcome.py (its first lines).
- Read here: lumen's runner.toml ([run.tools]), .runner/outcome/by-hand.json, plan/TODO.md (T38, T39, T56, T59, F59), and the forbidden names in lumen's AGENTS.md.
- Queued B1193 with `plan add` (kind B, normal).
- Files: agent_runner/tool_rematch.py (new), agent_runner/until_watch.py, agent_runner/land.py, docs/REFERENCE.md, tests/test_tool_rematch.py (the check).

## Cause found

- A check is matched to a [run.tools] entry only once, when its task ends: outcome.keep_by_hand calls by_tool. settle_hand skips settled items, so a tool added later never reaches them. A CONFIRM ask never goes through by_tool at all.
- So T59 (its CONFIRM) and the by-hand check of F59 asked a person for Apollo, though run.tools.apollo was added after both were written.
- F59's check also says the windows-vm must not be started by agents. names_forbidden (B1143) keeps such a check by hand, though the tool it names is Apollo's. by_tool then queues a check without --needs.

## Evidence

- A scratch script (not kept) ran the matching functions of the installed agent-runner 0.133.0 here (rycs runs 0.134.0) on lumen's runner.toml, its by-hand.json, and the texts of T59 and F59 in plan/TODO.md.
- tool_for gives "Apollo test host" for T59's ask and for F59's check. names_forbidden gives "windows-vm" for F59's check, and "" for T59's ask.
- With apollo as the only tool, T56's iPhone sound check also gets "Apollo test host", through "test host" in the label. With all four tools it gets "iPhone 15 Pro".

## Decisions

- Not a duplicate: F747, F794 and B1147b (done on rycs, plan/DONE.md) match a check only when a task ends. Open B1190 rechecks an ask, B1191 folds Needs you cards, B1192 is left-behind notes.
- The first round takes every tool as new, so lumen may once get a few low check tasks for the iPhone, Android and Mac tools too, not only Apollo.
- Shelved asks are left alone, because the person put them away. So lumen's T38 and T39, which also name Apollo, stay shelved.
- B1190 also changes until_watch.py and land.py, which this task changes too. The runner there is meant to keep tasks that share files apart (not checked here).

## Checked

- `agent-runner plan B1193` on rycs shows the task with its text and files.
- The commit on rycs is 7796c1d3c (the plan add commit). Its git status shows main level with origin/main, so it is pushed.
- The line has no "(... after <id>: first say why ...)" tail. `plan add` gave no size warning; it printed only "added B1193 (normal)".

## Not verified

- The new behaviour itself, which B1193 builds.
- T59 and F59's check keep asking a person in lumen until B1193 lands and is installed here.
