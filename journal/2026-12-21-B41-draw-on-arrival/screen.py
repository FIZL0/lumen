"""How long the frames took to reach the screen (Metal's presentedTime), from lumen's "frame on screen" lines.
Usage: python3 screen.py LOG. all: first packet to the screen; wait: present to the screen; told: the screen to
lumen hearing of it. The first 60 frames are left out, as in B38b's stages.py."""
import re
import sys

rows, dropped = [], 0
for line in open(sys.argv[1], errors="replace"):
    line = re.sub(r"\x1b\[[0-9;]*m", "", line)
    dropped += "frame dropped by the screen" in line
    if "frame on screen" in line:
        rows.append({k: float(v) for k, v in re.findall(r"(wait|all|told)=([0-9.e-]+)", line)})
rows = rows[60:]
print(f"on screen: {len(rows)} frames, {dropped} dropped")
for k in ("wait", "told", "all"):
    v = sorted(r[k] for r in rows if k in r)
    if v:
        print(f"  {k:8} median {v[len(v) // 2]:7.2f}  p95 {v[int(len(v) * .95)]:7.2f}  max {v[-1]:7.2f} ms")
