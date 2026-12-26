# C11: spots that ask the build in the Phone layout (2026-12-25)

## Goal

Find the spots that asked the build, not `shell::phone_layout()`, whether it is a phone, so the UI lab's Phone layout
acts as a phone where the Phone layout is meant to.

## Changed

- `crates/lumen-app/src/shell/stream.rs`: the first-Stream Prefix hint now asks `phone_layout()`, through a new
  `take_hint` function. A unit test in stream.rs checks that the Phone layout neither shows the hint nor uses it up.
  `cargo test -p lumen-app --lib phone_layout_neither` passed.

After the spec review:

- `shell/draw.rs` also asks `phone_layout()` before drawing the hint, so switching to the Phone layout while the hint is
  up hides it.
- `shell/stream.rs` and `shell/portrait_mode.rs`: the Stream takes the window's shape in the Phone layout too, not only
  on phone builds (`portrait_mode::follows_device`). `portrait_mode.rs` was not on the task's file list.

## Looked at and left

These are OS behaviour, so they stay on the build:

- `shell/phone_keys.rs` `take_soft_keyboard`: reads the platform soft keyboard (follow height, visibility reports,
  height changes). Nothing reports these on a desktop.
- `shell/draw.rs` system theme on phones: the lab's cfg arms are compile gates. The toolbar and the Edge menu already
  ask `phone_layout()`.
- `shell/window_open.rs`: the first window size (the lab's `apply_layout` sizes the window afterwards anyway), the
  soft keyboard setup and waker, and Android suspend.
- Keep awake: the task says it stays on the build.
- The More keys row named by the task lives in mobile_keys and overlay. The panel already leaves out Input grab and
  Fullscreen for every layout and asks the build nowhere. `phone_keys.rs` has no layout check to switch.

## Check

`phone-stream.png` in this folder is `lumen --lab` in a headless sway, in the Phone layout, about 5 s after start. That
is inside the hint's 8 s window, so it shows no hint and the keyboard toolbar. The lab app config still had
`prefix_hint_shown = false`.

To reach that state without clicking, a temporary local change made `run_lab` connect to a Fake Host seeded as paired
by a throwaway test. Both were removed, not committed.

## Not verified

- Phone builds on a device. On phones `phone_layout()` is true by build, so behaviour there is unchanged. Not
  cross-compiled in this task.
