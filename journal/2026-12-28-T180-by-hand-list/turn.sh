#!/usr/bin/env bash
# T180, B100's check on the iPhone 15 Pro: turning the phone in Trackpad mode leaves the Host's pointer in place, on a
# Host desktop (1280x1024) of another shape than the phone.
# Usage: bash turn.sh   (the phone's lock held and a Stream showing: T157's phone.sh setup, then connect, with the same
# environment; give the lock back with phone.sh unlock). Pictures: target/iphone-check/t180/.
set -u
cd "$(dirname "$0")/../.." || exit 1
pics="$PWD/target/iphone-check/t180"
mkdir -p "$pics"
# shellcheck disable=SC1091
. scripts/iphone-check.sh
[ "$("$ui" state | head -n 1)" = "$me" ] || { echo "the phone's lock is not ours"; exit 75; }

turn() {
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/orientation" \
    -d "{\"orientation\":\"$1\"}" >/dev/null
  sleep 7
}
at=
look() {
  shot _look >/dev/null
  cp "$shots/_look.png" "$pics/$1.png"
  at="$(docker exec -e DISPLAY=:99 "$host_name" xdotool getmouselocation 2>/dev/null | cut -d' ' -f1,2)"
  echo "$1: Host's pointer $at"
}
# near A B: two "x:N y:N" places at most 3 pixels apart each way (a turn rounds)
near() {
  python3 -c 'import re,sys
a, b = ([int(n) for n in re.findall(r"\d+", s)] for s in sys.argv[1:3])
sys.exit(not (len(a) == len(b) == 2 and all(abs(p - q) <= 3 for p, q in zip(a, b))))' "$1" "$2"
}

look 0-start
start="$at"
# One swipe right and down, away from the middle (which stays put on any turn) and short of the desktop's edge.
u swipe 400 900 700 1200 0.5
sleep 2
look 1-upright
upright="$at"
near "$start" "$upright" && { echo "FAIL: the swipe did not move the pointer"; exit 1; }
turn LANDSCAPE
look 2-sideways
python3 -c 'import sys; from PIL import Image; w, h = Image.open(sys.argv[1]).size; sys.exit(w <= h)' "$pics/2-sideways.png" ||
  { echo "FAIL: the phone did not turn"; exit 1; }
sideways="$at"
turn PORTRAIT
look 3-upright-again
near "$upright" "$sideways" && near "$upright" "$at" || { echo "FAIL: the pointer moved with a turn"; exit 1; }
echo "PASS: the pointer stayed in place through both turns"
