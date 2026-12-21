# B43: a tall window keeps the Host's desktop upright

Fixed. Under Follow device, a tall or half-width desktop window on a Host that cannot turn its display (Strategy::RotateLocally, e.g. Sunshine) now shows the wide desktop upright, with black bars, instead of turned 90 degrees.

## Cause

`PortraitChoice::shown_orientation` in `crates/lumen-app/src/portrait.rs` kept the desktop upright only when `phone` was true. The `phone` condition is gone. The argument stays as `_phone`, unused, because removing it changes callers in other files (follow-up C6).

## Reproduced

Yes, on main before the fix. With main's code the new test `follow_device_in_a_tall_desktop_window_shows_a_wide_host_upright` (`tests/portrait.rs`) FAILED: `(960, 1080) Fixed { width: 1920, height: 1080 } left: Cw90 right: None`.

The real-app before picture is R55's: `../2026-12-21-R55-app-use-verdicts/half-window-sideways.png` (lumen at 54f9637; not captured again here).

## After

- That test passes. It covers 960x1080 and 1080x1920 windows, fixed and Follow window sizes.
- Unchanged cases: Always still turns the picture, and a Host that can make a tall display is still asked for one.
- All lumen-app tests pass (`cargo test --locked -p lumen-app`).
- One old assertion was replaced: the B25 test said a computer's tall window on Follow device still turns the picture, which is exactly this bug.

## Live check

Real app, release build, headless sway, Sunshine Test host via `scripts/app-user.sh`, with foot beside lumen.

- Fresh connect in a 960x1080 window: upright (`half-window-upright.png`).
- Narrowed to 560 px wide mid-Stream: upright.
- Portrait Key combo (Ctrl+Alt+Shift+R) turns the picture a quarter; pressing it again goes back upright (`tall-window-and-portrait-combo.png`: left to right, narrowed, combo, combo again).

## Consequence

In a tall desktop window on such a Host, the Portrait Key combo now goes to Always (picture turned) rather than Off, as phones do since B30, because Off would look the same.

## Seen, not changed

At 560 px wide there are small bars at the sides as well as above and below. Likely reason (from the numbers, not traced): with Follow window, lumen asks for the window's size with sides swapped (1080x560), which is wider than the Host's 16:9, so the Host adds its own bars. Phones go through the same code. Not changed here (follow-up B68).

## Other

- `cargo fmt --check` reports differences in other files, none in the two files changed; left alone.

## Not verified

- An Apollo Host, live (offline test only).
- macOS and Windows windows.
- Phones, live (their case is covered by the unchanged offline tests).

## Pictures

- `half-window-upright.png`: a 960x1080 window after a fresh connect, the desktop upright.
- `tall-window-and-portrait-combo.png`: left to right, narrowed to 560 px, the Portrait Key combo, the combo again.
