# F38 touch Trackpad

Task F38 wires Trackpad mode, the recogniser that F27 built in `lumen_input::touch::Trackpad`, into the phone Stream screen. A finger on the phone's screen now moves the Host's pointer, taps click, and two-finger swipes scroll.

## What changed

- `crates/lumen-app/src/shell/touch.rs` (new): `TouchTrackpad` wraps the recogniser.
  - It turns a winit `Touch` into a `lumen_input` `TouchEvent`, with the time in milliseconds since the Trackpad was made.
  - It converts the recogniser's outputs:
    - `MouseMove` becomes relative mouse motion packets.
    - `ButtonDown` and `ButtonUp` become mouse button packets.
    - `Scroll` becomes scroll packets, or horizontal scroll packets.
    - `Action` is a local action, run through `run_action`.
  - Scrolling is natural: fingers moving down scroll the content up. It is 3 wheel units per point of finger travel, about 40 points per 120-unit notch, as the desktop wheel path does. Sub-unit remainders are kept.
  - `tick` and `deadline` start a long-press drag while a finger is held still.
  - `release` lets go of a held drag and forgets the fingers.
- `crates/lumen-app/src/shell/mod.rs`:
  - `Streaming` has a `trackpad`, built from the gesture map in the input config and the window's scale factor.
  - `stream_input` handles `WindowEvent::Touch` only on iOS and Android, behind the `TOUCH_AS_TRACKPAD` const. Desktop touchscreens are left alone.
  - Gesture actions run through `run_action`.
  - `ScaleFactorChanged` updates the scale.
  - `Focused(false)` releases a held drag.
  - `about_to_wait` ticks the Trackpad, and wakes the loop at its long-press deadline.
- Decision: pointer moves use physical pixels times the recogniser's sensitivity (1.5), as F27 designed. Scrolling goes by points. On a 3x phone a full-width swipe is about 1770 Host pixels. A spec review pointed out that pointer speed then depends on the phone's scale. It is left as is, to tune after a live try.
- Test: `crates/lumen-app/tests/touch_trackpad.rs`, seven tests:
  - one-finger drag
  - tap
  - two-finger vertical scroll
  - sideways scroll
  - long-press drag
  - focus loss in the middle of a drag
  - the gesture map: a two-finger tap is a right click, and a three-finger tap is an action

## Checks run

- `cargo test -p lumen-app --test touch_trackpad` passes, 7 tests.
- `cargo clippy` is clean.
- `cargo check -p lumen-app --lib --no-default-features --target aarch64-apple-ios` passes.
- `cargo check -p lumen-app --lib --no-default-features --target aarch64-linux-android` passes.

## Hiccups / what failed

- None in the checks above.
- Open question: the pointer speed. It was not tuned, and it may feel too fast or too slow on a phone whose scale is 3x. See Not verified.

## Not verified

- Touch on a real iPhone or Android phone against a Host. T4's iPhone live check covers it. It needs a person and a phone.
- How the pointer speed feels. The scale-dependent speed is left to tune after a live try.
