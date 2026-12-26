#!/usr/bin/env bash
# B87's live check: a Stream sent to the background (WebDriverAgent's Home) and brought back (its launch) moves again
# within 5 s. Run from the repo root after `KEEP_HOST=1 scripts/iphone-check.sh all`, with the same IPHONE_ME.
# Usage: back-check.sh [SECONDS AWAY ...]   (default: 1 10)
. scripts/iphone-check.sh
set -uo pipefail
trap '"$ui" unlock "$me"' EXIT
phone_lock || exit 75
u wake
device_log_start
launch_logged
sleep 5
xy="$(wait_word lumen-test-host)" || exit 1
tap ${xy% *} ${xy#* }
sleep 6
bad=0
for away in "${@:-1 10}"; do
  for a in $away; do
    shot "back-$a-before"
    u home
    sleep "$a"
    shot "back-$a-away"
    u launch "$bundle"
    t0=$(date +%s.%N)
    sleep 2
    shot "back-$a-1"; t1=$(date +%s.%N)
    sleep 1.2
    shot "back-$a-2"; t2=$(date +%s.%N)
    python3 - "$shots/back-$a-1.png" "$shots/back-$a-2.png" "$t0" "$t1" "$t2" <<'PY' || bad=1
import sys
from PIL import Image, ImageChops, ImageStat
# without the status bar's strip, whose clock is not the Stream
a, b = (Image.open(p).convert("L") for p in sys.argv[1:3])
box = (0, 200, a.width, 2300)
a, b = a.crop(box), b.crop(box)
t0, t1, t2 = map(float, sys.argv[3:])
spread = ImageStat.Stat(b).stddev[0]
changed = ImageChops.difference(a, b).getbbox()
print(f"   shots {t1-t0:.1f} s and {t2-t0:.1f} s after the return: spread {spread:.1f}, changed {changed}")
sys.exit(0 if spread > 10 and changed and t2 - t0 <= 5 else 1)
PY
  done
done
device_log_stop
[ $bad = 0 ] && echo PASS || { echo FAIL; exit 1; }
