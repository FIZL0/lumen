#!/usr/bin/env bash
# B133: roam-run.sh LABEL OUT_DIR: one Stream from the Test host (container base port 61989) to the T490 with
# ~/lumen-t181/lumen-LABEL, and 12 roams 15 s apart. Uses T181's t490.sh. FAR and NEAR are the access points' BSSIDs,
# HOST_ADDR is the Test host's LAN address. Prints how often the bitrate was lowered.
set -euo pipefail
which="$1" out="$2"
runner="$HOME/.local/bin/agent-runner"
on() { "$runner" device ssh t490 -- "$1"; }
mkdir -p "$out"
roams=""
for _ in 1 2 3 4 5 6; do roams="$roams $FAR $NEAR"; done
on "cd ~/lumen-t181 && rm -f lumen && cp lumen-$which lumen && systemd-run --user --collect --unit=b133-serve ./t490.sh serve $HOST_ADDR:61989"
sleep 8
on "cd ~/lumen-t181 && systemd-run --user --collect --unit=b133-roam ./t490.sh roam roam-$which $roams"
sleep 190
on "systemctl --user stop b133-serve" || true
"$runner" device copy "t490:lumen-t181/lumen.log" "$out/lumen-$which.log"
"$runner" device copy "t490:lumen-t181/roam-$which/roam.log" "$out/roam-$which.log"
echo "$which: bitrate lowered $(grep -c 'at a lower bitrate' "$out/lumen-$which.log" || true) times"
