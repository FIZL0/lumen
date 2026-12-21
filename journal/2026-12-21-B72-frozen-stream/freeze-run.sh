#!/usr/bin/env bash
# One Stream on the iPhone 15 Pro, for B72: a still desktop first, then a moving one. Says whether the picture changes.
# Needs the phone's lock (ui-15.sh lock ID, IPHONE_ME=ID), lumen paired with the running Test host (B41's
# phone-run.sh install ADDRESS:PORT does both), and WebDriverAgent up.
#   freeze-run.sh LABEL [SECS]   SECS of a moving desktop after 8 s of a still one (default 20)
#   TURN=N   turn the phone to landscape N s after the tap on the Host, and back upright at the end
# The log goes to target/b72/LABEL.log, the screenshots to target/iphone-check/shots/LABEL-*.png.
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
. scripts/iphone-check.sh
set +e
label="$1"; secs="${2:-20}"
runs="$root/target/b72"; mkdir -p "$runs"

app() { # app launch|terminate
  local sid; sid="$(wda_sid)"
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$sid/wda/apps/$1" \
    -d "{\"bundleId\":\"$bundle\",\"environment\":{\"LUMEN_LOG\":\"debug\",\"LUMEN_SIZE\":\"${LUMEN_SIZE:-}\"}}" >/dev/null
}
turn() { # turn PORTRAIT|LANDSCAPE
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/orientation" \
    -d "{\"orientation\":\"$1\"}" | tr -d '\n '; echo
}
differ() { # differ A B: do two screenshots show another picture, under the status bar?
  python3 - "$shots/$1.png" "$shots/$2.png" <<'PY'
import sys
from PIL import Image, ImageChops
a, b = (Image.open(p).convert("L") for p in sys.argv[1:3])
if a.size != b.size:
    sys.exit(f"{a.size} and {b.size}: the phone turned between them")
box = (0, 200, a.width, a.height)
d = ImageChops.difference(a.crop(box), b.crop(box)).point(lambda v: 255 if v > 24 else 0)
share = d.histogram()[255] / (d.width * d.height)
print(f"{sys.argv[1].split('/')[-1]} to {sys.argv[2].split('/')[-1]}: {share:.2%} of the pixels changed")
PY
}

# Without these a run would read as a frozen Stream.
[ -n "$(wda_sid 2>/dev/null)" ] || fail "WebDriverAgent does not answer: ui-15.sh ID up"
docker exec lumen-test-host pkill xterm
app terminate
(cd "$rig" && exec ios --udid="$udid" syslog --nojson >"$runs/device-$label.log" 2>/dev/null) & log_pid=$!
app launch
xy="$(wait_word lumen-test-host)" || { kill "$log_pid"; fail "no Host list on the phone"; }
tap $xy
if [ -n "${TURN:-}" ]; then sleep "$TURN"; turn LANDSCAPE; fi
sleep 8
shot "$label-still"
docker exec -d -e DISPLAY=:99 lumen-test-host xterm -geometry 200x60+0+0 -fs 10 -e \
  sh -c 'while :; do head -c 3000 /dev/urandom | base64; sleep 0.016; done'
sleep 3
shot "$label-a"; sleep 5; shot "$label-b"
sleep $((secs > 10 ? secs - 10 : 0))
shot "$label-c"; sleep 5; shot "$label-d"
[ -z "${TURN:-}" ] || turn PORTRAIT
app terminate; sleep 1
kill "$log_pid"; wait "$log_pid" 2>/dev/null
grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$runs/device-$label.log" >"$runs/$label.log"
grep -q 'frame times' "$runs/$label.log" || fail "no frame was presented at all: look at $runs/$label.log"
differ "$label-still" "$label-a"; differ "$label-a" "$label-b"; differ "$label-c" "$label-d"
echo "log lines: presented $(grep -c 'frame times' "$runs/$label.log"), on screen $(grep -c 'frame on screen' "$runs/$label.log"), dropped by the screen $(grep -c 'frame dropped by' "$runs/$label.log"), replaced $(grep -c 'frame replaced' "$runs/$label.log")"
python3 journal/2026-12-21-B41-draw-on-arrival/screen.py "$runs/$label.log"
