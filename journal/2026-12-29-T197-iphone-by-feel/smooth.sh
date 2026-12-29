#!/usr/bin/env bash
# T197 on the iPhone 15 Pro: how far apart lumen's pictures reach the screen while its panels and the Stream's picture
# move. It measures what a person judges as "smooth"; it does not judge the feel.
# Usage: bash smooth.sh LABEL MORE_X MORE_Y   (the More keys button's place on an upright screenshot, in pixels)
# First: journal/2026-12-28-T157-iphone-rig-calls/phone.sh setup, then its connect step (same settings: IPHONE_ME,
# TEST_HOST_NAME, TEST_HOST_PORT, TEST_HOST_BIND). Give the phone back with its unlock step.
# Results and pictures: target/iphone-check/t197/.
cd "$(dirname "$0")/../.." || exit 1
# shellcheck disable=SC1091
. scripts/iphone-check.sh
set +e
runs="$PWD/target/iphone-check/t197"
mkdir -p "$runs"
[ "$("$ui" state | head -n 1)" = "$me" ] || { echo "the phone's lock is not ours"; exit 75; }

call() {
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)$1" -d "$2" >/dev/null
}
pinch() { # pinch CX CY R1 R2: two fingers side by side around (CX, CY) points, from R1 to R2 points off it
  local f='{"type":"pointer","id":"%s","parameters":{"pointerType":"touch"},"actions":[{"type":"pointerMove","duration":0,"x":%d,"y":%d},{"type":"pointerDown"},{"type":"pause","duration":100},{"type":"pointerMove","duration":700,"x":%d,"y":%d},{"type":"pause","duration":100},{"type":"pointerUp"}]}'
  # shellcheck disable=SC2059
  call /actions "{\"actions\":[$(printf "$f" a $(($1 - $3)) "$2" $(($1 - $4)) "$2"),$(printf "$f" b $(($1 + $3)) "$2" $(($1 + $4)) "$2")]}"
}
now() { date -u +%H:%M:%S.%3N; }
look() {
  shot _look >/dev/null
  cp "$shots/_look.png" "$runs/$label-$1.png"
}
# step NAME SECONDS CMD...: runs CMD, waits, and notes the times for apart.py
times=()
step() {
  local name="$1" secs="$2" from
  shift 2
  from="$(now)"
  "$@"
  sleep "$secs"
  times+=("$name" "$from" "$(now)")
}

label="$1" more_x="$2" more_y="$3"
(cd "$rig" && exec ios --udid="$udid" syslog --nojson >"$runs/device.log" 2>/dev/null) &
log_pid=$!
sleep 2
# The More keys button is past the right end of the upright toolbar: scroll the row to its end first.
u swipe 900 2388 150 2388 0.4
sleep 1
look 0-stream
[ -n "$more_x" ] || { kill "$log_pid"; echo "find the More keys button on $runs/$label-0-stream.png"; exit 0; }
step more-open 1.5 tap "$more_x" "$more_y"
look 1-more-open
step more-close 1.5 tap "$more_x" "$more_y"
step more-open2 1.5 tap "$more_x" "$more_y"
step more-close2 1.5 tap "$more_x" "$more_y"
step pinch 1 pinch 196 426 65 133
look 2-pinched
# Drags in Trackpad mode, each past an edge of what the zoomed picture shows
step drag-right 0.5 u swipe 200 1200 1050 1200 0.6
step drag-right2 0.5 u swipe 200 1200 1050 1200 0.6
step drag-left 0.5 u swipe 1050 1200 200 1200 0.6
step drag-left2 0.5 u swipe 1050 1200 200 1200 0.6
step drag-down 0.5 u swipe 600 700 600 1700 0.6
step drag-down2 0.5 u swipe 600 700 600 1700 0.6
look 3-low
# The keyboard button, at the right end of the Keyboard toolbar
step keyboard-up 2 tap 1113 2388
look 4-keyboard
step above-keyboard 0.5 u swipe 300 700 900 1100 0.6
step above-keyboard2 0.5 u swipe 900 1100 300 700 0.6
call /orientation '{"orientation":"LANDSCAPE"}'
sleep 5
look 5-sideways
call /orientation '{"orientation":"PORTRAIT"}'
sleep 5
look 6-upright
kill "$log_pid"
wait "$log_pid" 2>/dev/null
grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$runs/device.log" >"$runs/$label.log"
python3 journal/2026-12-21-B73-top-refresh-rate/apart.py "$runs/$label.log" "${times[@]}" | tee "$runs/$label.txt"
echo "Stream frames in the same time: $(grep -a -c 'frame on screen' "$runs/$label.log")"
