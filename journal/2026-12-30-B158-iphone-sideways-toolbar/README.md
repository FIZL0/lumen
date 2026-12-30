# B158: an iPhone held sideways fits the desktop above the Keyboard toolbar

Result: fix written. The Simulator check is still to do. The unit test passes; the apps have not been run.

Date: 2026-12-30
Branch: task/B158

## Bug

On an iPhone held sideways with the Soft keyboard hidden, the docked Keyboard toolbar lay over the bottom of the Host's
picture. The Windows taskbar, at the bottom of the desktop, could not be seen.

R77 found it (journal/2026-12-30-R77-app-use/iphone-sideways-toolbar.jpg).

Cause: `status_bar::clear_part` returned None sideways on iOS, which means the whole window. B153 was asked to leave
sideways unchanged, so nothing fitted the picture above the toolbar there.

## Reproduction (before the fix)

to do: run the before app

The before app is target/b158/before/Lumen.app, built from main's code at 29111bc8.

## Fix

- `status_bar::clear_part` sideways on iOS now ends at the top of the docked Keyboard toolbar, as on Android.
- Its width stays the window's whole width, beside the Dynamic Island too. R31 settled that the sideways picture runs
  edge to edge, and this task only asks about the toolbar.
- The constant `FITS_SIDEWAYS` is renamed `CLEAR_OF_SIDES`. It is true on Android only: there the clear part is also
  kept clear of the navigation bar at the side.
- lumen's existing code (`uncovered::plan`) then asks the Host for a desktop of that size when Follow window is set.
- The iPad shares this code, so held sideways it gets the same fit. It has not been looked at.

Unit test: `on_an_iphone_the_desktop_is_clear_of_the_bars_upright_and_of_the_toolbar_sideways` in
`crates/lumen-app/src/shell/status_bar.rs`.

## Checks after the fix

Unit test only so far. It passes with the fix: sideways 2622x1206 with a 21 pt home indicator gives clear rows 0 to
1011. The unit test was not run on main's code.

The fix app is target/b158/after/Lumen.app.

## Tried and failed

- The Simulator was held by another project's task (veil-F19), so the session could not run either app at first.

## Not verified

- The Simulator, before and after the fix, until the apps are run.
- A real iPhone.
- iPad: held sideways, it gets the same fit. Not looked at.
