# T108: scripts/android-reopen-check.sh no longer passes on the lock screen

Result: the old script passed while the lock screen was up, so its check proved nothing. The script now unlocks the emulator after each framework restart, and counts a screenshot only when lumen has focus.

Why it was needed: after the framework restart (stop/start) the keyguard shows. The shade test (at least 8 of 255 pixels) could not tell the lock screen from lumen, so the old run reported PASS on the lock screen.

## What was done

- `scripts/android-reopen-check.sh`:
  - New `unlock_screen`, run after each framework restart: KEYCODE_WAKEUP, then `wm dismiss-keyguard`. For a PIN or password lock, the script types the `LOCK_PIN` env value with `input text` and then ENTER, because dismiss-keyguard leaves the PIN pad up.
  - If the keyguard is still showing (`dumpsys window`: isKeyguardShowing / mDreamingLockscreen), the script stops with a message asking for `LOCK_PIN`.
  - Each screenshot (first and second opening) counts only when `dumpsys window` mCurrentFocus is app.lumen. Otherwise the script exits 3, because the lock screen or launcher was up and the check proved nothing.
  - The outdated note "lumen's grey is about 17" is fixed. The Host list is light, about 208 of 255 on the emulator.

## Checks

Run on emulator hst34 (Android 34, x86_64), with the APK built by `ABIS=x86_64 scripts/build-android.sh`.

- Old script (from main) with a swipe lock on (`locksettings set-disabled false`): reported PASS with shade 50. Its second screenshot was the lock screen (clock 01:36). The bug reproduced.
- New script, swipe lock: PASS with shade 208. The second screenshot shows lumen's Host list (My computers, Found nearby, Look again, Add by address).
- New script, PIN 1234 with `LOCK_PIN=1234`: PASS with shade 214.
- New script, PIN set, no `LOCK_PIN`: stops with exit 1 and "the lock screen is still up: a PIN or password lock needs LOCK_PIN=<pin>".

## Along the way

- The first PIN try pressed KEYCODE_MENU before typing the PIN. dismiss-keyguard had already opened the PIN pad, and the extra key press broke the entry. The key press was removed.
- The emulator process ended once between runs with no error in its log, maybe killed from outside. It was restarted and the last case was run again.
- The spec review found that `dumpsys window | grep -q` under `pipefail` can fail by mistake (grep stops reading, and adb gets SIGPIPE). Both checks now read the dump into a variable first, and the focus pattern matches `app\.lumen/` literally. After that change the swipe-lock run passed again (shade 208).

## Left behind

- The emulator is as it was found: PIN cleared, lock screen disabled again (`locksettings set-disabled true`, its state before), emulator shut down.

## Not verified

- A real phone with a lock screen. The script needs `adb root`, so it runs only on an emulator or a rooted phone.
- A password (non-PIN) lock. Only the swipe lock and a PIN were tried.
- shellcheck is not installed on this machine, so the script was not linted.
