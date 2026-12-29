# B147: the Android status bar covers the top of a tall desktop, held upright

Result: fixed and checked on the Android 14 emulator, upright. A Host desktop as tall as the screen now starts below
the status bar. Its bottom is still under the Keyboard toolbar: that is B146, next on this branch. Sideways the bar
stays hidden as before. A real Android phone is still not checked (T74a).

Date: 2026-12-29
Branch: task/B146 (B147 is combined with B146)

## Bug

On Android, held upright, a Host desktop as tall as the screen started under the status bar. Android's status bar
lies over lumen's edge-to-edge window, and the picture was placed at the window's top edge. On the emulator the top
128 px of the desktop were hidden.

R72 found it. Its check was about the same screen, with an Apollo Virtual display of 1080x2400.

## Reproduction (before the fix)

Run on main's code at df98cff1, with the check failing:

- Build: `scripts/build-android.sh` with `ABIS=x86_64`.
- Device: Android 14 emulator, AVD hst34 (1080x2400, headless, read-only). The status bar is 128 px tall, with a
  camera cutout.
- Host: the Apollo test host, with Portrait set to Follow device. The phone is held upright. lumen asked for
  1080x2400.
- Marks drawn on the Host's desktop (a red strip with a label every 32 px, from a throwaway script). The first label
  reads "top + 128 px". The top 128 px are hidden (left picture in before-after-wide.jpg).

## Fix

- `Placement::compute_clear` in `crates/lumen-render/src/placement.rs` fits a picture that would reach under something
  into the clear rows of the window. A picture that is clear already stays where it is. `Presenter::clear` holds
  these rows.
- `crates/lumen-app/src/uncovered.rs` (new) works out the clear rows for an upright window. `status_bar::clear_rows`
  gives it the top inset (status bar and cutout). It is Android only. `draw.rs` sets it every frame.
- `Zoom::rect` keeps a zoomed picture inside the window, so zooming from the new place does not jump.

## Why the bar is not hidden

R72 pointed at the status bar. With a camera cutout, Android keeps the window out of the cutout's strip while the
bar is hidden. Seen sideways, where the bar is hidden, lumen's window is 2272 px wide, not 2400. So upright nothing
would be gained. The window would change size in mid-Stream, and Apollo would have to make its Virtual display
again. The clock and battery stay visible.

Hiding the bar upright was not tried itself. This is concluded from the sideways window.

## Checks after the fix (passing)

Same emulator and Host as before the fix:

- Upright, the first label is "top + 0 px", right below the status bar (middle picture in before-after-wide.jpg).
  The desktop is still 1080x2400, so it is scaled to 1022x2272, with narrow black bars at the sides. Its bottom is
  still under the Keyboard toolbar: that is B146.
- Sideways, the bar is hidden. The first label is "top + 0 px" at the top edge, and the Stream is 2272x1080
  (after-sideways.jpg).
- Turned back upright, it is right again.
- A 1920x1080 desktop upright (Resolution 1920x1080, Portrait off) is in the middle of the screen (right picture in
  before-after-wide.jpg). In the unit test it sits at y 896.

Unit tests:

- `upright_the_bar_stays_and_a_tall_desktop_starts_below_it` in `status_bar.rs`.
- Two tests in `placement.rs`.
- All unit tests of lumen-render and lumen-app pass.

After these pictures the Android-only test moved from `clear_rows` to `draw.rs`, so that the unit test calls
`clear_rows` itself. B146's build, checked on the same emulator, has that change.

## Tried and failed

- The first marks went to the VM's own primary display, not to Apollo's Virtual display, which is a second display.
- The first 16:9 try resumed the app that was still running, with a tall Virtual display. Apollo's service was
  restarted to get a new one.

## Not verified

- A real Android phone. None was on USB, and T74a waits for one.
- Android versions other than 14.
- A phone without a cutout.
- Zoomed in, or with the Soft keyboard up, the picture may still go under the status bar, as before.
- iPhone. R75 is the task for it.

## Left in place

Nothing beyond what B146's journal says. B146 goes on with the same emulator and VM.
