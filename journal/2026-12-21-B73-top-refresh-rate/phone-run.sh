#!/usr/bin/env bash
# B73's measurements on the iPhone 15 Pro. Needs the phone's lock (ui-15.sh lock ID, IPHONE_ME=ID), signed IPAs in
# target/b73 and a running Test host (docs/iphone.md). Low Power Mode must be off.
#   phone-run.sh pair IPA ADDRESS:PORT   install fresh, add the Host, pair, start its busy terminal
#   phone-run.sh over IPA                install over the one there (the pairing stays)
#   phone-run.sh screens LABEL           Settings slides in, is dragged, slides out, then 6 s idle
#   phone-run.sh stream LABEL [SECS]     a Stream of SECS (default 60)
# LUMEN_DRAW is passed on to lumen: only B73's experiment build reads it ("quiet": a Stream asks for no rate).
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit 1
here73="$(dirname "$(readlink -f "$0")")"
. scripts/iphone-check.sh
set +e
runs="$root/target/b73"; mkdir -p "$runs"
curl -sf -m 4 http://127.0.0.1:8100/status >/dev/null || fail "WebDriverAgent is down: ui-15.sh ID up"
app() { # app launch|terminate
  wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$(wda_sid)/wda/apps/$1" \
    -d "{\"bundleId\":\"$bundle\",\"environment\":{\"LUMEN_LOG\":\"debug\",\"LUMEN_DRAW\":\"${LUMEN_DRAW:-paced}\"}}" >/dev/null
}
log_start() { (cd "$rig" && exec ios --udid="$udid" syslog --nojson >"$runs/device.log" 2>/dev/null) & pid=$!; }
log_stop() {
  sleep 1; kill "$pid"; wait "$pid" 2>/dev/null
  grep -a -E ' Lumen(\([^)]*\))?\[[0-9]+\]' "$runs/device.log" >"$1"
}
now() { date -u +%H:%M:%S.%3N; }
case "$1" in
  pair)
    u wake
    (cd "$rig" && timeout 60 ios --udid="$udid" uninstall "$bundle" >/dev/null 2>&1)
    u install "$2" --as-is || fail install
    [ -n "$(wda_sid)" ] || wda -X POST -H 'Content-Type: application/json' -d '{"capabilities":{}}' \
      http://127.0.0.1:8100/session >/dev/null
    app launch; sleep 3; alert_accept; sleep 3
    tap $(wait_word Add); sleep 2
    wait_word Address >/dev/null; u type "$3"; sleep 1
    tap $(wait_word Pair)
    pin= last=
    for _ in $(seq 1 10); do # the same PIN twice: one read while the sheet slides can be wrong
      sleep 1; shot pin >/dev/null; pin="$(ocr "$shots/pin.png" pin)"
      [ -n "$pin" ] && [ "$pin" = "$last" ] && break
      last="$pin"
    done
    [ -n "$pin" ] || fail "no PIN on the phone"
    scripts/test-host/pin.sh "$pin" >/dev/null || fail pairing
    wait_word Paired >/dev/null
    app terminate
    docker exec -d -e DISPLAY=:99 "$host_name" xterm -geometry 200x60+0+0 -fs 10 -e \
      sh -c 'while :; do head -c 3000 /dev/urandom | base64; sleep 0.016; done'
    ;;
  over) u install "$2" --as-is ;;
  screens)
    # Screenshot pixels: the gear and Back are both at the bar's left end. Drags go down the labels' side.
    log_start; app launch; sleep 5
    a="$(now)"; tap 81 240; sleep 2; b="$(now)"; shot "$2-settings"
    c="$(now)"; u swipe 150 2200 150 900 1; u swipe 150 900 150 2200 1; sleep 1; d="$(now)"
    e="$(now)"; tap 105 240; sleep 2; f="$(now)"; shot "$2-list"
    sleep 3; g="$(now)"; sleep 6; h="$(now)"
    app terminate; log_stop "$runs/$2.log"
    echo "settings $a $b  scroll $c $d  back $e $f  idle $g $h" | tee "$runs/$2.times"
    python3 "$here73/apart.py" "$runs/$2.log" settings "$a" "$b" scroll "$c" "$d" back "$e" "$f" idle "$g" "$h"
    ;;
  stream)
    log_start; app launch; tap $(wait_word lumen-test-host)
    sleep $((${3:-60} + 4)); shot "$2"
    app terminate; log_stop "$runs/$2.log"
    python3 journal/2026-12-21-B38b-stream-lag/stages.py "$runs/$2.log" "$2"
    python3 journal/2026-12-21-B41-draw-on-arrival/screen.py "$runs/$2.log"
    ;;
esac
