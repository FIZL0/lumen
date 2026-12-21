# R55b: the by-hand pass against the app user

Date: 2026-12-21. Task R55b, branch `task/R55b`.

This compares two usability passes over lumen: the by-hand pass (R53) and the agent-runner app user's first pass (R54). Both ran on lumen at 54f9637 and the Sunshine Test host. The verdicts come from R55.

## What was done

- Read both reports from `~/.local/share/lumen-app-use/` (`by-hand.md`, `app-user.md`).
- Took the verdicts from `docs/research/app-use-verdicts.md` (R55): 28 numbered findings, all real; X1-X3 real and new; 2 false alarms from the reports ruled out.
- Totalled tokens and minutes from the two session logs. The totals are in the cost table of the comparison doc.
  - By hand: 18 minutes, 346,000 tokens (input, cache writes, output), 8.8 million cache reads.
  - App user: 9 minutes, 264,000 tokens, 9.6 million cache reads. It stopped at 241,000 of its 400,000 tokens.
- Wrote `docs/research/app-use-comparison.md`. It says the app user is not good enough: it found none of the four serious problems in full, and 0 of 15 of its findings were false.
- Filed three tasks, all confirmed with `plan <id>`:
  - agent-runner F827: the app-use brief keeps the pass going while its cap has room, and tries the things it listed as not tried.
  - agent-runner F828: the app-use brief names the states and troubles to try (empty start, window sizes, real content at the far end, the other end restarted or refusing or forgetting lumen, a person's way in before ruling out).
  - lumen T95: `scripts/app-user.sh` gains commands for the window sizes, clipboard text, Test host restart, stop and start, a Test host that forgets lumen, and a start with no pairing.

## Decisions

- The severity scale and the severity judgement are this task's own, as the comparison doc says.
- H3 is kept as one row and marked as found by both, though the app user saw only the second half (the list staying Offline).
- App finding 10 is counted as six, and the by-hand ids that match an app finding are merged into one row.

## Not verified

- The queued improvements were not tried by a new app-user pass.
- No finding was re-run for this doc. The verdicts are taken from R55.
- Severity is one reader's judgement.
