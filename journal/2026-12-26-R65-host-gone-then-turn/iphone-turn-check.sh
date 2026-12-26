#!/usr/bin/env bash
# R65 on the iPhone 15 Pro: the Host goes away during a sideways Stream and the phone is turned upright.
# Needs lumen's signed IPA (scripts/iphone-check.sh build, sign), a running Test host, and IPHONE_ME, TEST_HOST_NAME,
# TEST_HOST_PORT, TEST_HOST_BIND as scripts/iphone-check.sh. One hold of the phone.
# Pictures: target/iphone-check/r65/, for looking at. lumen's log: target/iphone-check/r65/device-<run>.log.
set -u
cd "$(dirname "$0")/../.." || exit 1
real="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
owner="lumen-$IPHONE_ME"
wrap="$(mktemp -d)"
# The phone driver, but giving the lock back only closes the apps and turns the screen off.
cat >"$wrap/ui.sh" <<SH
#!/bin/sh
[ "\$1" = unlock ] && exec "$real" "\$2" tidy
exec "$real" "\$@"
SH
chmod +x "$wrap/ui.sh"
AGENT_SLOT='' "$real" lock "$owner" || { rm -r "$wrap"; exit 75; }
trap '"$real" unlock "$owner"; rm -r "$wrap"' EXIT
export IPHONE_UI="$wrap/ui.sh"
mkdir -p target/iphone-check/r65
echo "$TEST_HOST_BIND" >target/iphone-check/host-address
scripts/iphone-check.sh phone || exit 1

# shellcheck disable=SC1091
. scripts/iphone-check.sh
set +e
trap 'device_log_stop; "$real" unlock "$owner"; rm -r "$wrap"' EXIT
pics="$out/r65"

# pinch CX CY R1 R2: two fingers side by side around (CX, CY), from R1 to R2 pixels off it, in 0.7 s
pinch() {
  local sid body
  sid="$(wda_sid)"
  body="$(python3 - "$@" <<'PY'
import json, sys
cx, cy, r1, r2 = (float(v) / 3 for v in sys.argv[1:5])
def finger(name, side):
    return {"type": "pointer", "id": name, "parameters": {"pointerType": "touch"}, "actions": [
        {"type": "pointerMove", "duration": 0, "x": cx + side * r1, "y": cy}, {"type": "pointerDown"},
        {"type": "pause", "duration": 100},
        {"type": "pointerMove", "duration": 700, "x": cx + side * r2, "y": cy},
        {"type": "pause", "duration": 100}, {"type": "pointerUp"}]}
print(json.dumps({"actions": [finger("f1", -1), finger("f2", 1)]}))
PY
)"
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$sid/actions" -d "$body" >/dev/null
}
turn() {
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/orientation" \
    -d "{\"orientation\":\"$1\"}" >/dev/null
}
look() {
  shot _look >/dev/null
  cp "$shots/_look.png" "$pics/$1.png"
  echo "$1 $(date +%T)"
}
host_up() { docker container inspect "$host_name" >/dev/null 2>&1 || scripts/test-host/up.sh >/dev/null; }

# run NAME ORDER KEYBOARD DELAY: ORDER rm-turn removes the Host and turns DELAY s later; turn-rm the other way round.
run() {
  local n="$1" rm_pid xy
  host_up || return 1
  turn PORTRAIT
  launch_logged
  sleep 8
  xy="$(wait_word lumen-test-host)" || return 1
  tap ${xy% *} ${xy#* }
  sleep 10
  turn LANDSCAPE
  sleep 6
  if [ "$3" = 1 ]; then
    pinch 589 1278 200 400
    sleep 2
    # The keyboard button, at the right end of the Keyboard toolbar (sideways pixels).
    tap 2430 1060
    sleep 4
  fi
  look "$n-1-before"
  if [ "$2" = rm-turn ]; then
    docker rm -f "$host_name" >/dev/null &
    rm_pid=$!
    sleep "$4"
    turn PORTRAIT
    wait "$rm_pid"
  else
    turn PORTRAIT
    sleep "$4"
    docker rm -f "$host_name" >/dev/null
  fi
  sleep 4; look "$n-2-gone"
  sleep 40; look "$n-3-late"
  host_up || return 1
  sleep 10; look "$n-4-back"
  cp "$out/device.log" "$pics/device-$n.log"
  device_log_stop
}

u wake
run a rm-turn 0 0
run b turn-rm 0 0.6
run c rm-turn 1 0
run d turn-rm 1 0.6
run e rm-turn 1 1
