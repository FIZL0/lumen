# Fewer Needs-you asks from agent-runner (concept K2)

Concept page: https://claude.ai/artifact/EA1SU7KS2K7Bo2dwnzGYQ5 (copy at `.runner/concepts/K2.html`).
The person's feedback (2026-12-10, 3 screenshots in `.runner/uploads/20261210-1544*`): research cards that
want to "ship changes" are too wordy and should queue themselves outside review mode; the by-hand card gives
no hint before it is opened; the "Fix it" cards can't be understood; the runner should try fixes itself.

## What made the 7 cards on 2026-12-10

| Card | Source in agent-runner | Cause |
|---|---|---|
| R1, R2 "Ship these changes?" | `merge.py` (research park, around `block_research`), buttons in `plan_concepts.py` (`SHIP`, `QUEUE`) | Research diff wrote `docs/protocol.md` / `docs/features.md`, outside `[run] findings`. C1 has since widened lumen's `findings` to `docs/*.md`. |
| "4 checks to try by hand" | `outcome.py` `keep_by_hand`, title from `HAND_TITLE` | `--skipped-check --by person/device` from T2, F7, F8, R1. R1's live-host check could run on the virtual test host (T2). |
| F8, T1, F15, R2 "Fix it / Close, it is fine" | `outcome.py` `buttons`, `question` | `--skipped-check --by runner`. Card title is the `did` line; "Fix it" (F712) queues a fix task though nothing failed. T1's check (CI on GitHub) is one `[run] ci_watch` already reads after the merge; F8/F15 need the window wiring that is F8's `next` idea; R2's is trivial. |

## Options (see the page for before/after cards)

- **A. Plain words, same cards**: titles say what to look at; buttons say what happens ("Add it", "Make it a
  separate task", "It's fine", "Queue a task to check it"). Still 7 cards.
- **B. Runner handles it first, then asks in plain words (recommended)**: research diffs outside `findings`
  merge the findings and queue the rest as a task, with a feed line (a card only with `[run] approve`); the
  research brief lists the allowed files; a skipped check is first tried by the runner (CI read after merge,
  a check needing later work moved to the follow-up it queues, trivial ones closed); by-hand checks the runner
  can run here are run, the rest grouped by device. "Fix it" is removed from skipped-check cards. 7 → 1.
- **C. One daily summary card**: everything not broken goes into one card a day with a "Seen" button. 7 → 1,
  but things wait a day and a real problem can be skimmed past.

The build belongs in the agent-runner repo, not in lumen.

## Build (F18, option B approved 2026-12-10)

Option B was approved on the concept page. Its code lives in the agent-runner repo (github.com/FIZL0/agent-runner),
which has its own run and plan. A lumen task slot cannot build it: `agent-runner plan add`, run from a clone of
agent-runner, refuses with "the current directory is in ar ..., but this slot works on lumen".

The build is split into these four agent-runner tasks. File each in agent-runner's plan, with its files and what
"done" means:

- **B1. Research outside findings queues itself.** With `[run] approve = false`, research whose diff reaches
  outside `[run] findings` no longer parks on the "Ship these changes?" card. The merge keeps the findings files,
  queues the rest (kept on `wip/<ID>`) as its own task, and writes one run-log line saying so. The card stays only
  with `approve = true`. Files: `agent_runner/merge.py` (the research park before `block_research`),
  `agent_runner/plan_concepts.py` (`SHIP`, `QUEUE`), `tests/test_merge.py`. Done: a test with approve off lands only
  the findings and files a follow-up naming the other files; with approve on it still blocks with the card.
  Note: the research brief in `agent_runner/brief.py` already names the findings globs, so B1 needs no change there.
- **B2. Runner-checkable skipped checks are not asked.** A `--skipped-check --by runner` is first handled by the
  runner. A check that is CI on GitHub is left to `[run] ci_watch` after the merge. A check that needs later work is
  moved onto the follow-up task the same `done` files (`--filed`/`--next`). Only what is left becomes a card.
  Files: `agent_runner/outcome.py`, `agent_runner/done.py`, `tests/test_outcome.py`. Done: tests show a CI check and
  a check with a filed follow-up make no card.
- **B3. No "Fix it" on skipped-check cards; plain titles.** The skipped-check card's title says what to look at
  (not the task's `did` line). Its buttons say what happens: "It's fine" / "Queue a task to check it". "Fix it"
  (F712) stays only on cards where something failed. Files: `agent_runner/outcome.py` (`buttons`, `question`,
  `FIX`), `tests/test_outcome_actions.py`. Done: a skipped-check-only outcome has no "Fix it" button and its title
  names the check.
- **B4. By-hand list: run what can run here, group the rest by device.** Before a `--by person|device` check goes
  on the "Try these by hand" list, the runner says in `done` when a configured `[run.tools]` entry can run it (so
  the agent runs it instead). The list's summary groups the remaining checks by device, with a one-line hint shown
  before the card is opened. Files: `agent_runner/outcome.py` (`keep_by_hand`, `HAND_TITLE`, `_hand_summary`),
  `agent_runner/done_refusals.py`, `tests/test_outcome_triage.py`. Done: the card's summary lists checks under
  device headings, and the closed card shows a hint line.

Expected effect from the 7 cards of 2026-12-10: 7 → 1.

Filed 2026-12-10: the person had the control session queue these straight into agent-runner's plan, as F744 (B1),
F745 (B2), F746 (B3) and F747 (B4). No GitHub issues were opened. Nothing more is built in lumen; F18 is closed.
