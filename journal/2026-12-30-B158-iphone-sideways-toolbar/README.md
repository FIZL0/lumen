# B158: an iPhone held sideways fits the desktop above the Keyboard toolbar

Result: fixed, and checked in the iPhone 18 Pro Simulator (iOS 27.2) on 2026-12-30. The check fails on main's code and passes with the fix. A real iPhone is not checked.

Date: 2026-12-30
Branch: task/B158

## Bug

On an iPhone held sideways with the Soft keyboard hidden, the docked Keyboard toolbar lay over the bottom of the Host's
picture. The Windows taskbar, at the bottom of the desktop, could not be seen.

R77 found it (journal/2026-12-30-R77-app-use/iphone-sideways-toolbar.jpg).

Cause: `status_bar::clear_part` returned None sideways on iOS, which means the whole window. B153 was asked to leave
sideways unchanged, so nothing fitted the picture above the toolbar there.

## Reproduction (before the fix)

Built from main's code at 29111bc8. Simulator: iPhone 18 Pro, 2622x1206 sideways, Soft keyboard hidden, against the
Test host on port 28989 with a 1920x1080 desktop. A red xterm marked "BOTTOM OF THE HOST DESKTOP" was placed along the
desktop's bottom edge.

The check fails. The desktop's last row is 1205, the screen's last row, and the Keyboard toolbar lies across the
picture (about rows 975 to 1104), with the desktop going on behind and below it. Picture: before-after.jpg, top half.

## Fix

- `status_bar::clear_part` sideways on iOS now ends at the top of the docked Keyboard toolbar, as on Android.
- Its width stays the window's whole width, beside the Dynamic Island too, as before: this task only asks about the
  toolbar.
- R31 had kept the sideways picture edge to edge at the bottom, over the home indicator. This task overrides that while
  the toolbar is docked there.
- The constant `FITS_SIDEWAYS` is renamed `CLEAR_OF_SIDES`. It is true on Android only: there the clear part is also
  kept clear of the navigation bar at the side.
- lumen's existing code (`uncovered::plan`) then asks the Host for a desktop of that size when Follow window is set.
- The iPad shares this code, so held sideways it gets the same fit. It has not been looked at.

Unit test: `on_an_iphone_the_desktop_is_clear_of_the_bars_upright_and_of_the_toolbar_sideways` in
`crates/lumen-app/src/shell/status_bar.rs`. It passes with the fix: sideways 2622x1206 with a 21 pt home indicator gives
clear rows 0 to 1011. The unit test was not run on main's code.

## Checks after the fix

Simulator, same device and Test host, with the fix: the check passes. The desktop's last row is 971 and the Keyboard
toolbar starts at 972. The bottom marker is whole, right above the toolbar. The desktop is smaller for it: about 1730 px
wide, was about 2144. Picture: before-after.jpg, bottom half.

- Turned upright and sideways again: same result. Upright, the wide desktop is in the middle, as before.
- Soft keyboard up, sideways: the picture slides up above the toolbar (after-soft-keyboard.jpg). The Dynamic Island over
  Esc there is the known Simulator quirk in docs/iphone.md, as is the clock drawn over the picture. The Simulator keeps
  the upright safe area when turned (34 pt at the bottom). On a real iPhone (21 pt) the clear rows are a little taller.

## Tried and failed

- The Simulator was held by another project's task (veil-F19), so the session could not run either app at first.
- The first boot of the new Simulator device timed out after 5 min. `shutdown`, then `boot`, fixed it.

## Not verified

- A real iPhone (filed as T206).
- iPad: held sideways, it gets the same fit. Not looked at.
- A Host with a Virtual display, sideways: the desktop comes in the size asked for. The size asked for was not read;
  the Test host keeps 1920x1080.
- Where a direct touch lands (a tap clicked at the pointer, in Trackpad mode).

## Left in place

Nothing. The Simulator device was deleted, the lock released, and the Test host removed.
