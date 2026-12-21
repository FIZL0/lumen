"""How long the picture stood still in a Stream, from lumen's "frame times" lines (one per frame presented).
Usage: python3 gaps.py LOG..."""
import re
import sys
from datetime import datetime

for log in sys.argv[1:]:
    t, end = [], None
    for line in open(log, errors="replace"):
        # lumen's last line of any kind: a picture that never came back stands still until then.
        if m := re.search(r" (2\d{3}-\d\d-\d\dT[\d:]+\.\d{6})\d*Z ", line):
            end = datetime.fromisoformat(m[1])
        m = re.search(r"(2\d{3}-\d\d-\d\dT[\d:]+\.\d{6})\d*Z .*frame times", line)
        if m:
            t.append(datetime.fromisoformat(m[1]))
    if not t:
        print(f"{log}: no frame was presented")
        continue
    shown = len(t)
    t.append(max(end, t[-1]))
    gaps = sorted((((b - a).total_seconds(), (a - t[0]).total_seconds()) for a, b in zip(t, t[1:])), reverse=True)
    still = sum(g for g, _ in gaps if g > 0.5)
    print(f"{log}: {shown} frames in {(t[-1] - t[0]).total_seconds():.1f} s, still for {still:.1f} s;",
          "longest:", ", ".join(f"{g:.2f} s at {at:.1f} s" for g, at in gaps[:4]))
