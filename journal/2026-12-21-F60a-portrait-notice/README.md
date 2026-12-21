# F60a: the rest of F60, the Portrait notice

F60 landed in part: its commit 5bde9e2 already showed the Portrait notice on an Apollo Host whose Virtual display is
not ready or not capable. The rest was left on branch `leftover/F60` (fdc23ee): 5 uncommitted files that the runner
saved when that session ended, and never merged. This task ports them onto the shell as C4 split it. F60 had edited
`shell/mod.rs`; that code now lives in `portrait_mode.rs`, `stream.rs`, `draw.rs`, `app_events.rs` and `mod.rs`.

## Change

- New `PortraitNotice` in `crates/lumen-app/src/portrait.rs` holds the line, apart from the restart notice
  (`Streaming.notice`). Before, both shared one slot, so each could overwrite the other.
- The Portrait notice waits while a restart notice shows. Its 6 seconds (`NOTICE_FOR`) start only once the picture
  is there and no other notice is in its place.
- It goes at once when the Stream is turned wide. If that happens before its time started, it can be said again
  later in the Stream. Otherwise it is said once a Stream.
- A turn with no new Stream now redraws, so the line shows or goes at once.

## Decisions

- The task text does not say what "the rest" was. The leftover is taken as the definition of the task, as F60's own
  text was otherwise already met on main. No wording changed.
- If a restart notice appears while the Portrait notice is up, the Portrait notice gets its whole time
  again afterwards. The spec review found that the leftover let its time run out behind the restart notice.

## On the way

- The leftover did not apply to `GLOSSARY.md` cleanly: both sides added terms at the end. Both were kept.
- `shell/mod.rs` was ported by hand, since C4 had moved the code.

## Checked

- `cargo test -p lumen-app --test portrait`: 14 pass, 3 new, for the timing, a restart in the middle and turning
  wide.
- `cargo test -p lumen-app --test phone_layout`: 11 pass.
- `cargo clippy -p lumen-app --all-targets` is clean.
- Both pictures looked at on an upright iPhone. The line wraps to two lines inside the safe area:
  [not ready](portrait-notice-not-ready-upright.png) and
  [not capable](portrait-notice-not-capable-upright.png).
- Test gate: `cargo test --locked --workspace` passes (684 pass, 7 ignored). Earlier runs failed in lumen-decode and
  lumen-render because this worktree's `target` held test binaries built in a deleted scratch folder. Touching the
  files that use `env!("CARGO_MANIFEST_DIR")` made cargo rebuild them. Filed as T92.

## Not verified

- The line in a live Stream from a real Apollo Host whose driver is not ready. The driver state has not been produced
  on the Apollo test host, so the tests use synthetic serverinfo.
- The wiring in the shell (`draw.rs`, `app_events.rs`) has no test of its own. Only the `PortraitNotice` logic does.

## Left

- Branch `leftover/F60` can be deleted, locally and on origin, once this is on main.
