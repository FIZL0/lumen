#!/usr/bin/env bash
# R71, runs on the desktop: run.sh OUT_DIR NAME KBPS PAIRS. One run of t490-r71.sh on the T490 with the probe's
# receiver here. Needs the Test host up and ~/lumen-r71 on the T490 (README.md). HOST_ADDR is this desktop's LAN
# address; FAR and NEAR are the access points' BSSIDs.
set -euo pipefail
out="$1" name="$2" kbps="$3" pairs="$4"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
probe="$here/../2026-12-28-B134-late-frame-requests"
runner="$HOME/.local/bin/agent-runner"
on() { "$runner" device ssh t490 -- "$1"; }
total=$((pairs * 30 + 30))
mkdir -p "$out"
docker run -d --name lumen-r71-probe -p "$HOST_ADDR:61996:61996/udp" -v "$probe:/s:ro" python:3-alpine \
  python3 -u /s/probe.py receive 61996 "$total" >/dev/null
on "systemd-run --user --collect --quiet --unit=r71-run \$HOME/lumen-r71/t490-r71.sh run $name $kbps $HOST_ADDR:61989 61996 $pairs $FAR $NEAR"
sleep "$total"
docker logs lumen-r71-probe >"$out/$name.probe"
docker rm -f lumen-r71-probe >/dev/null
for _ in $(seq 1 30); do
  on "! systemctl --user is-active --quiet r71-run" && break
  sleep 2
done
"$runner" device copy "t490:lumen-r71/$name/roam.log" "$out/$name.roam"
[ "$kbps" = 0 ] || "$runner" device copy "t490:lumen-r71/$name/lumen.log" "$out/$name.lumen"
