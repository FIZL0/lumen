# F49: Touch modes: Direct touch and Touch passthrough

## Why

On a phone, the only touch behaviour was Trackpad mode. The Touch setting under More now offers two more **Touch mode** choices, Direct touch and Touch passthrough, so a person can tap the picture where they mean it, or send touches to the Host as touches.

## What I did

- New `crates/lumen-input/src/touch_modes.rs` with two recognisers:
  - `DirectTouch` (Direct touch). On the first finger down the pointer jumps to the finger, as a new `TrackpadOutput::PointerAt` in window pixels. A tap left-clicks there, even a slow still touch under the long press. A second tap within 250 ms of the last lift and 60 px clicks on the first tap's spot (double click). Moving past 30 px of slop holds the left button and drags. A long press of 650 ms within the slop right-clicks once, on the tick, or on lift when no tick came. Two fingers scroll. Two- and three-finger taps and three-finger swipes use the gesture map as in Trackpad mode. The timings are Artemis's `AbsoluteTouchContext` timings, kept in `DirectConfig`, per `docs/features.md` section 4.
  - `TouchPassthrough` (Touch passthrough). Each finger gets a small pointer id for the Host, the smallest one free. It sends down, move, up and cancel, and reads no gestures. When the Stream loses focus, it sends one cancel-all touch packet if any finger was down.
- `crates/lumen-input/src/touch.rs`: the helpers `push_gesture` and `three_finger_gesture` moved out of Trackpad. Trackpad's behaviour is unchanged and its tests pass.
- `crates/lumen-app/src/shell/touch.rs`: `TouchTrackpad` now holds the recogniser for the chosen mode (`TouchTrackpad::for_choice`) and a `StreamView`, which gives where the picture sits in the window and its rotation. `PointerAt` becomes an absolute mouse-position packet to the Host. Passthrough touches become touch packets normalised over the picture. A point on the black bars goes to the picture's edge. A finger that comes down before the picture is known is dropped whole, from its start to its lift, so no click or touch lands on a spot nobody chose (a spec review fix; the first version still sent the clicks). A second review fix: in Direct touch, the finger left over from a two-finger touch no longer starts a drag that the Host never saw released. The left-edge swipe for the edge menu works in every mode.
- `crates/lumen-app/src/shell/mod.rs`: the Stream builds its touch handling from `Settings::touch`, and sets the view before each touch and each tick (three small edits).
- Settings under More: the Touch row's Direct touch and Touch passthrough choices are no longer greyed out.
- Tests:
  - `crates/lumen-input/tests/touch_modes.rs`, 15 tests: each mode's output from synthetic touch events.
  - `crates/lumen-app/tests/touch_modes.rs`, 9 tests: the Host packets, the bars clamp, a rotated picture, no view, and release.
- `cargo test` for lumen-input and the lumen-app touch tests passes. Clippy is clean.

## Tried and failed

- `cargo fmt` on the two crates reformatted six files this task does not touch. I restored them, so only the task's files carry formatting changes.

## Not verified

- Touch on a real phone (Android or iPhone) against a real Host in each mode. The test iPhone is here, but the only Host is the `windows-vm` Apollo container, which agents must not start. The logic is covered by the unit tests only.
- Touch passthrough with a Host that lacks pen/touch support (the RTSP feature flag `pen_touch`). The app does not read that flag yet, so with such a Host the touches are ignored by the Host and nothing falls back to Trackpad mode. Filed as F53 (fall back to Direct touch).
- winit gives the app no pressure or contact size. Touch packets send 0 (unknown), which the Host accepts as unknown.
- Desktop touch screens are still left alone. Touch modes apply on phones only, as before.
