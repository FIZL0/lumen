"""How long the picture stood still in a Stream, from lumen's "frame times" lines (one per frame presented).
Usage: python3 gaps.py LOG..."""
import re
import sys
from datetime import datetime

for log in sys.argv[1:]:
    t = []
    for line in open(log, errors="replace"):
        m = re.search(r"(2\d{3}-\d\d-\d\dT[\d:]+\.\d{6})\d*Z .*frame times", line)
        if m:
            t.append(datetime.fromisoformat(m[1]))
    gaps = sorted((((b - a).total_seconds(), (a - t[0]).total_seconds()) for a, b in zip(t, t[1:])), reverse=True)
    still = sum(g for g, _ in gaps if g > 0.5)
    print(f"{log}: {len(t)} frames in {(t[-1] - t[0]).total_seconds():.1f} s, still for {still:.1f} s;",
          "longest:", ", ".join(f"{g:.2f} s at {at:.1f} s" for g, at in gaps[:4]))
