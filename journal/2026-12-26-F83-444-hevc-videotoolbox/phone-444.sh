#!/usr/bin/env bash
# F83: a 4:4:4 HEVC Stream on the iPhone 15 Pro, one step per call (T99's av1.sh, with the coloured text and a pinch).
# Needs a signed IPA (scripts/iphone-check.sh build, sign), IPHONE_ME, TEST_HOST_BIND=<LAN address>, and this
# worktree's Test host with `hevc_mode = 2` (docs/test-host.md). Pictures and logs: target/f83/.
#   phone-444.sh lock | unlock | setup (install, pair, stream once) | launch | terminate | shot NAME | tap X Y
#   phone-444.sh find WORD [N] | scroll | stats | pinch CX CY R1 R2 | text (coloured text on the Host)
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
real="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
# shellcheck disable=SC1091
. scripts/iphone-check.sh
runs="$root/target/f83"; mkdir -p "$runs"

app() { # app launch|terminate
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/wda/apps/$1" \
    -d "{\"bundleId\":\"$bundle\",\"environment\":{\"LUMEN_LOG\":\"debug\"}}" >/dev/null
}
# fingers JSON: post touches ([[x1,y1,x2,y2],...] in points) that move together
fingers() {
  python3 - "$1" <<'PY' | wda -X POST -H 'Content-Type: application/json' -d @- \
    "http://127.0.0.1:8100/session/$(wda_sid)/actions" >/dev/null
import json, sys
def finger(n, p):
    return {"type": "pointer", "id": f"f{n}", "parameters": {"pointerType": "touch"}, "actions": [
        {"type": "pointerMove", "duration": 0, "x": p[0], "y": p[1]}, {"type": "pointerDown"},
        {"type": "pointerMove", "duration": 400, "x": p[2], "y": p[3]}, {"type": "pointerUp"}]}
print(json.dumps({"actions": [finger(n, p) for n, p in enumerate(json.loads(sys.argv[1]))]}))
PY
}

if [ "$1" != lock ] && [ "$1" != text ] &&
  [ "$(cat "${XDG_RUNTIME_DIR:-/tmp}/ifizbox-15-ui.lock/owner" 2>/dev/null)" != "$me" ]; then
  fail "the phone's lock is not held by $me: run the lock step first"
fi

case "$1" in
  lock) AGENT_SLOT='' "$real" lock "$me" ;;
  unlock) "$real" unlock "$me" ;;
  setup)
    # iphone-check.sh gives the lock back when it ends; keep it, and only close the apps.
    printf '#!/bin/sh\n[ "$1" = unlock ] && exec "%s" "$2" tidy\nexec "%s" "$@"\n' "$real" "$real" >"$runs/ui.sh"
    chmod +x "$runs/ui.sh"
    IPHONE_UI="$runs/ui.sh" scripts/iphone-check.sh phone
    ;;
  launch)
    u wake
    [ -n "$(wda_sid)" ] || wda -X POST -H 'Content-Type: application/json' -d '{"capabilities":{}}' \
      http://127.0.0.1:8100/session >/dev/null
    (cd "$rig" && exec ios --udid="$udid" syslog --nojson >"$runs/device.log" 2>/dev/null) &
    echo $! >"$runs/syslog.pid"
    app launch
    ;;
  terminate)
    app terminate
    [ -f "$runs/syslog.pid" ] && kill "$(cat "$runs/syslog.pid")" 2>/dev/null
    rm -f "$runs/syslog.pid"
    grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$runs/device.log" >"$runs/lumen-${2:-run}.log" || true
    wc -l "$runs/lumen-${2:-run}.log"
    ;;
  shot) (cd "$rig" && timeout 30 ios --udid="$udid" screenshot --output="$runs/$2.png" >/dev/null 2>&1) &&
    echo "$runs/$2.png" ;;
  tap) tap "$2" "$3" ;;
  find) shot _find >/dev/null; ocr "$shots/_find.png" find "${@:2}" ;;
  scroll) u swipe 589 1800 589 900 0.5 ;;
  stats) fingers '[[100,600,100,300],[190,600,190,300],[280,600,280,300]]' ;;
  pinch) # screenshot pixels: around CX CY, from R1 to R2 off it
    fingers "[[$((($2 - $4) / 3)),$(($3 / 3)),$((($2 - $5) / 3)),$(($3 / 3))],[$((($2 + $4) / 3)),$(($3 / 3)),$((($2 + $5) / 3)),$(($3 / 3))]]" ;;
  text)
    docker exec -d -e DISPLAY=:99 "$host_name" xterm -T lumen-colours -geometry 72x14+900+560 -bg white -fg black \
      -fa 'DejaVu Sans Mono' -fs 10 -e sh -c '
for c in 31 32 34 35 36 33; do
  printf "\033[%sm" "$c"
  echo "The quick brown fox jumps over the lazy dog 0123456789 ilI|/\\"
  printf "\033[1m"
  echo "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG #@%%&*()[]{}<>"
  printf "\033[0m"
done
exec sleep infinity'
    ;;
  *) sed -n 2,7p "$0" >&2; exit 2 ;;
esac
