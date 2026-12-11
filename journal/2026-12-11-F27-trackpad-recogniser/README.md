# F27 touch-as-trackpad recogniser

Task F27 was a touch-as-trackpad recogniser in `lumen-input`.

## What was added

- `crates/lumen-input/src/touch.rs`: `Trackpad` (config `TrackpadConfig`), with input `TouchEvent` and `TouchPhase`
  mirroring winit's Touch, and output `TrackpadOutput`: `MouseMove { dx, dy }` (i32), `ButtonDown`/`ButtonUp`,
  `Scroll { dx, dy }` (f64 pixels), and `Action`.
- `crates/lumen-input/src/lib.rs` exports the new types.

## Behaviour

- One finger moving: relative pointer move, scaled by sensitivity (default 1.5), with the sub-pixel remainder kept.
- Quick tap (250 ms or less, under 12 px of slop): left click.
- One finger held still for 500 ms: left button down (drag), released on lift.
- A long press lifted without any tick in between still clicks (down and up).
- Two fingers moving: scroll by centroid movement. Positive dy means the fingers moved down. The caller picks the
  natural direction and the wheel scale.
- A second finger landing during a pointer move switches to scroll.
- Two-finger tap and three-finger tap or swipe (swipe of 80 px or more, dominant axis) go through the existing
  `GestureMap`. Defaults: right click, middle click, stats, paste as typing, next display.
- `Cancelled` releases a held drag and never clicks.

## Decisions

- The caller passes timestamps in ms and calls `tick(now)` for long press, so the recogniser is pure and testable.
- Positions are in physical pixels and thresholds are in pixels. DPI scaling of the slop is left to the app.
- Single tap and long-press drag are fixed in the recogniser, not in the `GestureMap`, because the map has no
  one-finger gestures.

## What failed

- The test module glob-imported `TrackpadOutput::*`, which clashed with the `Action` enum. Fixed by importing
  the variants by name.
- `cargo fmt -p lumen-input` reformatted other files in the crate. Those were restored, so only `touch.rs` and
  `lib.rs` change.

## Spec review

The review found two bugs, both now fixed and covered by tests:

- If a finger was held still past the long press and its first move went past the slop with no `tick` in
  between, it became a pointer move instead of a drag. The long press is now checked before the slop.
- Cancelling an extra finger during a drag released the button. Now only the dragging finger ends the drag.

## Checks

- `cargo test -p lumen-input`: 18 new unit tests with synthetic touch sequences, all pass.
- `cargo clippy -p lumen-input --all-targets`: clean.

## Not verified

- Real touch input on a phone, tablet or touch screen.
- The recogniser is not yet wired to winit's `WindowEvent::Touch` in lumen-app. That is the Android/iOS app
  work, so the thresholds are untuned defaults.
