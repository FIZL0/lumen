#!/usr/bin/env bash
# B148a: two fingers on the emulator's touchscreen (adb root), in screen pixels of the upright 1080x2400 window:
#   pinch.sh X1 Y1 X2 Y2  TO_X1 TO_Y1 TO_X2 TO_Y2
# Both fingers go down at the first two points and move to the last two: first sideways (the pinch,
# or lumen takes it for a two-finger scroll), then up or down.
set -euo pipefail
adb="${ADB:-$HOME/Android/Sdk/platform-tools/adb}"
dev="$("$adb" shell getevent -pl | tr -d '\r' | awk '/^add device/ {d=$NF} /"virtio_input_multi_touch_1"/ {print d}')"
[ -n "$dev" ] || { echo "pinch.sh: no touchscreen" >&2; exit 1; }
x() { echo $(($1 * 32767 / 1080)); }
y() { echo $(($1 * 32767 / 2400)); }
ev() { echo "sendevent $dev $1 $2 $3"; }
at() { # both fingers, X1 Y1 X2 Y2
  ev 3 47 0; ev 3 53 "$(x "$1")"; ev 3 54 "$(y "$2")"
  ev 3 47 1; ev 3 53 "$(x "$3")"; ev 3 54 "$(y "$4")"
  ev 0 0 0
}
{
  ev 3 47 0; ev 3 57 101; ev 3 53 "$(x "$1")"; ev 3 54 "$(y "$2")"; ev 3 58 500
  ev 3 47 1; ev 3 57 102; ev 3 53 "$(x "$3")"; ev 3 54 "$(y "$4")"; ev 3 58 500
  ev 0 0 0
  for i in $(seq 1 20); do at $(($1 + ($5 - $1) * i / 20)) "$2" $(($3 + ($7 - $3) * i / 20)) "$4"; done
  for i in $(seq 1 20); do at "$5" $(($2 + ($6 - $2) * i / 20)) "$7" $(($4 + ($8 - $4) * i / 20)); done
  ev 3 47 0; ev 3 57 -1; ev 3 47 1; ev 3 57 -1; ev 0 0 0
} | "$adb" shell
