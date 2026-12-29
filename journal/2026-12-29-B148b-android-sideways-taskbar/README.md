# B148b: the Android Keyboard toolbar covers the Host's taskbar, held sideways

Result: fixed and checked on the Android 14 emulator, sideways. A desktop as tall as the window is now fitted between
the top edge and the docked Keyboard toolbar, so the Host's Windows taskbar is in view. A real Android phone is still
not checked (T74a).

Date: 2026-12-29
Branch: task/B148b (the work was done on B153's branch, waiting/B153, and brought here to land by itself)

## Bug

On Android, held sideways, a Host desktop as tall as the window had its bottom under the docked Keyboard toolbar (44
points, 116 px on the emulator). The Host's Windows taskbar sits at the bottom of the desktop, so it could not be seen.

B146's journal found it, and noted that it was left for this follow-up.

## Reproduction (before the fix)

Run on main's code at a840bde7, with the check failing:

- Build: `scripts/build-android.sh` with `ABIS=x86_64`.
- Device: Android 14 emulator, AVD hst34 (headless, read-only).
- Host: the Apollo test host, with its Virtual display. The phone is turned sideways mid-Stream. lumen asked for
  2272x1080, and no taskbar is to be seen: the Keyboard toolbar covers the bottom of the desktop (top picture in
  before-after.jpg).

## Fix

- `uncovered::rows` in `crates/lumen-app/src/uncovered.rs` no longer refuses a sideways window.
- `status_bar::clear_rows` in `crates/lumen-app/src/shell/status_bar.rs` gives the rows from the top edge to the Keyboard
  toolbar when sideways. The top is always 0 sideways, because a Stream hides the status bar there, but the Host list
  still shows the status bar when the Stream's size is picked.
- Asking and fitting work as in B146: a Follow window Stream asks for the free part of the window, and the picture is
  fitted above the Keyboard toolbar.
- A Stream from Sunshine sideways is now also asked for in the smaller size (2272x964), since there lumen asks for the
  window's size from every Host.
- iOS sideways is not changed by this fix. B153 asks for that.

## Checks after the fix (passing)

Same emulator and Apollo test host as before the fix:

- Turned sideways, lumen asked for 2272x964, and the taskbar is right above the Keyboard toolbar (bottom picture in
  before-after.jpg).
- Soft keyboard up, the picture stays at the top edge, and its lower part is behind the keyboard. When the Soft keyboard
  is hidden again, the taskbar is back (after-soft-keyboard.jpg).
- Turned back upright, lumen asked for 1080x2030 as before.

With the Test host (Sunshine): a Stream started while already sideways asked for 2272x964 at once, with no second
setup, and the whole 16:9 desktop shows above the Keyboard toolbar (after-sunshine-started-sideways.jpg).

Unit tests:

- A new test in `crates/lumen-app/src/shell/status_bar.rs`.
- A new test in `crates/lumen-app/tests/picture_above_toolbar.rs`.
- The old assertion that sideways asks for 2272x1080 was removed.

## Landing it (second session)

B153 and B148b were worked in one session. That session finished B148b, then parked while B153 waited for the iOS
Simulator. So B148b's work had not landed, and the runner started B148b again.

This session brought over only B148b's parts: code commit 6db794c3 (cherry-picked; `crates/` is identical to that
commit's), this journal, and the line in `docs/checks.md`. It added a sentence to `docs/ux.md`. B153's iPhone changes stay on its branch.

This session did not repeat the emulator check after the fix. The pictures here are the first session's. The before
picture is on a840bde7, the same main commit this branch starts from.

Before finding that branch, this session wrote its own sideways test in `crates/lumen-app/tests/picture_above_toolbar.rs`
and ran it on main's code. It failed: lumen asked for (2272, 1080), and the test expected (2272, 964). It then wrote the
same fix. It dropped both of its own for the first session's.

## Tried and failed

- The emulator was ended five times in mid-check. lumen's run log shows the runner's memory guard, min_free_mem_gb, for
  two of them. The other three look the same, but were not proven to be the same cause. With windows-vm and the
  emulator both up, this desktop has too little free memory. `-memory 2048` for the emulator did not stop it. The last
  check used the Test host instead of the Apollo test host, which needs far less memory.
- With `-memory 2048`, lumen also went away right after its first start, twice, with no crash record. Started again, it
  stayed. The cause was not looked into.
- This session's emulator was also ended three times. The runner's log names the memory guard (min_free_mem_gb, 4 GB)
  for the first and the third. The second looked the same.

## Not verified

- A real Android phone. None was on USB, and T74a waits for one.
- Android versions other than 14.
- Gesture navigation.
- A Stream started sideways from the Apollo test host.
- Zoomed in sideways on the emulator.

## Known and left

- Sideways with three-button navigation, the navigation bar stands at the right side of the window and covers the
  rightmost 126 px of the desktop, so the Windows taskbar's clock is hidden. It was so before this fix. Filed as
  B154 on B153's branch. It reaches the plan when B153 lands.

## Left in place

Nothing. The emulator is stopped (read-only). The pairing lumen-b153 is removed. The windows-vm is stopped with
`scripts/apollo-host/down.sh`. The Test host is removed.
