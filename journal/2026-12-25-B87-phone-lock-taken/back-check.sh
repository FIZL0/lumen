#!/usr/bin/env bash
# B87's live check: a Stream sent to the background (WebDriverAgent's Home) and brought back (its launch) moves again
# within 5 s. Run from the repo root after `KEEP_HOST=1 scripts/iphone-check.sh all`, with the same IPHONE_ME.
# Usage: back-check.sh [SECONDS AWAY ...]   (default: 1 10)
. scripts/iphone-check.sh
set -uo pipefail
trap on_exit EXIT
phone_lock || exit 75
cleanup+=('"$ui" unlock "$me"')
u wake
device_log_start
launch_logged
sleep 5
xy="$(wait_word lumen-test-host)" || exit 1
tap ${xy% *} ${xy#* }
sleep 6
shot _find
[ -z "$(ocr "$shots/_find.png" find computers)" ] || fail "no Stream started"
bad=0
for away in "${@:-1 10}"; do
  for a in $away; do
    shot "back-$a-before"
    u home
    sleep "$a"
    shot "back-$a-away"
    t0=$(date +%s.%N)
    u launch "$bundle"
    sleep 1
    shot "back-$a-1"; t1=$(date +%s.%N)
    sleep 1.2
    shot "back-$a-2"; t2=$(date +%s.%N)
    python3 - "$shots/back-$a-before.png" "$shots/back-$a-1.png" "$shots/back-$a-2.png" "$t0" "$t1" "$t2" <<'PY' || bad=1
import sys
from PIL import Image, ImageChops, ImageStat
before, a, b = (Image.open(p).convert("L") for p in sys.argv[1:4])
t0, t1, t2 = map(float, sys.argv[4:])
# The same desktop as before Home (not the Host list or a box over it), and its xclock's hand moved: the clock's
# place on an upright phone, read off T134's picture.
off = ImageStat.Stat(ImageChops.difference(before, b)).mean[0]
clock = (1030, 940, 1179, 1110)
moved = ImageChops.difference(a.crop(clock), b.crop(clock)).point(lambda v: 255 if v > 60 else 0).getbbox()
print(f"   shots {t1-t0:.1f} s and {t2-t0:.1f} s after the launch: {off:.1f} off the Stream before, clock moved {moved}")
sys.exit(0 if off < 5 and moved and t2 - t0 <= 5 else 1)
PY
  done
done
device_log_stop
[ $bad = 0 ] && echo PASS || { echo FAIL; exit 1; }
