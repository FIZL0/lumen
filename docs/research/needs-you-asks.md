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
