# B68: a Sunshine Host's desktop fills the width of a narrow window

Fixed. With Resolution at Follow window, a narrow tall window on a Host that cannot turn its display (Strategy::RotateLocally, e.g. Sunshine) no longer gets a desktop that fills only part of the width. The size asked for is now no wider than 16:9, so the Host's desktop fills the width of the window.

## Cause

With Resolution at Follow window, `PortraitChoice::plan` in `crates/lumen-app/src/portrait.rs` swapped the window's sides. A 560x1080 window asked for 1080x560 (1.93:1). Sunshine fits its 16:9 screen in the size asked for and pads the rest with black (`ref/sunshine/src/video.cpp:354`), so it added side bars.

## Reproduced

Yes, on main (e0fab96) before the fix. The new test `a_wide_host_fills_the_width_of_a_narrow_window` (`crates/lumen-app/tests/portrait.rs`) FAILED on main's code: `(1920, 1080) in (560, 1080): 516.2139917695473 wide, asked for (1080, 560)`.

Live, on the same code, with `scripts/app-user.sh`: Test host 1920x1080, window made 560x1080 with swaymsg. (`window tall` is 608x1080, which is nearly 16:9 already and does not show the bug.) The desktop measured 516x290 at x=22 (ImageMagick trim of the screenshot).

## Fix

When the Stream follows a tall window and the Host cannot turn its display (Strategy::RotateLocally), the size asked for an upright picture is no wider than 16:9: same width, taller, height rounded up to even. Examples: 1080x608 for a 560x1080 window, 2556x1438 for an iPhone 15 Pro upright (1179x2556).

Why 16:9: serverinfo as lumen reads it does not give the shape of the Host's screen. A turned picture (Portrait at Always) keeps the swapped window size, which shows 1:1. A first version gave it the 16:9 size too, so that the Portrait Key combo needed no new Stream; the review found that this scales the turned picture for nothing, so it was taken back.

## After

- That test passes.
- Live, same script: the desktop measures 560x315 at x=0, and the log says `width=1080 height=608`.
- Portrait Key combo turns the picture (560x995, as before the fix) and back (560x315).
- Unchanged, covered by test `only_a_narrow_window_that_the_stream_follows_gets_a_taller_size`: a 960x1080 window (1080x960, already fills the width), wide windows, fixed resolutions, and Hosts that make a tall display.

Checks: `cargo test --locked -p lumen-app --test portrait --test settings_portrait --test phone_layout` all pass.

## Consequences

1. A Host screen narrower than 16:9 (16:10, 4:3) still has side bars, smaller than before.
2. With Follow window, turning a phone between upright and sideways now sets up a new Stream on such a Host, because the two sizes differ. Before, both were 2556x1179 and only the picture turned. From the code, not timed on a phone.
3. In such a window the Portrait Key combo now sets up a new Stream too, for the same reason: 0.2 s and 0.8 s in the live log, on this machine's own Test host.

## Not verified

- A real phone. The same function is tested offline with the iPhone's size, but the look, and how long the new Stream on a turn takes, were not checked.
- Hosts with a screen other than 16:9, live (3440x1440 only in the offline test).
- macOS and Windows windows.

## Pictures

- `before-after-combo.png`: left to right, before, after, after with the Portrait Key combo.
