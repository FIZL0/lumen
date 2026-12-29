# B138 horizontal scroll sign

## Problem

Scrolling sideways in a Stream went the wrong way on the Host. winit's positive x means the content moves right (a
scroll to the left). The Host's positive horizontal amount scrolls right. The MouseWheel arm of
`crates/lumen-app/src/shell/stream_input.rs` passed x on unchanged, so a scroll left reached the Host as a scroll
right. Vertical has the same sign on both sides and was right. R70 found it by reading the code.

## Change

- New module `crates/lumen-app/src/scroll.rs`, with `packets`. It negates x for both LineDelta and PixelDelta.
- `crates/lumen-app/src/shell/stream_input.rs` calls `packets` for the MouseWheel arm.
- New tests in `crates/lumen-app/tests/scroll.rs`.
- Two-finger touch scroll on phones (`shell/touch.rs`) has its own conversion, which already negates x, so it is
  unchanged.

## Checked

- Before the fix, on main's code, the live check FAILED. Both sideways directions were wrong on the Host; up and
  down were right. Setup: lumen release build in a headless sway (Wayland), the virtual pointer
  `scripts/desktop-check/vpointer.py`, and the Test host with debug log on port 64989. Host log amounts: one notch
  left (hscroll:-1) gave scrollAmount 120 (wrong); one notch right (hscroll:1) gave -120 (wrong); up (scroll:-1)
  gave scrollAmt1 120; down (scroll:1) gave -120.
- The new tests, with the conversion moved but the old sign kept: 2 of 4 failed
  (`a_wheel_notch_left_scrolls_the_host_left` and `a_touchpad_scroll_left_scrolls_the_host_left`).
- After the fix, the same live run: left gave -120, right gave 120, up gave 120, down gave -120. All 4 tests pass.
- The live run used a throwaway script, not in the repo, that sources `scripts/desktop-check/session.sh`: start_sway,
  start_device vpointer, start_host, pair_fresh, `lumen connect`, then `feed vpointer` one step at a time and
  `docker logs --since` for the scrollAmount and scrollAmt1 lines.
- winit 0.30.13 source, read for the other systems: X11, Windows and macOS hand x on in the same convention as
  Wayland. Windows negates WM_MOUSEHWHEEL on purpose, and macOS passes scrollingDeltaX unchanged. winit documents the
  convention for all of them.
- `cargo fmt --check` reports differences in many files this change did not touch, so it was not used as a check.

## Tried and failed

- None.

## Not verified

- A real touchpad (PixelDelta) live. It is covered only by the unit test, since the virtual pointer sent wheel notches.
- X11, Windows and macOS live. Only the Wayland window was run.
- What an app on the Host shows on screen. The check reads the amount in the Host's log.
