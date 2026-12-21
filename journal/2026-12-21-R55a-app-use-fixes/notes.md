# R55a: app-use fixes (2026-12-21)

Task: queued fix tasks for the findings in docs/research/app-use-verdicts.md.

## Done
- Filed 25 tasks, B43-B67 (B43-B48 high, the rest later). List in docs/research/app-use-fixes.md.
- L1 and A10a/L10 hover highlight were already fixed on main (F64b, F64a), so no task.
- Checked causes against current main by reading code only.
- Corrected task texts for B43, B44, B54, B59: they asked for something wrong or unprovable (e.g. a tall window turning a Stream is intended on Hosts that can turn their display).
- Six adds needed --force (B46, B50, B55, B56, B59, B65): different findings, not duplicates.
- Tried and failed: nothing else.

## Priority
- Set to later: M2 (stats wrap), M3 (no feedback with stats off), X1 (crash on close), L6 (short window). None stops use.

## Notes for fix agents
- Several new tasks carry an automatic "still broken after Bxx" line from agent-runner. It looks like a file-overlap match and is mostly unrelated: B46 -> B20 (Android decoder), B54 -> F62 (frame rate), B67 -> B15.
- Only B44 -> B11 is related.

## Not verified
- No finding was rerun on current main. Nothing was run; read only.
- Causes in the task texts come from the verdicts and code reading. Each task says to check main first.
