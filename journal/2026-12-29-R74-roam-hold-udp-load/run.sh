#!/usr/bin/env bash
# R74, runs on the desktop: run.sh OUT_DIR NAME LOAD PAIRS. One run of t490-r74.sh on the T490 with the probe's
# receiver (and, for a udpN load, load.py's sender at N Mbps) here. NAME is r<round>-<LOAD>; LOAD is none, udp3,
# udp15, udp15m (marked for Wi-Fi's video queue), stream, check or unmarked. Needs the Test host up and ~/lumen-r74 on the T490 (README.md). HOST_ADDR is this
# desktop's LAN address; FAR and NEAR are the access points' BSSIDs.
set -euo pipefail
out="$1" name="$2" load="$3" pairs="$4"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
probe="$here/../2026-12-28-B134-late-frame-requests"
runner="$HOME/.local/bin/agent-runner"
on() { "$runner" device ssh t490 -- "$1"; }
total=$((pairs * 30 + 30))
mkdir -p "$out"
docker run -d --name lumen-r74-probe -p "$HOST_ADDR:61996:61996/udp" -v "$probe:/s:ro" python:3-alpine \
  python3 -u /s/probe.py receive 61996 "$total" >/dev/null
kind="$load"
case "$load" in
udp*)
  kind=udp
  mbps="${load#udp}" tos=0
  case "$mbps" in *m) mbps="${mbps%m}" tos=0xa0 ;; esac
  docker run -d --name lumen-r74-load -p "$HOST_ADDR:61997:61997/udp" -v "$here:/s:ro" python:3-alpine \
    python3 -u /s/load.py send 61997 "$mbps" "$total" "$tos" >/dev/null
  ;;
esac
on "systemd-run --user --collect --quiet --unit=r74-run \$HOME/lumen-r74/t490-r74.sh run $name $kind $HOST_ADDR 61996 61997 $pairs $FAR $NEAR"
sleep "$total"
docker logs lumen-r74-probe >"$out/$name.probe"
docker rm -f lumen-r74-probe >/dev/null
if [ "$kind" = udp ]; then
  docker logs lumen-r74-load >"$out/$name.sent" 2>&1
  docker rm -f lumen-r74-load >/dev/null
fi
for _ in $(seq 1 30); do
  on "! systemctl --user is-active --quiet r74-run" && break
  sleep 2
done
"$runner" device copy "t490:lumen-r74/$name/roam.log" "$out/$name.roam"
case "$kind" in
udp) "$runner" device copy "t490:lumen-r74/$name/load.log" "$out/$name.load" ;;
stream | check | unmarked) "$runner" device copy "t490:lumen-r74/$name/lumen.log" "$out/$name.lumen" ;;
esac
