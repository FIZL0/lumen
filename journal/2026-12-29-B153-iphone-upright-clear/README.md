# B153: an upright iPhone's picture is fitted between the status bar and the Keyboard toolbar

Result: fixed and checked on the iOS 27.2 Simulator (iPhone 18 Pro), upright. A desktop as tall as the screen is now
fitted between the status bar and the docked Keyboard toolbar, so nothing lies over it. A real iPhone is not checked
yet.

Date: 2026-12-29
Branch: task/B153

## Bug

On an iPhone held upright with Portrait mode on, a Host desktop as tall as the screen had the status bar and Dynamic
Island laid over the top of the Host's picture. The docked Keyboard toolbar covered a 132 px band near its bottom (44
points at 3x). The Windows taskbar, below the toolbar, could still be seen.

R75 found it. The Android fix (B146, B147) does not handle iOS.

## Reproduction (before the fix)

Run on main's code at a840bde7, with the check failing:

- Device: the iOS 27.2 Simulator, its own device lumen-b153 (iPhone 18 Pro, 1206x2622).
- Host: the Apollo test host, with its Virtual display. The phone is held upright with Portrait mode on, and lumen asks
  for a desktop as tall as the screen.
- Marks: red marks with a label every 16 px over the desktop's top 96 px, from
  journal/2026-12-29-B148a-zoomed-clear-rows/marks.ps1, run in the VM as a scheduled task. The marks start at the
  screen's top edge, under the clock and the Dynamic Island. The desktop goes on behind the Keyboard toolbar, with the
  taskbar below it (left in before-after.jpg).

## Fix

- `draw.rs` sets `presenter.clear` on iOS too, as on Android.
- `status_bar::clear_rows` is given the drawing surface's size (`win.gpu.size()`), because winit's inner size on iOS is
  the safe area's.
- `clear_rows` takes a new argument, `fits_sideways`. `FITS_SIDEWAYS` is true on Android only, so an iPhone held
  sideways keeps the whole window, as the task asks.
- B146's code then asks the Host for the smaller desktop, and fits the picture above the Keyboard toolbar.
- The doc comments are updated.
- The size passed on Android is now the surface's too. B148b's last emulator check ran this code, so that is checked
  there.

Unit test: `on_an_iphone_the_desktop_is_clear_of_the_bars_upright_only` in `crates/lumen-app/src/shell/status_bar.rs`.

## Checks after the fix (passing)

Same Simulator device and Host:

- Upright, the desktop fills rows 186 to 2387 (measured on the screenshot). "top + 0" is right below the status bar
  (after-top-rows.jpg). The taskbar is right above the Keyboard toolbar, which starts at row 2388 (the after picture in
  before-after.jpg). Black behind the status bar and below the toolbar.
- Sideways is the same as before (sideways-before-after.jpg, before on top and after below). The clock there is drawn
  by the Simulator both times.
- An older wide Virtual display, resumed upright, is in the middle, clear of both bars.
- Turned from sideways to upright, the new size is asked for.
- Soft keyboard up, the picture slides up as before (after-soft-keyboard.jpg).

## Tried and failed

- `x86sim launch --console` right after install, under load, came up late (over 60 s). The Simulator then stood still,
  black with its clock stopped. `shutdown` and `boot` fixed it.
- The Soft keyboard did not show until `x86sim keyboard hardware disconnect`.
- The Simulator was held by another project's task at first, so the session waited.

## Not verified

- A real iPhone.
- iPhones with a notch, or without a Dynamic Island.
- iPad: upright, it gets the same fit. Not looked at.
- Touch positions with the picture moved, on iOS. B146 checked them on Android, with the same code.
- The size asked for was read from the picture, not from a log.

## Left in place

Nothing. The Simulator device is deleted and its lock released. The marks script and its scheduled task are deleted from
the VM. The pairing is removed, and windows-vm is stopped.
