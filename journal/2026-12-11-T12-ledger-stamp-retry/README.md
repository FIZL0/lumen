# T12 ledger stamp, retry of T9

Task T12 is a follow-up of T9, which was itself a follow-up of R12. The task is to update the "last read" stamp on line 1 of `/home/ryha/runs/lumen/person-ledger.md` from `2026-12-11T08:10Z` to `2026-12-11T12:15Z`, as planned in `journal/2026-12-11-T9-ledger-stamp/README.md`.

## What I did

Read the ledger: line 1 still says 08:10Z. Tried the Edit tool once more. The PreToolUse git fence refused it again:

`/home/ryha/runs/lumen/person-ledger.md is outside your worktree (/home/ryha/runs/lumen/s1)`

I did not write it through the shell, on purpose: that would get around the fence.

## Why this stops here

Each attempt files another follow-up that hits the same fence (R12, then T9, then T12). No slot can make this edit while the ledger sits outside the worktree. So T12 is blocked on a person's decision instead of filing T13. Either:

- let the fence allow the ledger path, or
- move the ledger into the repo (for example under `journal/` or `research/`) so slots can write it.

## Impact

Nothing is lost meanwhile. The stamp only keeps entries from being logged twice, and no new person input exists between 08:10Z and 12:15Z.

**Not verified:** none. The ledger now lives in the repo, so the edit was made and is in this commit.

## Reopened with the person's answer

The person answered: move the ledger into the repo at docs/person-ledger.md. R16 had already done the move and carried over all entries and improvements from the old file (checked: every entry heading and improvement 1-17 of the old ledger in the runner folder is in docs/person-ledger.md). So this pass logged the answer as a ledger entry, bumped the "last read" stamp, and added runner improvements 18-20 (route set-up blocks to the control session; no retry chains of follow-ups; apply obvious fixes instead of asking). No code changed.
