#!/usr/bin/env bash
# T96: one Stream with the permissions MASK. Before it: scripts/apollo-host/up.sh, T58's `apollo.sh setup` (the probe
# window) and `LUMEN_LOG=debug scripts/app-user.sh start apollo`, with lumen on its Host list. It connects, types,
# clicks, copies both ways, tries Paste as typing, and prints what Windows got; pictures go to target/t96/NAME-*.png.
# Usage: round.sh NAME MASK
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
app="$root/scripts/app-user.sh"
host="$root/journal/2026-12-28-T58-apollo-checks/apollo.sh"
name="$1"
out="$root/target/t96"
mkdir -p "$out"
lines="$(wc -l <"$root/target/app-user/lumen.log")"
shot() { "$app" shot "$out/$name-$1.png" >/dev/null; }
state() { sleep 1.5; echo "-- $1"; "$host" state | jq -c '{text, clipboard, touch, mouse}'; }

"$here/perm.sh" lumen-app-user "$2"
"$host" setclip "host-before-$name"
"$host" clear
state "before"
"$app" clipboard set "local-$name"
"$app" input click:840,105
sleep 4 # the picture is there after about 3 s, and the notice goes about 7 s after the click
shot notice
"$app" input click:320,330 wait:500 "type:typed-$name" wait:500 click:320,505 wait:900 click:320,505
state "after connecting with local-$name copied here, typing typed-$name and two clicks on the pad"
"$app" input down:ctrl down:alt down:shift wait:1500
shot sheet
"$app" input up:shift up:alt up:ctrl wait:500 click:320,330
"$app" input key:ctrl+alt+shift+v wait:1500
shot paste
state "after Paste as typing"
"$host" setclip "host-copied-$name"
sleep 1
"$app" input key:ctrl+c wait:2500
echo "-- clipboard here after a copy on the Host: $("$app" clipboard get)"
"$app" input key:ctrl+alt+shift+q wait:4000
shot end
echo "-- lumen.log"
tail -n "+$((lines + 1))" "$root/target/app-user/lumen.log" | grep -v -E 'touch: tick|frame_times' |
  grep -E 'does not let|clipboard|Paste|refus|HTTP 40|WARN|ERROR' | cut -c1-220 || true
