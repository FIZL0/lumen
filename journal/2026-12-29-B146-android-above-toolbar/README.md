# B146: the Android Keyboard toolbar covers the bottom of a tall desktop, held upright

Result: fixed and checked on the Android 14 emulator, upright. A Portrait Stream that would ask for a desktop as tall
as the whole window now asks for the free part of the window, between the status bar and the docked Keyboard toolbar.
The taskbar shows, and the navigation bar no longer covers it. A real Android phone is still not checked (T74a).

Date: 2026-12-29
Branch: task/B146 (done after B147, on the same branch)

## Bug

On Android, held upright, a Host desktop as tall as the screen had its bottom under the docked Keyboard toolbar and
the navigation bar. The Host's Windows taskbar sits at the bottom of the desktop, so it could not be seen.

R72 found it. Its check was about the same screen, with an Apollo Virtual display of 1080x2400.

## Reproduction (before the fix)

Run on main's code at df98cff1, with the check failing:

- Build: `scripts/build-android.sh` with `ABIS=x86_64`.
- Device: Android 14 emulator, AVD hst34 (1080x2400, headless, read-only).
- Host: the Apollo test host, with Portrait set to Follow device. The phone is held upright. lumen asked for
  1080x2400, and the Host's taskbar is not to be seen: the docked Keyboard toolbar and the navigation bar are over
  it (left picture in before-after.jpg).

## Fix

- `uncovered::plan` in `crates/lumen-app/src/uncovered.rs` (new) makes a Portrait Stream that would ask for a desktop
  of the whole window's size ask for the size of the free part instead: between the status bar and the docked
  Keyboard toolbar. It is called when a Stream is set up, and when it follows a turn or a resize (`stream.rs` and
  `portrait_mode.rs`).
- `status_bar::clear_rows` now counts the Keyboard toolbar's row (44 points) and the navigation bar too. So any
  other picture that would reach under them is fitted above the toolbar, by B147's `Placement::compute_clear`.
- Both were options in the task. Asking gives a sharp 1:1 picture. Fitting covers the cases where the Host's
  desktop keeps its size.

Decisions:

- Only when Resolution is Follow window. A size the person chose is still asked for, and is scaled to fit.
- Sunshine is asked for the same size as before.
- Android only. iPhone is R75.
- Sideways is as before.
- The Keyboard toolbar stays docked (F74). The size does not change when the Soft keyboard or the More keys open.

## Checks after the fix (passing)

Same emulator and Host as before the fix:

- Upright, lumen asked for 1080x2030. The first mark, "top + 0 px", is right below the status bar, and the whole
  taskbar is right above the Keyboard toolbar (right picture in before-after.jpg).
- Turned sideways, the Stream is 2272x1080 as before (after-sideways.jpg). Turned back upright, it is 1080x2030 again.
- Soft keyboard up, the picture slides up as before (right picture in after-fixed-tall-wide-keyboard.jpg), and
  comes back down when the Soft keyboard is hidden.
- Resolution fixed at 1080x2400: the whole desktop is shown, scaled, with the taskbar in view (left picture in
  after-fixed-tall-wide-keyboard.jpg).
- A 1920x1080 desktop upright, with Portrait off, is in the middle of the screen as before (middle picture in
  after-fixed-tall-wide-keyboard.jpg).
- Touch mode Direct touch: a tap on the Host's Start button opened the Start menu, so touches land right with the
  picture moved. No picture was kept for this check, since it showed file names.

Unit tests:

- `crates/lumen-app/tests/picture_above_toolbar.rs` (4 tests).
- The test in `status_bar.rs` now checks that the rows end at the Keyboard toolbar.

## Tried and failed

Nothing in the fix. (The marks script's trouble is in B147's journal.)

## Not verified

- A real Android phone. None was on USB, and T74a waits for one.
- Android versions other than 14.
- Gesture navigation, whose bar is lower than the three-button navigation bar.
- Portrait Always with Sunshine on the emulator. Only the unit test covers it.
- An app that keeps its Virtual display's old size. The fixed 1080x2400 case shows the same fit.

## Known and left

- Zoomed in upright, or with the Soft keyboard up, the picture's edges can still be under the bars (filed B148a).
- Held sideways, the Keyboard toolbar still covers the taskbar (filed B148b).

## Left in place

Nothing. The emulator is stopped (read-only). The marks script and its scheduled task are deleted from the VM. The
pairing lumen-b146 is removed. The windows-vm is stopped with `scripts/apollo-host/down.sh`.
