#!/usr/bin/env bash
# Checks that lumen draws again when Android destroys its activity (B15).
#
# Turns on the developer option "Don't keep activities", opens lumen, presses Home (which destroys the
# activity), opens lumen again, and takes a screenshot of each opening. Turns the option back off at the end.
# Needs an emulator (or a rooted phone) with the APK installed (scripts/build-android.sh). Offline: no Host is
# needed. The activity manager reads the setting only when it starts (the Settings app also tells it
# directly, which adb cannot), so the script restarts the Android framework with `adb root`, `stop`, `start`.
#
#   scripts/android-reopen-check.sh OUT_DIR [ADB_SERIAL]
#
# Passes when lumen's native code started again for the second opening (GameActivity loads liblumen_app.so
# a second time), and fails when the second opening is stuck, as it was before the fix: the old process
# hangs in GameActivity.onDestroy and the screen stays black.
set -euo pipefail

out="${1:?usage: android-reopen-check.sh OUT_DIR [ADB_SERIAL]}"
adb="${ADB:-adb}"
if [ -n "${2:-}" ]; then adb_args=(-s "$2"); else adb_args=(); fi
a() { "$adb" "${adb_args[@]}" "$@"; }
mkdir -p "$out"

pkg=app.lumen
act="$pkg/.MainActivity"

# Restarts the Android framework so the activity manager rereads always_finish_activities.
restart_framework() {
    local old new
    old="$(a shell pidof system_server || true)"
    a shell stop
    a shell start
    for _ in $(seq 1 120); do
        new="$(a shell pidof system_server || true)"
        if [ -n "$new" ] && [ "$new" != "$old" ] &&
            a shell dumpsys activity activities 2>/dev/null | grep -q topResumedActivity; then
            sleep 5
            return 0
        fi
        sleep 1
    done
    echo "the Android framework did not come back within 2 minutes" >&2
    return 1
}

set_always_finish() {
    a shell settings put global always_finish_activities "$1"
    # The settings provider saves to disk a moment later; a restart before that loses the change.
    sleep 3
    restart_framework
}

a root >/dev/null
a wait-for-device
set_always_finish 1
trap 'set_always_finish 0 || true' EXIT

a shell am force-stop "$pkg"
a logcat -c

a shell am start -W -n "$act" >/dev/null
sleep 5
pid1="$(a shell pidof "$pkg" || true)"
a exec-out screencap -p >"$out/first-open.png"

a shell input keyevent KEYCODE_HOME
sleep 3
pid_home="$(a shell pidof "$pkg" || true)"

a shell am start -W -n "$act" >/dev/null || true
sleep 8
pid2="$(a shell pidof "$pkg" || true)"
a exec-out screencap -p >"$out/second-open.png"

log="$out/logcat.txt"
a logcat -d >"$log"
loads="$(grep -c 'Found library liblumen_app.so' "$log" || true)"
destroyed="$(grep -c 'forward onDestroy' "$log" || true)"

echo "pid at first opening: ${pid1:-none}; after Home: ${pid_home:-none}; at second opening: ${pid2:-none}"
echo "liblumen_app.so loaded $loads time(s); winit saw onDestroy $destroyed time(s)"
if [ -n "$pid_home" ] && [ "$pid_home" = "$pid1" ] && [ "$destroyed" = 0 ]; then
    echo "FAIL: Home did not destroy the activity; Don't keep activities did not take effect"
    exit 2
fi
# The middle of the second screenshot: lumen's grey (about 17 of 255) when the Host list is drawn, 0 when black.
shade=""
if command -v magick >/dev/null; then
    shade="$(magick "$out/second-open.png" -alpha off -gravity center -crop 80%x60%+0+0 -format '%[fx:int(255*mean)]' info:)"
    echo "second opening's mean shade: $shade of 255 (lumen's grey is about 17, black is 0)"
else
    echo "magick (ImageMagick) not found: the screenshot is not checked; look at $out/second-open.png"
fi
if [ -n "$shade" ] && [ "$shade" -lt 8 ]; then
    echo "FAIL: the second opening is black (screenshot in $out/second-open.png)"
    exit 1
fi
if [ "$loads" -ge 2 ]; then
    echo "PASS: lumen started again for the second opening"
else
    echo "FAIL: lumen did not start again for the second opening (black screen)"
    if [ -n "$pid2" ]; then
        a shell debuggerd -j "$pid2" >"$out/stack.txt" 2>&1 || true
        if grep -q 'GameActivity.onDestroy' "$out/stack.txt"; then
            echo "the UI thread is stuck in GameActivity.onDestroy (stack in $out/stack.txt)"
        fi
    fi
    exit 1
fi
