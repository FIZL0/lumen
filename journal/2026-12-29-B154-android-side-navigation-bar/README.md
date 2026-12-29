# B154: held sideways, Android's navigation bar covers the right of the Host's desktop

Result: fixed and checked on the Android 14 emulator with the Apollo test host. Held sideways, the desktop now ends
where the navigation bar starts, so the taskbar's clock is in view, whichever side the bar is on. Upright is unchanged.
A real Android phone is still not checked (T74a).

Date: 2026-12-29
Branch: task/B154

## Bug

On Android held sideways with three-button navigation, the navigation bar stands at the right of the window. It covers
the last 126 columns of the Host's desktop, so the Windows taskbar's clock is hidden. B148b's journal found it.

## Reproduction (before the fix)

Run on main's code at ae7f62f3, with both checks failing:

- Android 14 emulator, AVD hst34 (headless), x86_64 build, Apollo test host with its Virtual display. Turned sideways
  during a Stream, lumen asked for 2272x964, and the taskbar's clock is behind the navigation bar (top picture in
  before-after.jpg). Upright, lumen asked for 1080x2030 and the clock shows (left in upright-before-after.jpg).
- Unit test in `crates/lumen-app/src/shell/status_bar.rs`: it failed with "the navigation bar covers the taskbar's
  clock" (the picture went from x 122 to 2150; the navigation bar starts at 2146).

## Fix

- `ClearPart` (lumen-render) holds the clear columns and rows, where only rows were held before.
  `Placement::compute_clear` fits a picture into both.
- `status_bar::clear_part` counts the bars at the window's sides, and `uncovered::plan` asks a Follow window Stream for
  the clear part's width too.
- `Zoom::rect`, `Slide::rect` and the pointer in Trackpad mode (`shell/touch.rs`) stop at the clear columns, as B148a
  made them do for rows. Otherwise, zoomed in, the clock would go back under the navigation bar.
- On iPhone nothing changes: sideways the picture has the whole window, and upright there are no bars at the sides.

Decision: the free part's width is asked for and fitted in every position, not only sideways. Upright, the emulator
has no bars at the sides, so nothing changes there.

The insets at the sides also count a camera cutout. On the emulator Android keeps the window out of the cutout's columns,
so it adds nothing there. On a phone whose window runs under a side cutout, the picture now stays clear of it too.

## Checks after the fix (passing)

Same emulator and Host as before the fix:

- A Stream started while already sideways asked for 2146x964. The clock is in view, right beside the navigation bar
  (middle picture in before-after.jpg).
- Turned upright, lumen asked for 1080x2030, and the picture is as before the fix (right in upright-before-after.jpg).
- Turned the other way, the navigation bar is on the left. lumen asked for 2146x964 again, the picture starts beside the
  bar, and the clock is in view (bottom picture in before-after.jpg).
- By chance: Apollo resumed a 2272x964 desktop in an upright window. It showed whole, in the middle.

Unit tests: the status_bar.rs test above passes. New: `crates/lumen-render/tests/clear_columns.rs` (3 tests, zoomed in
and with the Soft keyboard up), one in `crates/lumen-app/tests/pointer_clear_rows.rs`, one in
`crates/lumen-app/tests/picture_above_toolbar.rs`.

## Where the check ran

The first before run was on this desktop. After that, the runner's memory guard (min_free_mem_gb, 4 GB) ended the
emulator five times and the linker once: windows-vm, the emulator and other projects' builds do not fit together. So the
emulator ran on the T490, with Apollo still on this desktop, published on its LAN address by APOLLO_HOST_BIND. The before
check was run again there, so both pictures are from the same setup. docs/mobile.md says how.

## Tried and failed

- `-memory 2048` for the emulator, and starting it before windows-vm: the memory guard ended it all the same.
- `adb shell monkey` turns auto-rotate back on, so the emulator stayed upright until the rotation was set after it.
- Installing the new build during a Stream left Apollo's old desktop running, and the next Stream resumed it at its old
  size. Restarting ApolloService ended it.

## Not verified

- A real Android phone. None was on USB, and T74a waits for one.
- Android versions other than 14, and gesture navigation (no bar at the side there; a unit test covers it).
- Zoomed in, or with the Soft keyboard up, sideways on the emulator. Unit tests cover both.

## Left in place

Nothing. The emulator, its files and `~/.android` (made by this run) are gone from the T490. The pairing lumen-b154 is
removed. Apollo's LAN ports are dropped again, and windows-vm is stopped with `scripts/apollo-host/down.sh`.
