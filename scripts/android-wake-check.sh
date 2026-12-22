#!/usr/bin/env bash
# Checks that lumen draws again after the screen sleeps and wakes with lumen in front (B74).
#
# Opens lumen on its Host list, puts the screen to sleep, wakes it, dismisses the keyguard, and takes a
# screenshot before and after. Android takes the window away while the screen is off and gives a new one back
# in the same process; before the fix, the new window showed only lumen's background (egui's font texture had
# gone with the old renderer). Needs an emulator (or a phone with no screen lock) with the APK installed
# (scripts/build-android.sh). Offline: no Host is needed.
#
#   scripts/android-wake-check.sh OUT_DIR [ADB_SERIAL]
#
# Passes when the Host list after waking looks like the one before sleeping: the middle of the screen has the
# same mean shade, give or take 10 of 255 (a blank window is lumen's background, about 18 of 255).
set -euo pipefail

out="${1:?usage: android-wake-check.sh OUT_DIR [ADB_SERIAL]}"
adb="${ADB:-adb}"
if [ -n "${2:-}" ]; then adb_args=(-s "$2"); else adb_args=(); fi
a() { "$adb" "${adb_args[@]}" "$@"; }
mkdir -p "$out"

pkg=app.lumen
a shell am force-stop "$pkg"
a logcat -c
a shell am start -W -n "$pkg/.MainActivity" >/dev/null
sleep 5
a exec-out screencap -p >"$out/before-sleep.png"

a shell input keyevent KEYCODE_SLEEP
sleep 5
a shell input keyevent KEYCODE_WAKEUP
sleep 2
a shell wm dismiss-keyguard
sleep 5
a exec-out screencap -p >"$out/after-wake.png"
a logcat -d >"$out/logcat.txt"

# The screenshot only counts when lumen is in front (not the lock screen) and Android gave it a new window.
if ! a shell dumpsys window | grep -q "mCurrentFocus=.*$pkg"; then
    echo "FAIL: lumen is not in front after waking (lock screen still up?); screenshot in $out/after-wake.png"
    exit 3
fi
if [ "$(grep -c 'APP_CMD_INIT_WINDOW' "$out/logcat.txt" || true)" -lt 2 ]; then
    echo "FAIL: Android did not give lumen a new window after waking, so the check proves nothing"
    exit 3
fi
if ! command -v magick >/dev/null; then
    echo "magick (ImageMagick) not found: look at $out/before-sleep.png and $out/after-wake.png"
    exit 2
fi
shade() { magick "$1" -alpha off -gravity center -crop 80%x60%+0+0 -format '%[fx:int(255*mean)]' info:; }
before="$(shade "$out/before-sleep.png")"
after="$(shade "$out/after-wake.png")"
echo "mean shade before sleep: $before, after waking: $after (of 255)"
diff=$((before - after))
if [ "${diff#-}" -gt 10 ]; then
    echo "FAIL: the Host list did not draw again after waking (screenshots in $out)"
    exit 1
fi
echo "PASS: the Host list draws again after the screen slept and woke"
