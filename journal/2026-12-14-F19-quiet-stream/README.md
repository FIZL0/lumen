# F19: the K1 pick, option A (Quiet stream)

The person approved option A, Quiet stream, the recommended option of K1. The concept page is
https://claude.ai/artifact/HJ8YsFfqySDGGccP5x48Kf, and its source is `journal/2026-12-11-K1-ux-concept/concept.html`.

## What was done

- Recorded the pick in `docs/ux.md`: the status paragraph now says A was picked on 2026-12-14, the section is marked
  "(chosen)", and its Files list now gives the paths that exist. B and C are kept for the record, and C can still
  come later behind prefix + Space.
- Compared option A against the code. The code already follows A, since F10 was built on it. The new section
  "Built and still to build (option A)" lists what is built and what is not.
- Filed the gaps as follow-up tasks:
  - F40: stats overlay in three steps
  - F41: one-time hint at the first Stream
  - F42: phone keyboard handle, three-finger tap to open the keyboard, and the ⋯ button
  - F43: edge menu (after F42)
  - F44: Portrait as three choices and the "More" grouping of settings (after F41)
  - F45: Wake for an offline Host
  - F46: pairing with Apollo's one-time code (OTP)
  - F47: Codec · chroma, asking for 4:4:4 when the Host can (found by the spec review: the app never sets
    yuv444 today)

  The spec review also found that the built stats line differs from the concept (drops instead of loss, plus
  latency) and that the Portrait checkbox is hidden on phones; docs/ux.md now says both.

  F41 was refused at first as a duplicate of F40. The two are different work, so it was filed with `--force`.

## Decision

F19's files are only `docs/ux.md` (and this journal). The missing UI pieces are filed as separate tasks rather than
built here. That way they can run in parallel, and each stays inside its own files.

## Not verified

- None of the UI was run. No code was changed in this task. The gate (`cargo test`) runs at done.
