# K2: concept, fewer Needs-you asks

- Read the person's 3 screenshots (`.runner/uploads/20261210-1544*`), `.runner/outcome/*.json`, run.log park
  lines for R1/R2, and agent-runner's `outcome.py`, `merge.py`, `plan_concepts.py` to see where each card comes from.
- Built the page from a template with the real screenshots embedded (scratchpad build script), checked it with
  `agent-runner shot` at 390px dark, full height: no sideways overflow, cards readable.
- Options A (reword), B (runner settles first, then plain asks; recommended), C (daily digest). Notes in
  `docs/research/needs-you-asks.md`.
- `agent-runner publish-page` failed: its one-shot hit "Reached max turns (6)" (page is ~270 KB with three
  embedded PNGs). The run page copy was still written to `.runner/concepts/K2.html`. Published the same file
  with the Artifact tool instead: https://claude.ai/artifact/EA1SU7KS2K7Bo2dwnzGYQ5
- lumen has no `docs/STYLE.md`; drew the cards after the run page as seen in the screenshots.

**Not verified**: the pick links were not tapped (one-use; a tap would approve an option). The light-theme
look was not screenshotted, only dark.
