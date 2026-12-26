#!/usr/bin/env bash
# T156 (B98's skipped check) on the iPhone 15 Pro: a Host whose desktop has another shape than the Stream, Trackpad mode:
# the pointer to a corner, zoom to 2x, the Soft keyboard up; the pointer stays in view, and is where the Host has it.
# Needs lumen's signed IPA (scripts/iphone-check.sh build, sign), a running Test host started with TEST_HOST_RES=1280x1024
# and xdotool installed in it, and IPHONE_ME, TEST_HOST_NAME, TEST_HOST_PORT, TEST_HOST_BIND as scripts/iphone-check.sh.
# One hold of the phone. SKIP_SETUP=1: lumen is installed and paired already.
# Pictures and the Host's pointer place at each: target/iphone-check/t156/. The pictures are for looking at.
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
trap 'device_log_stop 2>/dev/null; "$real" unlock "$owner"; rm -r "$wrap"' EXIT
export IPHONE_UI="$wrap/ui.sh"
mkdir -p target/iphone-check
echo "$TEST_HOST_BIND" >target/iphone-check/host-address
if [ "${SKIP_SETUP:-0}" != 1 ]; then scripts/iphone-check.sh phone || exit 1; fi

# shellcheck disable=SC1091
. scripts/iphone-check.sh
trap 'device_log_stop; "$real" unlock "$owner"; rm -r "$wrap"' EXIT
pics="$out/t156"
mkdir -p "$pics"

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
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$sid/actions" -d "$body"
  echo
}
# look NAME: a screenshot, and where the Host has its pointer
look() {
  sleep 1.5
  shot _look >/dev/null
  cp "$shots/_look.png" "$pics/$1.png"
  echo "$1: Host $(docker exec -e DISPLAY=:99 "$host_name" xdotool getmouselocation 2>/dev/null), mouse packets $(
    host_log 0 | grep -c -E -- '--begin (absolute|relative) mouse move packet--')"
}
tapk() { tap "$1" "$2"; }
u wake
launch_logged
sleep 6
if [ "${SKIP_SETUP:-0}" = 1 ] || [ -n "$(shot _find >/dev/null; ocr "$shots/_find.png" find computers)" ]; then
  xy="$(wait_word lumen-test-host)" || exit 1
  tap ${xy% *} ${xy#* }
  sleep 10
fi
look 0-start
for i in 1 2 3 4 5 6 7 8; do u swipe 300 700 1000 1400 0.3; done
look 1-corner
pinch 589 1278 200 400
look 2-zoom
tapk 1113 2388
sleep 2
look 3-keyboard
u swipe 600 700 560 680 0.4
look 4-move
