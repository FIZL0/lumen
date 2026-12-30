#!/usr/bin/env bash
# B156: does lumen's sound come back after iOS interrupts it, on the iPhone 15 Pro? A Live check; it takes the
# phone's lock. Siri is off on that phone, so a ringing 45 s timer of the Clock app interrupts the sound instead.
# Usage: siri-check.sh NAME [SIGNED_IPA]
#   With SIGNED_IPA it first installs that over the lumen on the phone. lumen must be paired with the running
#   Test host already (scripts/iphone-check.sh host, then phone).
# It keeps lumen's audio lines in target/iphone-check/NAME.log and screenshots as NAME-*.png.
# Exit 0: after the interruption the last line about the output says it is running.
set -uo pipefail
name="$1" ipa="${2:-}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$root/scripts/iphone-check.sh"
trap on_exit EXIT
phone_lock || fail "the iPhone is in use by another task"
cleanup+=('IFIZBOX_UI_TIDY="${TIDY:-1}" "$ui" unlock "$me"')
u wake
[ -z "$ipa" ] || u install "$ipa" --as-is
wda -X POST -H 'Content-Type: application/json' -d "{\"bundleId\":\"$bundle\"}" \
  "http://127.0.0.1:8100/session/$(wda_session)/wda/apps/terminate" >/dev/null
device_log_start

say "a 45 s timer"
u launch com.apple.mobiletimer
sleep 2
shot "$name-clock"
tap 1012 1465
started=$(date +%s)
sleep 1
shot "$name-timer"

say "a Stream"
launch_logged
xy="$(wait_word lumen-test-host)"
tap ${xy% *} ${xy#* }
while [ $(($(date +%s) - started)) -lt 52 ]; do sleep 1; done
shot "$name-ringing"
say "stopping the timer"
sid="$(wda_session)"
wda -X POST -H 'Content-Type: application/json' -d '{}' "http://127.0.0.1:8100/session/$sid/alert/text" >/dev/null
tap ${STOP_AT:-1040 180}
sleep 2
shot "$name-stopped"
sleep 15
shot "$name-after"
device_log_stop
grep -a -i -E 'lumen_audio|interrupt' "$out/lumen.log" >"$out/$name.log"
cp "$out/device.log" "$out/$name-device.log"
cut -c1-200 "$out/$name.log"
grep -q 'audio interruption: Began' "$out/$name.log" || fail "the timer did not interrupt lumen's sound: nothing was tested"
grep -E 'audio output (is running|has stopped running)' "$out/$name.log" | tail -n 1 | grep -q 'is running' ||
  fail "the sound output did not run again"
say "PASS: the sound output runs again after the interruption"
