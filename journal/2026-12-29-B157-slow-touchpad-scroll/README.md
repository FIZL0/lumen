# B157 slow touchpad scroll in a Stream

## Problem

In a Stream, very slow touchpad scrolling sent nothing. `packets` in `crates/lumen-app/src/scroll.rs` rounded each
touchpad event to whole wheel units (3 per point) and dropped the remainder, so a movement under about 0.17 points
per event was lost. Found by reading the code during B155, not reported by the person.

## Change

- New struct `Scroll` in `crates/lumen-app/src/scroll.rs` holds the vertical and horizontal remainder; `packets` is
  now its method. It rounds to the nearest whole wheel unit, halves to even, instead of truncating as
  `shell/touch.rs` does, so a wheel notch (120) stays exactly 120 and a slow movement is sent sooner.
- `Streaming` in `crates/lumen-app/src/shell/mod.rs`, built in `crates/lumen-app/src/shell/stream.rs`, owns one
  `Scroll`, one field each, so every new Stream starts with no remainder. `crates/lumen-app/src/shell/stream_input.rs`
  uses it. `mod.rs` and `stream.rs` were not in the task's list but hold the Stream's state.
- The remainder is kept when lumen restarts the picture within the same Stream. It is at most half a wheel unit.

## Checked

- Reproduced: obvious from the code, as `v.round()` was sent and what it cut off was kept nowhere. A test shows it too:
- Before the fix, on main's `scroll.rs`, `slow_touchpad_movements_add_up` in `crates/lumen-app/tests/scroll.rs` FAILED:
  ten movements of 0.1 points got `[]` where 3 packets of 1 wheel unit are right. It stopped at its first case
  (vertical), so the horizontal cases were not reached on the old code.
- After the fix: all 8 scroll tests pass. The same test passes on both axes and both directions, and a new test
  checks that a notch after a slow movement is still 120.
- `cargo test --locked --workspace` passes.

## Tried and failed

- None.

## Not verified

- A real touchpad's very slow scroll in a live Stream. No live run was made, only the unit tests.
- How it feels to a person.
