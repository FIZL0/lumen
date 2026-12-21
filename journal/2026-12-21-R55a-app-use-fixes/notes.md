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
- Set to later: M2 (stats wrap, words break but can be read), M3 (no feedback with stats off), X1 (crash as the window closes, nothing is lost), L6 (only a 700x320 window), L9 (grey text is faint but readable, and main has new palettes), A6 (stale address text shows before pairing). None stops use.
- F64d got a note: its connect-failure alert covers part of A5; B51 has the rest.

## Notes for fix agents
- Several new tasks carry an automatic "still broken after Bxx" line from agent-runner. It looks like a file-overlap match and is mostly unrelated. B45, B46, B47, B54, B56, B63 and B67 got a plan note saying to ignore theirs.
- Only B44 -> B11 is related.

## Not verified
- No finding was rerun on current main. Nothing was run; read only.
- Causes in the task texts come from the verdicts and code reading. Each task says to check main first.
