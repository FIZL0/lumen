#!/usr/bin/env bash
# B156: does lumen's sound come back after Siri, on the iPhone 15 Pro? A Live check; it takes the phone's lock.
# Usage: siri-check.sh SIGNED_IPA NAME     (start the Test host first: scripts/iphone-check.sh host)
# It starts a Stream as scripts/iphone-check.sh does, opens Siri for 6 s, closes it, waits 20 s, and keeps
# lumen's audio lines in target/iphone-check/NAME.log and screenshots as NAME-*.png.
# Exit 0: after the interruption the last line about the output says it is running.
set -uo pipefail
ipa="$1" name="$2"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$root/scripts/iphone-check.sh"
trap on_exit EXIT
[ "$ipa" -ef "$out/Lumen-signed.ipa" ] || cp "$ipa" "$out/Lumen-signed.ipa"

phone # installs, pairs and streams; leaves the Stream up and the phone locked for us
device_log_start
sleep 2
sid="$(wda_session)" || exit 1
say "Siri on"
wda -X POST -H 'Content-Type: application/json' -d '{"text":"What time is it"}' \
  "http://127.0.0.1:8100/session/$sid/wda/siri/activate"; echo
sleep 6
shot "$name-siri"
say "Siri away"
u home
sleep 2
shot "$name-home"
u launch "$bundle"
sleep 20
shot "$name-after"
device_log_stop
grep -a -i -E 'audio|interrupt|Stream (ended|started)' "$out/lumen.log" >"$out/$name.log"
cat "$out/$name.log"
cp "$out/device.log" "$out/$name-device.log"
grep -q 'audio interruption: Began' "$out/$name.log" || fail "Siri did not interrupt lumen's sound: nothing was tested"
grep -E 'audio output (is running|has stopped running)' "$out/$name.log" | tail -n 1 | grep -q 'is running' ||
  fail "the sound output did not run again after Siri"
say "PASS: the sound output runs again after Siri"
