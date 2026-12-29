#!/usr/bin/env bash
# B134: roam-run.sh old|new OUT_DIR: one Stream from the Test host to the T490 with that lumen build, 12 roams
# 15 s apart, and sniff.py on both ends. Uses T181's t490.sh. FAR and NEAR are the access points' BSSIDs.
set -euo pipefail
which="$1" out="$2"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
runner="$HOME/.local/bin/agent-runner"
on() { "$runner" device ssh t490 -- "$1"; }
mkdir -p "$out"
roams=""
for _ in 1 2 3 4 5 6; do roams="$roams $FAR $NEAR"; done
on "cd ~/lumen-t181 && rm -f lumen && cp lumen-$which lumen && rm -rf roam-$which && systemd-run --user --collect --unit=b134-serve ./t490.sh serve $HOST_ADDR:61989"
sleep 8
on "cd ~/lumen-t181 && sudo -n systemd-run --collect --unit=b134-sniff python3 \$PWD/sniff.py wlp0s20f3 61999 200 \$PWD/sniff-$which.log && systemd-run --user --collect --unit=b134-roam ./t490.sh roam roam-$which $roams"
docker run --rm --net container:lumen-test-host-b134 --cap-add NET_RAW -v "$here:/s:ro" python:3-alpine \
  sh -c 'python3 /s/sniff.py eth0 61999 203 /tmp/log && cat /tmp/log' >"$out/host-$which.log"
on "systemctl --user stop b134-serve; systemctl --user is-active b134-roam; cd ~/lumen-t181 && sudo -n chmod a+r sniff-$which.log" || true
"$runner" device copy "t490:lumen-t181/sniff-$which.log" "$out/client-$which.log"
"$runner" device copy "t490:lumen-t181/lumen.log" "$out/lumen-$which.log"
"$runner" device copy "t490:lumen-t181/roam-$which/roam.log" "$out/roam-$which.log"
