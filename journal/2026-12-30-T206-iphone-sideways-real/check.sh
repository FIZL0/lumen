#!/usr/bin/env bash
# T206 on the iPhone 15 Pro: held sideways with the Soft keyboard hidden, does the Host's desktop end above the docked
# Keyboard toolbar? Run one step at a time and look at the pictures (target/iphone-check/shots/).
# Usage: IPHONE_ME=T206 TEST_HOST_BIND=<LAN address> TEST_HOST_NAME=lumen-test-host-t206 TEST_HOST_PORT=55989 \
#          bash check.sh host|lock|phone|marker|relaunch|tap X Y|shot NAME|turn PORTRAIT|turn LANDSCAPE|unlock|down
# Needs scripts/iphone-check.sh build and sign first, right before the check: another task may have left another
# IPA in target/ (it happened here). `phone` needs the phone upright, so `turn PORTRAIT` first. `phone` is that
# script's own phone step (fresh install, Pairing, Stream, typing); it leaves the Soft keyboard up, so `relaunch`
# after it, then tap the Host's row.
set -u
cd "$(dirname "$0")/../.." || exit 1
step="${1:?a step}"
shift
# shellcheck disable=SC1091
. scripts/iphone-check.sh

case "$step" in
  host) host; exit ;;
  down) host_down; exit ;;
  marker)
    # A red window along the desktop's bottom edge, to see where the desktop ends.
    docker exec -d -e DISPLAY=:99 "$host_name" xterm -T lumen-bottom -geometry 300x3+0-0 -bg red -fg white \
      -e sh -c 'printf "BOTTOM OF THE HOST DESKTOP"; sleep 3600'
    exit ;;
  lock) phone_lock; exit ;;
esac
[ "$("$ui" state 2>/dev/null | head -n 1)" = "$me" ] || { echo "the phone's lock is not ours"; exit 75; }

case "$step" in
  phone) phone ;;
  relaunch)
    sid="$(wda_session)" || exit 1
    wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$sid/wda/apps/terminate" \
      -d "{\"bundleId\":\"$bundle\"}"
    launch_logged
    sleep 5
    shot t206-hosts
    ;;
  shot) shot "t206-$1" ;;
  tap) tap "$1" "$2" ;;
  turn)
    sid="$(wda_session)" || exit 1
    wda -X POST -H 'Content-Type: application/json' "http://127.0.0.1:8100/session/$sid/orientation" \
      -d "{\"orientation\":\"$1\"}"
    ;;
  unlock) "$ui" unlock "$me" ;;
  *) echo "no step $step"; exit 2 ;;
esac
