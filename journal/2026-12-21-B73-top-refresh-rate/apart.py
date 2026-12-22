"""How far apart lumen's own pictures reached the screen, from its "picture on screen" lines.
Usage: python3 apart.py LOG [NAME FROM TO]...   FROM and TO: UTC times as HH:MM:SS.mmm.
Gaps over 100 ms are pauses between two movements, not slow pictures, and are only counted."""
import re
import sys

rows = []
for line in open(sys.argv[1], errors="replace"):
    line = re.sub(r"\x1b\[[0-9;]*m", "", line)
    at = re.search(r"T(\d\d:\d\d:\d\d\.\d+)Z", line)
    apart = re.search(r"\bapart=([0-9.e-]+)", line)
    if at and apart and "picture on screen" in line:
        rows.append((at[1], float(apart[1])))
print(f"{len(rows)} pictures in all")
args = sys.argv[2:]
for name, start, end in zip(args[::3], args[1::3], args[2::3]):
    all_ = [a for t, a in rows if start <= t < end]
    v = sorted(a for a in all_ if a <= 100)
    text = f"  {name:9} {len(all_):4} pictures, {len(all_) - len(v)} pauses"
    if v:
        fast = sum(a < 12.5 for a in v) / len(v)
        text += f"; apart median {v[len(v) // 2]:6.2f}  p95 {v[int(len(v) * .95)]:6.2f}  max {v[-1]:6.2f} ms; {fast:.0%} under 12.5"
    print(text)
