# B154: held sideways, Android's navigation bar covers the right of the Host's desktop

Result: IN PROGRESS. The fix is written and its unit tests pass; the emulator check after the fix is still to run.

Date: 2026-12-29
Branch: task/B154

## Bug

On Android held sideways with three-button navigation, the navigation bar stands at the right of the window. It covers
the last 126 columns of the Host's desktop, so the Windows taskbar's clock is hidden. B148b's journal found it.

## Reproduction (before the fix)

Run on main's code at ae7f62f3, with both checks failing:

- Android 14 emulator, AVD hst34 (headless, read-only), x86_64 build, Apollo test host with its Virtual display.
  Turned sideways during a Stream, lumen asked for 2272x964, and the taskbar's clock is behind the navigation bar
  (before-sideways.jpg). Upright, the clock shows (before-upright.jpg).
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

## Tried and failed

- With windows-vm and the emulator both up, this desktop has too little free memory. The emulator was ended four times.
  Once the linker was ended too, during `cargo test`.
