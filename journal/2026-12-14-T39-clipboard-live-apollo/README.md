# T39: clipboard_live against Apollo (left for a person)

Date: 2026-12-14. Branch `task/T39`.

T39 is the fourth task in a chain (F23 → T24 → T26 → T29 → T39). Each one was to run `clipboard_live` against
Apollo in the Windows VM to exercise T26's spec-review fixes. None of them could, for the same reason.

## What I did

- Read T29's journal and the person-run steps in `docs/test-host.md` ("Checking Apollo's clipboard"). The steps are
  complete: pairing, VB-CABLE, the run command, what to expect and the cleanup.
- Built and linted the example on the current main again:
  `cargo clippy --locked -p lumen-proto --example clipboard_live -- -D warnings`.
- No code was changed.
- Did not finish with `done` plus a skipped check, because that files one more follow-up task in the same chain.
  It ends blocked with `CONFIRM:` so a person runs the check once, which ends the chain.

## Tried and failed

Nothing. The live run was not tried: agents never start `windows-vm` (AGENTS.md), and the Sunshine test host has no
`/actions/clipboard` endpoint, so the example stops at step 1 there.

## Not verified

1. `clipboard_live` against a live Apollo Host, with VB-CABLE. Needs a person to start `windows-vm` and follow
   `docs/test-host.md`. Expect `clipboard_live: OK` and a counts line ending in `audio: ... 0 errors`.
2. T26's retry limit (16 sends to a full decoder) and the disconnect when media setup fails are error paths that a
   normal passing run does not reach. They stay unchecked live even after the run.
