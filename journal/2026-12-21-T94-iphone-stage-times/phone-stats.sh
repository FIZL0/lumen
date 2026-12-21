#!/usr/bin/env bash
# T94: one measured Stream on the iPhone 15 Pro, with the stats stepped to Full on the phone by hand gestures.
# Needs the phone's lock (ui-15.sh lock ID, IPHONE_ME=ID), a signed IPA in target/iphone-check (iphone-check.sh
# build and sign) and this worktree's Test host (iphone-check.sh host, with the same TEST_HOST_NAME and _PORT).
#   phone-stats.sh install       install the signed IPA fresh, add the Host, pair, start its busy terminal
#   phone-stats.sh run [SECS]    stream SECS (default 60) and read the log and a screenshot of the Full stats
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
. scripts/iphone-check.sh
runs="$root/target/t94"; mkdir -p "$runs"
curl -sf -m 4 http://127.0.0.1:8100/status >/dev/null || fail "WebDriverAgent is down (docs/iphone.md, Gotchas)"

app() { # app launch|terminate
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/wda/apps/$1" \
    -d "{\"bundleId\":\"$bundle\",\"environment\":{\"LUMEN_LOG\":\"debug\"}}" >/dev/null
}
three_up() { # three fingers swipe up: steps the Stats overlay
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
}

case "$1" in
  install)
    . scripts/test-host/state/host.env
    u wake
    (cd "$rig" && timeout 60 ios --udid="$udid" uninstall "$bundle" >/dev/null 2>&1)
    u install "$out/Lumen-signed.ipa" --as-is || fail "install"
    [ -n "$(wda_sid)" ] || wda -X POST -H 'Content-Type: application/json' -d '{"capabilities":{}}' \
      http://127.0.0.1:8100/session >/dev/null
    app launch; sleep 3; alert_accept; sleep 3
    xy="$(wait_word Add)"; tap $xy; sleep 2
    wait_word Address >/dev/null; u type "$(cat "$out/host-address"):$TEST_HOST_PORT"; sleep 1
    xy="$(wait_word Pair)"; tap $xy
    # The same PIN twice: the sheet slides in, and one read on the way can be wrong (B41).
    pin= last=
    for _ in $(seq 1 10); do
      sleep 1; shot pin >/dev/null; pin="$(ocr "$shots/pin.png" pin)"
      [ -n "$pin" ] && [ "$pin" = "$last" ] && break
      last="$pin"
    done
    [ -n "$pin" ] || fail "no PIN on the phone"
    scripts/test-host/pin.sh "$pin" >/dev/null || fail "pairing"
    wait_word Paired >/dev/null
    app terminate
    docker exec -d -e DISPLAY=:99 "$host_name" xterm -geometry 200x60+0+0 -fs 10 -e \
      sh -c 'while :; do head -c 3000 /dev/urandom | base64; sleep 0.016; done'
    ;;
  run)
    (cd "$rig" && exec ios --udid="$udid" syslog --nojson >"$runs/device.log" 2>/dev/null) & pid=$!
    app launch
    xy="$(wait_word lumen-test-host)"; tap $xy
    sleep 5
    three_up; sleep 1; three_up; sleep 2   # Off, One line, Full
    (cd "$rig" && ios --udid="$udid" screenshot --output="$runs/full-start.png" >/dev/null 2>&1)
    sleep "${2:-60}"
    (cd "$rig" && ios --udid="$udid" screenshot --output="$runs/full-end.png" >/dev/null 2>&1)
    app terminate; sleep 1
    kill "$pid"; wait "$pid" 2>/dev/null
    grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$runs/device.log" >"$runs/lumen.log"
    python3 journal/2026-12-21-B38b-stream-lag/stages.py "$runs/lumen.log" "T94"
    python3 journal/2026-12-21-B41-draw-on-arrival/screen.py "$runs/lumen.log"
    ;;
  *) echo "usage: $0 install | run [SECS]" >&2; exit 2 ;;
esac
