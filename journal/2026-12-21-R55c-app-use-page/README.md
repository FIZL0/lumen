# R55c: the app-use page

Date: 2026-12-21. Task R55c, branch `task/R55c`.

This task turns the app-use research into one page a reader can open on its own: `docs/research/app-use-page.html`. It sums up whether lumen is usable as a Linux remote desktop, what the two usability passes found, and what was done about it.

## What was done

- Wrote `docs/research/app-use-page.html`: one self-contained page with its pictures embedded, so it opens with no other file.
- Built it from three sources:
  - the three `docs/research/app-use-*.md` files (the by-hand pass, the app user's pass, and the comparison);
  - the by-hand pictures in `~/.local/share/lumen-app-use/by-hand-shots`;
  - journal pictures from R55, B43, B44 and B48.
- Checked the agent-runner shot at 390 and 1280 wide: both show `overflow: none`. Looked at a full-height screenshot of the page.
- The first try had two picture crops come out wrong (the saved-address picture was mostly black). Re-cropped them, and the page now shows them correctly.

## Findings on the page

- Usable as a Linux remote desktop: yes, with limits.
- Problems: 26 in all. That is the 23 from the two passes plus X1-X3.
  - 6 fixed: H1, H2, M5, X2, X3 and L1. Also the hover-highlight half of L10. (X3's fix, B47, reached main during this task; the spec review caught it.)
  - 1 serious, queued: H3 (B45).
  - 19 parked.
- The app user is not yet worth its cost.

## Decisions

- Severity of X1 is medium. Severity of X2 and X3 is high. R55b did not judge these three, so this task's judgement stands in for it.
- Recommended order for the parked fixes: B67, B53, B56, B49, B52.

## Not verified

- The fixes on main were not re-run for this page.
- The status is as of 2026-12-21. B45 may land after this.
- Published with `agent-runner publish-page`: https://claude.ai/artifact/QKaaxqfffHSjQRediKi5Fa
- Not tried on Apollo or on phones.
