#!/usr/bin/env bash
# One measured Stream on the iPhone 15 Pro, for B41. Needs the phone's lock (ui-15.sh lock ID, IPHONE_ME=ID), a
# signed IPA in target/iphone-check and a running Test host (docs/iphone.md, docs/test-host.md).
#   phone-run.sh install ADDRESS:PORT   install the signed IPA fresh, add the Host, pair, start its busy terminal
#   phone-run.sh run LABEL [SECS]       launch lumen, stream SECS (default 60), end; log in target/b41/LABEL.log
#   phone-run.sh touch LABEL            the same with a finger moving for 8 s; only those seconds are read
# LUMEN_DRAW is passed on to lumen: the experiment builds of B41 read it, the final one does not.
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
. scripts/iphone-check.sh
runs="$root/target/b41"; mkdir -p "$runs"
curl -sf -m 4 http://127.0.0.1:8100/status >/dev/null || fail "WebDriverAgent is down: ios kill com.ryha.wda.xctrunner, then ui-15.sh ID up"

app() { # app launch|terminate
  local sid; sid="$(wda_sid)"
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$sid/wda/apps/$1" \
    -d "{\"bundleId\":\"$bundle\",\"environment\":{\"LUMEN_LOG\":\"debug\",\"LUMEN_DRAW\":\"${LUMEN_DRAW:-paced}\"}}" >/dev/null
}

case "$1" in
  install)
    u wake
    (cd "$rig" && timeout 60 ios --udid="$udid" uninstall "$bundle" >/dev/null 2>&1)
    u install "$out/Lumen-signed.ipa" --as-is || fail "install"
    [ -n "$(wda_sid)" ] || wda -X POST -H 'Content-Type: application/json' -d '{"capabilities":{}}' \
      http://127.0.0.1:8100/session >/dev/null
    app launch; sleep 3; alert_accept; sleep 3
    xy="$(wait_word Add)"; tap $xy; sleep 2
    wait_word Address >/dev/null; u type "$2"; sleep 1
    xy="$(wait_word Pair)"; tap $xy
    # The same PIN twice: the sheet slides in, and one read on the way can be wrong.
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
    docker exec -d -e DISPLAY=:99 lumen-test-host xterm -geometry 200x60+0+0 -fs 10 -e \
      sh -c 'while :; do head -c 3000 /dev/urandom | base64; sleep 0.016; done'
    ;;
  run|touch)
    log="$runs/$2.log"
    (cd "$rig" && exec ios --udid="$udid" syslog --nojson >"$runs/device.log" 2>/dev/null) & pid=$!
    app launch
    xy="$(wait_word lumen-test-host)"; tap $xy
    if [ "$1" = touch ]; then
      sleep 5; from="$(date -u +%H:%M:%S)"; u swipe 400 900 800 1900 8; to="$(date -u +%H:%M:%S)"
    else
      sleep $((${3:-60} + 4))
    fi
    shot "$2"
    app terminate; sleep 1
    kill "$pid"; wait "$pid" 2>/dev/null
    grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$runs/device.log" >"$log"
    if [ "$1" = touch ]; then
      awk -v from="$from" -v to="$to" 'match($0, /T[0-9:.]+Z/) { t = substr($0, RSTART + 1, 8); if (t > from && t < to) print }' \
        "$log" >"$runs/touch-$2.log"
      log="$runs/touch-$2.log"; set -- "$1" "touch $2"
    fi
    python3 journal/2026-12-21-B38b-stream-lag/stages.py "$log" "$2"
    python3 journal/2026-12-21-B41-draw-on-arrival/screen.py "$log"
    ;;
esac
