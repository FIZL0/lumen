#!/usr/bin/env bash
# T152: on the iPhone, a Stream the person ended, the Host gone right after, the Host list left open: the Host's row must
# turn online with no tap on Look again (B95). Run from anywhere; needs target/iphone-check/Lumen-signed.ipa
# (scripts/iphone-check.sh build, then sign), IPHONE_ME and, for the LAN, TEST_HOST_BIND, as scripts/iphone-check.sh.
# One hold of the phone: `iphone-check.sh host` and `phone` (install, add, pair, Stream), then two cases:
#   restart  End, then the Test host is killed and started again at once
#   hang     the Test host freezes as the Stream ends, dies 10 s later and is back about 20 s after that (as in B95's report)
# After End the script only takes screenshots: it never touches the phone. Pictures and times: target/iphone-check/t152/.
# SKIP_SETUP=1: lumen is installed and paired already, and the Test host is up.
# Exit 0 when the row was Offline and then online in the hang case, and online at the end of the restart case.
set -u
cd "$(dirname "$0")/../.." || exit 1
real="${IPHONE_UI:-$HOME/repos/iFizBox/tools/ui-15.sh}"
owner="lumen-$IPHONE_ME"
wrap="$(mktemp -d)"
# The phone driver, but giving the lock back only closes the apps and turns the screen off.
cat >"$wrap/ui.sh" <<SH
#!/bin/sh
[ "\$1" = unlock ] && exec "$real" "\$2" tidy
exec "$real" "\$@"
SH
chmod +x "$wrap/ui.sh"
AGENT_SLOT='' "$real" lock "$owner" || { rm -r "$wrap"; exit 75; }
trap 'device_log_stop 2>/dev/null; "$real" unlock "$owner"; rm -r "$wrap"' EXIT
export IPHONE_UI="$wrap/ui.sh"
if [ "${SKIP_SETUP:-0}" != 1 ]; then
  scripts/iphone-check.sh host || exit 1
  scripts/iphone-check.sh phone || exit 1
fi

# The helpers: tap, shot, ocr, wait_word, u, launch_logged, device_log_start. `fail` exits, and the trap cleans up.
# shellcheck disable=SC1091
. scripts/iphone-check.sh
trap 'device_log_stop; docker start "$host_name" >/dev/null 2>&1; "$real" unlock "$owner"; rm -r "$wrap"' EXIT
pics="$out/t152"
mkdir -p "$pics"
port="$(sed -n 's/^TEST_HOST_PORT=//p' scripts/test-host/state/host.env)"
now() { date +%T; }
answers() { curl -fs -m 2 -o /dev/null "http://127.0.0.1:$port/serverinfo"; }
# row NAME: a screenshot kept as NAME; prints offline, online or other (no Host list on the screen)
row() {
  shot _row >/dev/null
  cp "$shots/_row.png" "$pics/$1.png"
  if [ -n "$(ocr "$shots/_row.png" find Offline)" ] || [ -n "$(ocr "$shots/_row.png" find Wake)" ]; then echo offline
  elif [ -n "$(ocr "$shots/_row.png" find lumen-test-host)" ]; then echo online
  else echo other; fi
}

# case_run NAME
case_run() {
  local name="$1" xy seen_offline=0 state i up_at=
  say "case $name: Connect"
  xy="$(wait_word lumen-test-host)" || return 1
  tap ${xy% *} ${xy#* }
  sleep 10
  [ "$(row "$name-1-stream")" = other ] || { echo "no Stream in case $name"; return 1; }
  u swipe 3 1300 600 1300 0.3
  xy="$(wait_word End)" || return 1
  tap ${xy% *} ${xy#* }
  sleep 1
  shot _find >/dev/null
  cp "$shots/_find.png" "$pics/$name-2-end-confirm.png"
  # The popup's red End, on the left: the last "End" on the screen ("End the Stream?" is above it).
  xy=
  for i in 1 2 3 4; do
    local at
    at="$(ocr "$shots/_find.png" find End "$i")"
    [ -n "$at" ] && xy="$at"
  done
  [ -n "$xy" ] || { echo "no End confirm in case $name"; return 1; }
  if [ "$name" = hang ]; then docker pause "$host_name" >/dev/null; fi
  tap ${xy% *} ${xy#* }
  echo "   $(now) End tapped; the phone is not touched from here on"
  if [ "$name" = hang ]; then
    sleep 10
    docker kill "$host_name" >/dev/null
    echo "   $(now) the Test host is dead"
    sleep 5
    for i in 1 2 3; do
      state="$(row "$name-3-down-$i")"
      echo "   $(now) row: $state"
      [ "$state" = offline ] && seen_offline=1
      sleep 4
    done
  else
    docker kill "$host_name" >/dev/null
  fi
  docker start "$host_name" >/dev/null
  echo "   $(now) the Test host is started again"
  for i in $(seq 1 25); do
    if [ -z "$up_at" ] && answers; then up_at=$SECONDS; echo "   $(now) it answers serverinfo"; fi
    state="$(row "$name-4-back-$(printf %02d "$i")")"
    echo "   $(now) row: $state"
    [ "$state" = offline ] && seen_offline=1
    [ -n "$up_at" ] && [ "$state" = online ] && break
    [ -n "$up_at" ] && [ $((SECONDS - up_at)) -gt 40 ] && break
    sleep 1
  done
  # Online must last: the row before the Host went away said online too.
  sleep 8
  state="$(row "$name-5-end")"
  echo "   $(now) row at the end: $state (Offline seen: $seen_offline)"
  [ "$state" = online ] || return 1
  [ "$name" = restart ] || [ "$seen_offline" = 1 ]
}

u wake
device_log_start
launch_logged
sleep 6
result=0
for c in ${CASES:-restart hang}; do
  if case_run "$c"; then echo "PASS $c"; else echo "FAIL $c"; result=1; fi
done
exit $result
