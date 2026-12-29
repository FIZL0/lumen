# B132: the next display Key combo on the two-display Foundation host (2026-12-28)

Outcome: fixed for two displays. B132a is for three or more, not done.

## Reproduced

On main's code, before the fix:

- The new unit test `switches_between_two_displays_when_the_streamed_one_is_not_listed` failed: unwrap on None at the
  first assert.
- The live `scripts/apollo-host/foundation.sh check` failed:
  - "/displays during the Stream lists: `\\.\DISPLAY2`"
  - "display in the picture before: 1; after the Key combo: 1; after a second one: 1"
  - "FAIL: the Key combo did not bring the second display"

Picture: `journal/2026-12-28-B132-next-display-foundation/main-before-after-again.png`.

## The fix, and after

- `next_display` (crates/lumen-app/src/session.rs) picks the listed display when the streamed one is missing from
  `/displays`.
- `switch_display` (crates/lumen-app/src/shell/stream.rs) ends the Stream without `/cancel`, so it comes back with
  `/resume` plus `display_name`.

After: the 6 unit tests in crates/lumen-app/tests/next_display.rs pass. The live check prints "before: 1; after the
Key combo: 2; after a second one: 1" and "pass: the Stream came back on the other display, both ways". Run twice, the
second time on the final code.

Picture: `journal/2026-12-28-B132-next-display-foundation/fix-before-after-again.png`.

## Decisions

- Split into B132 (two displays) and B132a (three or more, which needs the full display list remembered).
- With several displays listed, none primary and nothing picked, the first still counts as the current one, as
  before. The trial patch changes this, against the existing test `no_primary_flag_starts_after_the_first` (read from
  its code, not run).
- A lone listed primary with nothing picked means one display, so there is nothing to switch to.
- The old one-display test used a lone non-primary display. That now means the primary is hidden, so the test uses the
  primary.

## Went wrong

`cargo fmt -p lumen-app` reformatted the whole crate, because the repo is not kept in rustfmt's style. I reversed it,
so only the intended edits remain.

## State left

The VM is stopped, and so is Docker, which `up` had started. The VM's disk is kept on the T490.

## Not verified

- Three or more displays: the VM has two (B132a).
- A real Host with two physical monitors and a GPU.
- A Host set to stream a display that is not its primary (B132a).
