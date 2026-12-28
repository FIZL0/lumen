#!/usr/bin/env bash
# T157 on the iPhone 15 Pro: which WebDriverAgent calls work for a pinch, a turn, hardware keys and the Home swipe.
# Usage: bash phone.sh setup|connect|keys|chord|pointer|home|home-quick|home-keyboard|unlock   (in that order, with connect again before each home step; each keeps the phone's lock but unlock)
# Needs lumen's signed IPA (scripts/iphone-check.sh build, sign), a Test host started by its host step with
# TEST_HOST_RES=1280x1024 and xdotool installed in it, and IPHONE_ME, TEST_HOST_NAME, TEST_HOST_PORT, TEST_HOST_BIND
# as scripts/iphone-check.sh. Pictures, for looking at: target/iphone-check/t157/.
set -u
cd "$(dirname "$0")/../.." || exit 1
real="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
owner="lumen-$IPHONE_ME"
pics="$PWD/target/iphone-check/t157"
mkdir -p "$pics"

if [ "$1" = unlock ]; then exec "$real" unlock "$owner"; fi
if [ "$1" = setup ]; then
  # The phone driver, but giving the lock back only closes the apps and turns the screen off.
  printf '#!/bin/sh\n[ "$1" = unlock ] && exec "%s" "$2" tidy\nexec "%s" "$@"\n' "$real" "$real" >"$pics/ui.sh"
  chmod +x "$pics/ui.sh"
  AGENT_SLOT='' "$real" lock "$owner" || exit 75
  IPHONE_UI="$pics/ui.sh" scripts/iphone-check.sh phone
  exit
fi

# shellcheck disable=SC1091
. scripts/iphone-check.sh
[ "$("$real" state | head -n 1)" = "$owner" ] || { echo "the phone's lock is not ours"; exit 75; }

# call PATH JSON: a WebDriverAgent session call; prints its answer, which names the error when it fails.
call() {
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)$1" -d "$2" | tr -d '\n' |
    cut -c1-300
  echo
}
# pinch CX CY R1 R2: two fingers side by side around (CX, CY), from R1 to R2 points off it.
pinch() {
  call /actions "$(python3 - "$@" <<'PY'
import json, sys
cx, cy, r1, r2 = map(float, sys.argv[1:5])
def finger(name, side):
    return {"type": "pointer", "id": name, "parameters": {"pointerType": "touch"}, "actions": [
        {"type": "pointerMove", "duration": 0, "x": cx + side * r1, "y": cy}, {"type": "pointerDown"},
        {"type": "pause", "duration": 100},
        {"type": "pointerMove", "duration": 700, "x": cx + side * r2, "y": cy},
        {"type": "pause", "duration": 100}, {"type": "pointerUp"}]}
print(json.dumps({"actions": [finger("f1", -1), finger("f2", 1)]}))
PY
)"
}
# look NAME: a screenshot, and where the Host has its pointer
look() {
  shot _look >/dev/null
  cp "$shots/_look.png" "$pics/$1.png"
  echo "$1: Host $(docker exec -e DISPLAY=:99 "$host_name" xdotool getmouselocation 2>/dev/null | cut -d' ' -f1,2), mouse packets $(
    host_log 0 | grep -c -E -- '--begin (absolute|relative) mouse move packet--')"
}
# key NAME USAGE: a hardware key by its HID usage; prints the call's answer and the key packets the Host then got
# (keyAction 3 is down, 4 is up; the keyCode's low byte is the Windows virtual key).
key() {
  local since
  since="$(date +%s.%N)"
  echo "$1 (usage $2): $(call /wda/performIoHidEvent "{\"page\":7,\"usage\":$2,\"duration\":0.05}")"
  sleep 1.5
  packets "$since"
}
packets() {
  host_log "$1" | awk '/--begin keyboard packet--/ { kb = 1 }
    kb && /^keyAction/ { a = $2 } kb && /^keyCode/ { c = $2 } kb && /^modifiers/ { printf "    key %s %s mods %s\n", a, c, $2 }
    /--end keyboard packet--/ { kb = 0 }'
}

case "$1" in
  connect)
    u wake
    call /orientation '{"orientation":"PORTRAIT"}'
    call /wda/apps/terminate "{\"bundleId\":\"$bundle\"}"  # else the last Stream goes on, zoomed
    launch_logged
    sleep 6
    xy="$(wait_word lumen-test-host)" || exit 1
    tap ${xy% *} ${xy#* }
    sleep 10
    look stream
    ;;
  pointer)
    for _ in 1 2 3 4 5 6 7 8; do u swipe 300 700 1000 1400 0.3; done
    sleep 1; look pointer-1-corner
    pinch 196 426 65 133
    sleep 1.5; look pointer-2-pinched
    call /orientation '{"orientation":"LANDSCAPE"}'
    sleep 6; look pointer-3-turned
    # The keyboard button, at the right end of the Keyboard toolbar (sideways pixels).
    tap 2313 1052
    sleep 4; look pointer-4-keyboard
    call /orientation '{"orientation":"PORTRAIT"}'
    sleep 6; look pointer-5-upright-keyboard
    ;;
  keys)
    key a 4; key Tab 43; key Esc 41; key Right 79; key Left 80; key Down 81; key Up 82; key Ctrl 224
    look keys
    ;;
  chord)
    # Ctrl held 2 s by one call, C pressed by another meanwhile
    since="$(date +%s.%N)"
    call /wda/performIoHidEvent '{"page":7,"usage":224,"duration":2}' &
    sleep 0.7
    call /wda/performIoHidEvent '{"page":7,"usage":6,"duration":0.05}'
    wait $!
    sleep 1; packets "$since"
    since="$(date +%s.%N)"
    echo "key actions: $(call /actions '{"actions":[{"type":"key","id":"k","actions":[{"type":"keyDown","value":"\ue009"},{"type":"keyDown","value":"c"},{"type":"pause","duration":80},{"type":"keyUp","value":"c"},{"type":"keyUp","value":"\ue009"}]}]}')"
    sleep 1; packets "$since"
    since="$(date +%s.%N)"
    echo "keyboardInput: $(call /wda/keyboardInput '{"keys":[{"key":"c","modifierFlags":4}]}')"
    sleep 1; packets "$since"
    ;;
  home)
    for n in 1 2; do
      since="$(date +%s.%N)"
      call /wda/dragfromtoforduration '{"fromX":196,"fromY":851,"toX":196,"toY":450,"duration":0.1}'
      sleep 1.5; look "home-swipe-$n"
      wda http://127.0.0.1:8100/wda/activeAppInfo | tr -d '\n '; echo
      echo "mouse packets from this swipe: $(host_log "$since" | grep -c -E -- '--begin (absolute|relative) mouse move packet--')"
    done
    ;;
  home-quick)
    # two swipes with nothing between them: the second should reach iOS
    for _ in 1 2; do
      call /wda/dragfromtoforduration '{"fromX":196,"fromY":851,"toX":196,"toY":450,"duration":0.1}'
    done
    sleep 1.5; look home-quick
    wda http://127.0.0.1:8100/wda/activeAppInfo | tr -d '\n '; echo
    ;;
  home-keyboard)
    tap 1113 2388
    sleep 3; look home-keyboard-0
    call /wda/dragfromtoforduration '{"fromX":196,"fromY":851,"toX":196,"toY":450,"duration":0.1}'
    sleep 1.5; look home-keyboard-1
    wda http://127.0.0.1:8100/wda/activeAppInfo | tr -d '\n '; echo
    ;;
esac
