#!/usr/bin/env bash
# T204 on the iPhone 15 Pro: Cmd+C and Cmd+V from a hardware keyboard, by WebDriverAgent's keyboardInput call.
# Usage: bash chords.sh LABEL   (during a Stream; LABEL names the picture, e.g. super or ctrl)
# First: journal/2026-12-28-T157-iphone-rig-calls/phone.sh setup, then connect, with the same environment.
# For each chord it prints the call's answer and the key packets the Host got (keyAction 3 is down, 4 is up; the
# keyCode's low byte is the Windows virtual key). It compares nothing and exits 0 also when a chord is missing: read the
# output (the expected packets are in README.md here). Pictures: target/iphone-check/t204/.
set -u
label="$1"
cd "$(dirname "$0")/../.." || exit 1
# shellcheck disable=SC1091
. scripts/iphone-check.sh
[ "$("$ui" state | head -n 1)" = "$me" ] || { echo "the phone's lock is not ours"; exit 75; }
pics="$PWD/target/iphone-check/t204"
mkdir -p "$pics"

packets() {
  host_log "$1" | awk '/--begin keyboard packet--/ { kb = 1 }
    kb && /^keyAction/ { a = $2 } kb && /^keyCode/ { c = $2 } kb && /^modifiers/ { printf "    key %s %s mods %s\n", a, c, $2 }
    /--end keyboard packet--/ { kb = 0 }'
}
# chord NAME KEY FLAGS: XCUIKeyModifierFlags on iOS: 2 Shift, 4 Ctrl, 8 Option, 16 Command. Element 0 is the app.
chord() {
  local since
  since="$(date +%s.%N)"
  echo "$1: $(wda -X POST -H 'Content-Type: application/json' \
    "http://127.0.0.1:8100/session/$(wda_sid)/wda/element/0/keyboardInput" \
    -d "{\"keys\":[{\"key\":\"$2\",\"modifierFlags\":$3}]}" | tr -d '\n' | cut -c1-300)"
  sleep 1.5
  packets "$since"
}

chord "c alone" c 0
chord "Ctrl+C" c 4
chord "Cmd+C" c 16
chord "Cmd+V" v 16
chord "c alone, after" c 0
shot _look >/dev/null
cp "$shots/_look.png" "$pics/$label.png"
