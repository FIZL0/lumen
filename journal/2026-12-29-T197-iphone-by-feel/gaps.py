"""How far apart pictures reached the screen during a Stream, from lumen's "frame on screen" lines (told: how long
before the line the screen took it) and "picture on screen" lines (stamped as they are told, so a little late).
Usage: python3 gaps.py LOG [NAME FROM TO]...   FROM and TO: UTC times as HH:MM:SS.mmm."""
import re
import sys


def ms(clock):
    h, m, s = clock.split(":")
    return (int(h) * 3600 + int(m) * 60 + float(s)) * 1000


shown, dropped, replaced = [], [], []
for line in open(sys.argv[1], errors="replace"):
    line = re.sub(r"\x1b\[[0-9;]*m", "", line)
    at = re.search(r"T(\d\d:\d\d:\d\d\.\d+)Z", line)
    if not at:
        continue
    t = ms(at[1])
    if "frame on screen" in line:
        shown.append(t - float(re.search(r"\btold=([0-9.e-]+)", line)[1]))
    elif "picture on screen" in line:
        shown.append(t)
    elif "frame dropped by the screen" in line:
        dropped.append(t)
    elif "frame replaced before it was shown" in line:
        replaced.append(t)
shown.sort()
args = sys.argv[2:]
for name, start, end in zip(args[::3], args[1::3], args[2::3]):
    a, b = ms(start), ms(end)
    at = [t for t in shown if a <= t < b]
    v = sorted(y - x for x, y in zip(at, at[1:]))
    if not v:
        print(f"  {name:16} {len(at)} pictures")
        continue
    lost = sum(a <= t < b for t in dropped), sum(a <= t < b for t in replaced)
    print(f"  {name:16} {len(at):4} pictures in {(b - a) / 1000:4.1f} s; apart median {v[len(v) // 2]:6.2f}  "
          f"p95 {v[int(len(v) * .95)]:6.2f}  max {v[-1]:6.2f} ms; over 25 ms: {sum(x > 25 for x in v)}; "
          f"dropped {lost[0]}, replaced {lost[1]}")
