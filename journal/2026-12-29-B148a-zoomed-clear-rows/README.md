# B148a: a zoomed-in desktop stays under the Android bars, upright

Result: fixed and checked on the Android 14 emulator, upright. A zoomed-in picture now stops at the clear rows, so
its top sits right below the status bar and its taskbar sits right above the Keyboard toolbar. With the Soft keyboard
up, the top is clear of the status bar as well. Four new tests failed before the fix and pass now. A real Android
phone is still not checked (T74a).

Date: 2026-12-29
Branch: task/B148a

## Bug

On Android, held upright, the window is 1080x2400. The clear rows run from 128 to 2158, between the status bar and
the docked Keyboard toolbar. A picture zoomed in was held to the window's whole edges. So its top rows stayed under
the status bar, and its bottom, the Host's taskbar, stayed under the Keyboard toolbar. The taskbar could not be
brought into view. With the Soft keyboard up, the top rows were hidden the same way. Its bottom was right already.

Known from B146's journal.

## Reproduction (before the fix)

Run on main's code at 33cb1605, with the checks failing:

- Tests: `crates/lumen-render/tests/clear_rows.rs`, two of its four ("the top row is at 0", expected 128).
  `crates/lumen-app/tests/pointer_clear_rows.rs`, both ("the pointer at 120 is under a bar"). The other two in
  `clear_rows.rs` (no jump while zooming; whole window clear) guard against regressions. They passed before too.
- Device: Android 14 emulator, AVD hst34 (headless, read-only, `-gpu swiftshader_indirect`). The build is x86_64 from
  main's code.
- Host: the Apollo test host, with a Virtual display. lumen asked for 1080x2030.
- Zoomed in about 3x. Dragged as far down as it goes, the first whole mark is "top + 48", so roughly the top 40 rows
  of the desktop were hidden. Dragged as far up as it goes, there is no taskbar. With the Soft keyboard up, the first
  whole mark is "top + 64". "top + 48" is cut. The top row of before-after.jpg shows this.

## Fix

- Placement has a new field, `clear`. It holds the rows that `Placement::compute_clear` was given. This also covers a
  picture that is clear already and so stays put, such as a wide desktop.
- `Zoom::rect` and `Slide::rect` hold the picture to those rows (`Placement::clear_rows`, `Slide::rows`).
- With nothing over the window (iPhone, desktop, sideways), `clear` is None and all is as before.
- Not named in the task's files, but needed: `crates/lumen-app/src/shell/touch.rs`. In Trackpad mode the picture pans
  when the pointer nears the edge of the shown part. That part counted the rows under the bars, so the pointer could
  go under them. It now uses the clear rows. `Slide::anchored` takes the fit too.
- The bars still lie over the picture while it is panned in the middle. Only its edges stop at the clear rows.
- With the Soft keyboard up, a picture smaller than the free part is centred between the status bar and the toolbar,
  not between the window's top edge and the toolbar.
- The old assertion in `placement.rs`, `a_picture_fitted_off_the_middle_zooms_without_a_jump`, expected the top at the
  window's edge at larger zooms. It now expects row 128.

## Checks after the fix (passing)

Same emulator, Host and gestures. The bottom row of before-after.jpg shows these:

- Zoomed in, "top + 0" is right below the status bar. The taskbar is whole, right above the Keyboard toolbar.
- Soft keyboard up and zoomed in, "top + 0" is right below the status bar. The taskbar is right above the toolbar.
  Pinched back to the fit, it still shows the taskbar.

All tests of lumen-render and lumen-app pass.

How it was made: `pinch.sh` in this folder sends two fingers by sendevent. It needs adb root. `marks.ps1` draws the
marks on the Host's desktop. It ran in the VM by a scheduled task in the logged-on session, started once the Stream
was up.

## Tried and failed

- The first Streams ran an old lumen 0.1.0 that is in the hst34 image. `adb install -r` failed with
  INSTALL_FAILED_UPDATE_INCOMPATIBLE (another signing key), and its output was cut off. Uninstall the old app first.
  Those pictures were not used.
- That old lumen's first Stream stayed on "Connecting" with no picture. It was not looked into, as it was the old build.
- A pinch whose fingers mostly move the same way is read as a two-finger scroll. Spread first, then drag.
- Right after ApolloService was restarted, a Pairing in progress failed. Paired again.

## Not verified

- A real Android phone. None was on USB, and T74a waits for one.
- Android versions other than 14.
- Gesture navigation.
- On the emulator, moving the pointer to the edges in Trackpad mode. The test Client had only Apollo's view and list
  permission. The unit tests in `pointer_clear_rows.rs` cover it.
- On the emulator, a wide 16:9 desktop, and a desktop of the full 1080x2400 zoomed in. The unit tests cover both.

## Left in place

- Nothing on the phone or the VM.
- The emulator is stopped (read-only). The marks script and its scheduled task are deleted.
- The pairings `lumen-b148a` are removed.
- windows-vm is stopped with `scripts/apollo-host/down.sh`. `up.sh` recreated the windows-vm container, because an
  earlier run had also published Apollo's ports on this desktop's LAN address. Those LAN ports are dropped now. The
  next task that needs them sets APOLLO_HOST_BIND again, as docs/test-host.md says.
