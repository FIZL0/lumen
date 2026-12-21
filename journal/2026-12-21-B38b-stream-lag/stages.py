"""Median, 95th percentile and longest time of each stage from lumen's "frame times" debug lines.
Usage: python3 stages.py LOG [LABEL]; the first 60 frames (setup, first IDR frame) are left out."""
import re
import sys

rows, replaced = [], 0
for line in open(sys.argv[1], errors="replace"):
    line = re.sub(r"\x1b\[[0-9;]*m", "", line)
    replaced += "frame replaced" in line
    if "frame times" in line:
        rows.append({k: float(v) for k, v in re.findall(r"(\w+)=([0-9.e-]+)", line.split("frame times")[-1] + line)})
rows = rows[60 if len(sys.argv) < 3 or "touch" not in sys.argv[2] else 0:]
print(f"{' '.join(sys.argv[2:])}: {len(rows)} frames shown, {replaced} replaced")
for k in ("packets", "queue", "decode", "copy", "redraw", "upload", "present", "total"):
    v = sorted(r[k] for r in rows if k in r)
    if v:
        print(f"  {k:8} median {v[len(v) // 2]:7.2f}  p95 {v[int(len(v) * .95)]:7.2f}  max {v[-1]:7.2f} ms")
