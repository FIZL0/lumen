#!/usr/bin/env bash
# R65a on the iPhone 15 Pro: the Host goes away during a sideways Stream and the phone is turned upright.
# R65's iphone-turn-check.sh, fixed: lumen is terminated before each launch, the device log is taken per run, the
# pinch and the keyboard button are where the sideways screen has them, and a tap after each run shows lumen answers.
# Needs lumen's signed IPA (scripts/iphone-check.sh build, sign), a running Test host, and IPHONE_ME and
# TEST_HOST_BIND as scripts/iphone-check.sh. Usage: turn-check.sh [RUN...]   (default: a b c d e)
# Pictures: target/iphone-check/r65/. lumen's log: target/iphone-check/r65/lumen-<run>.log.
set -u
cd "$(dirname "$0")/../.." || exit 1
real="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
owner="lumen-$IPHONE_ME"
export TEST_HOST_LOG_LEVEL=debug
mkdir -p target/iphone-check/r65
wrap="$PWD/target/iphone-check/r65/ui.sh"
# The phone driver, but giving the lock back only closes the apps and turns the screen off.
printf '#!/bin/sh\n[ "$1" = unlock ] && exec "%s" "$2" tidy\nexec "%s" "$@"\n' "$real" "$real" >"$wrap"
chmod +x "$wrap"
AGENT_SLOT='' "$real" lock "$owner" || exit 75
trap '"$real" unlock "$owner"' EXIT
export IPHONE_UI="$wrap"
if [ "${SKIP_SETUP:-0}" != 1 ]; then
  # A later step of it can fail once Pairing is done (the late Local Network prompt): the runs need only that.
  scripts/iphone-check.sh phone || echo "setup stopped early: going on, the runs fail if the Host is not saved"
fi

runs="${*:-a b c d e}"
set --
# shellcheck disable=SC1091
. scripts/iphone-check.sh
set +e
trap 'device_log_stop; "$real" unlock "$owner"' EXIT
pics="$out/r65"

post() {
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)$1" -d "$2" >/dev/null
}
# pinch CX CY R1 R2: two fingers side by side around (CX, CY), from R1 to R2 points off it, in 0.7 s
pinch() {
  post /actions "$(python3 - "$@" <<'PY'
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
turn() { post /orientation "{\"orientation\":\"$1\"}"; }
look() {
  shot _look >/dev/null
  cp "$shots/_look.png" "$pics/$1.png"
  echo "$1 $(date +%T.%N | cut -c1-12)"
}
host_up() { docker container inspect "$host_name" >/dev/null 2>&1 || scripts/test-host/up.sh >/dev/null; }

# run NAME ORDER KEYBOARD DELAY: ORDER rm-turn removes the Host and turns DELAY s later; turn-rm the other way round.
run() {
  local n="$1" rm_pid xy
  host_up || return 1
  turn PORTRAIT
  post /wda/apps/terminate "{\"bundleId\":\"$bundle\"}"
  device_log_start
  launch_logged
  sleep 4
  alert_accept  # the Local Network prompt, which can come late on a fresh install
  sleep 4
  xy="$(wait_word lumen-test-host)" || return 1
  tap ${xy% *} ${xy#* }
  sleep 10
  turn LANDSCAPE
  sleep 8
  if [ "$3" = 1 ]; then
    pinch 426 196 65 133
    sleep 2
    # The keyboard button, at the right end of the Keyboard toolbar (sideways pixels, T157).
    tap 2313 1052
    sleep 4
  fi
  look "$n-1-before"
  echo "$n: Host removed ($2, $4 s) $(date +%T.%N | cut -c1-12)"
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
  # lumen still answers: Add by address opens its sheet.
  xy="$(ocr "$pics/$n-4-back.png" find Add)"
  if [ -n "$xy" ]; then
    tap ${xy% *} ${xy#* }
    sleep 3; look "$n-5-tapped"
    if [ -n "$(ocr "$pics/$n-5-tapped.png" find Address)" ]; then
      echo "$n: lumen answered the tap"
    else
      echo "$n: NO Add a computer sheet after the tap"
    fi
  else
    echo "$n: no 'Add' on the screen: look at $n-4-back.png"
  fi
  device_log_stop
  cp "$out/lumen.log" "$pics/lumen-$n.log"
}

u wake
for r in $runs; do
  case "$r" in
    a) run a rm-turn 0 0 ;;
    b) run b turn-rm 0 0.6 ;;
    c) run c rm-turn 1 0 ;;
    d) run d turn-rm 1 0.6 ;;
    e) run e rm-turn 1 1 ;;
  esac
done
