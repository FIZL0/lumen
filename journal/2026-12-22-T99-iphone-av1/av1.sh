#!/usr/bin/env bash
# T99: drive the iPhone 15 Pro by hand for an AV1 Stream, one step per call.
# Needs the phone's lock (IPHONE_ME=ID, `av1.sh lock`), lumen installed and paired by
# `iphone-check.sh host` + `phone` (KEEP_HOST=1, TEST_HOST_ENCODER=vaapi, TEST_HOST_BIND=<LAN address>).
#   av1.sh lock | unlock
#   av1.sh launch            start lumen with LUMEN_LOG=debug, and the device log into target/t99/device.log
#   av1.sh terminate         stop lumen and the device log; lumen's own lines go to target/t99/lumen.log
#   av1.sh shot NAME         a screenshot into target/t99/NAME.png
#   av1.sh tap X Y           screenshot pixels (1179x2556 upright)
#   av1.sh find WORD [N]     where WORD is on a fresh screenshot ("x y")
#   av1.sh scroll            drag the page up by about half a screen
#   av1.sh stats             three fingers swipe up: steps the Stats overlay
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
. scripts/iphone-check.sh
runs="$root/target/t99"; mkdir -p "$runs"

app() { # app launch|terminate
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/wda/apps/$1" \
    -d "{\"bundleId\":\"$bundle\",\"environment\":{\"LUMEN_LOG\":\"debug\"}}" >/dev/null
}

# Every step but lock drives the phone: refuse unless this task holds its lock.
if [ "$1" != lock ] && [ "$(cat "${XDG_RUNTIME_DIR:-/tmp}/ifizbox-15-ui.lock/owner" 2>/dev/null)" != "$me" ]; then
  fail "the phone's lock is not held by $me: run av1.sh lock first"
fi

case "$1" in
  lock) "$ui" lock "$me" ;;
  unlock) "$ui" unlock "$me" ;;
  launch)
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
    grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$runs/device.log" >"$runs/lumen.log" || true
    wc -l "$runs/lumen.log"
    ;;
  shot) (cd "$rig" && timeout 30 ios --udid="$udid" screenshot --output="$runs/$2.png" >/dev/null 2>&1) &&
    echo "$runs/$2.png" ;;
  tap) tap "$2" "$3" ;;
  find) shot _find >/dev/null; ocr "$shots/_find.png" find "${@:2}" ;;
  scroll) u swipe 589 1800 589 900 0.5 ;;
  stats)
    python3 - <<'PY' | wda -X POST -H 'Content-Type: application/json' -d @- \
      "http://127.0.0.1:8100/session/$(wda_sid)/actions" >/dev/null
import json
def finger(n):
    x = 100 + 90 * n
    return {"type": "pointer", "id": f"f{n}", "parameters": {"pointerType": "touch"}, "actions": [
        {"type": "pointerMove", "duration": 0, "x": x, "y": 600}, {"type": "pointerDown"},
        {"type": "pointerMove", "duration": 300, "x": x, "y": 300}, {"type": "pointerUp"}]}
print(json.dumps({"actions": [finger(n) for n in range(3)]}))
PY
    ;;
  *) echo "usage: $0 lock|unlock|launch|terminate|shot NAME|tap X Y|find WORD [N]|scroll|stats" >&2; exit 2 ;;
esac
