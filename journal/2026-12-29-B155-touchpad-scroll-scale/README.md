# B155 touchpad scroll on a scaled screen

## Problem

In a Stream, a touchpad scroll went too far on a scaled screen: by the scale factor, so twice as far at scale 2.
`crates/lumen-app/src/scroll.rs` multiplied PixelDelta by 3 wheel units per pixel, but winit 0.30.13 gives PixelDelta
in physical pixels (logical times the scale; macOS and Wayland both convert with to_physical). Wheel notches
(LineDelta) were not affected. Found by reading the code, not reported by the person.

## Change

- `packets` in `crates/lumen-app/src/scroll.rs` takes the window's scale factor and turns PixelDelta back into
  logical points before the 3 wheel units per point. LineDelta is unchanged.
- `crates/lumen-app/src/shell/stream_input.rs` passes `window.scale_factor()` in the MouseWheel arm, read at each
  event, so a scale change during a Stream counts.
- Two new tests in `crates/lumen-app/tests/scroll.rs`.
- Two-finger touch scroll (`shell/touch.rs`) already divided by the scale, so it is unchanged.

## Checked

- Before the fix, on main's code, the check FAILED, in two places:
  - The unit test `a_touchpad_scrolls_as_far_at_every_scale` failed at scale 1.5: 45 wheel units where 30 is right.
    It was run against main's `scroll.rs`, with the old one-argument `packets`.
  - Live: main's release build in a headless sway, with finger-source axis events of 10 points from a virtual
    pointer, and a Test host with the debug log on port 64989. The Host logged amounts of 30 at scale 1, 45 at 1.5
    and 60 at 2, vertical and horizontal alike. Wheel notches gave 120 at every scale.
- After the fix: all 6 scroll tests pass. The same live run logs 30 at scales 1, 1.5 and 2, on both axes and in both
  directions, with the signs unchanged, and notches still give 120. The scale was changed with swaymsg during one
  running Stream.
- The live run used a throwaway script, not in the repo, that sourced a copy of `scripts/desktop-check/session.sh`
  and a copy of `vpointer.py` with an added finger-scroll step. The Test host container was removed after.

- `cargo test --locked --workspace`: the first run failed in `a_decoder_whose_444_pictures_come_out_as_errors_gets_420`
  (`tests/chroma_fallback.rs`, connecting to its fake Host, on a busy machine). That file then passed three times
  alone, and a second full run with `--no-fail-fast` passed. It runs no scroll code; filed as T201.

## Tried and failed

- None.

## Noticed, not changed

- `packets` rounds each event to whole wheel units and keeps no remainder, so very slow touchpad movement (under
  about 0.17 points per event) sends nothing. At scale 1 it was already so. At scale 2 it now holds too, where the
  doubled value used to get past it.
- Follow-up: filed as B157.

## Not verified

- A real touchpad on the MacBook's Retina screen, or on a scaled Linux laptop. The macOS conversion was read in
  winit's source only. The live check was Wayland with a virtual pointer.
- How the speed feels to a person.
