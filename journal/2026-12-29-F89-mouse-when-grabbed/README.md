# F89 mouse when grabbed

## Problem

Input grab always locked the cursor and sent relative moves, so a person wanting Super and Alt+Tab on the Host lost
the normal pointer.

## Split

- F89 is the setting, the behaviour and the test.
- F89a updates `scripts/desktop-check.sh`. Until F89a lands, that script's Wayland and Xvfb relative-move
  expectations fail, because the default is now Absolute.

## Change

- New setting `settings.grab_mouse` in `lumen.toml`: `absolute` (the default) or `relative`. It is the enum
  `MouseChoice` in `more_settings.rs`.
- New module `crates/lumen-app/src/grab_mouse.rs`, with `GrabMouse`: whether grab is on, whether the pointer is
  locked, and which moves go to the Host. It replaces the app's `grabbed` flag.
- `set_grab` locks the cursor and starts raw X11 motion only when the pointer is locked.
- The local cursor hides everywhere only when locked. Otherwise it hides only over the picture, as with no grab.
- New row "Mouse when grabbed" on both Settings screens (not on phones, which have no Input grab), with a note in the
  desktop pane.
- The choice is read when the grab goes on.
- An existing `lumen.toml` without the setting gets Absolute, so people using Input grab today see the change.

## Decision

- No Key combo to switch the mouse live during a Stream. `docs/features.md` section 13 mentions a live toggle, but
  the task's Build asks only for the setting.

## Checked

- `cargo test -p lumen-app` passes, with 5 new tests in `tests/grab_mouse.rs`.
- Pictures of both Settings screens (`desktop_pictures`, `settings_pictures`, light looked at): the rows fit, at 390
  points wide too.
- Live on Wayland, with a throwaway script (not in the repo) that sources `scripts/desktop-check/session.sh`: headless
  sway with its own Super+T and Alt+Tab shortcuts, Test host with debug log on port 64989, Input grab Always, virtual
  pointer moved 6 steps and clicked.
  - Default: the Host logged 6 absolute moves (last at 1000,510 from a start at 960,540, i.e. 40 right and 30 up),
    0 relative, 1 click. Super, T, Alt and Tab reached the Host, and sway acted on neither shortcut.
  - Relative: 6 relative moves, 0 absolute, same keys.

## Tried and failed

- None.

## Not verified

- X11 live (the Xvfb part comes with F89a).
- Windows and macOS live (no platform code changed).
- The pointer actually leaving the window for a second window or screen while grabbed (the headless sway had one
  window over one screen).
