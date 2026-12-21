"""How late a picture can be drawn for a refresh: python3 latch.py LOG...
For pictures with no picture right before them on the screen (nothing to queue behind), the time from the start of
drawing to the screen; the shortest is the deadline, the longest is one refresh more."""
import collections
import re
import sys

T = re.compile(r"T(\d\d):(\d\d):([\d.]+)Z")
num = lambda k, s: float(re.search(rf"\b{k}=([\d.e-]+)", s).group(1))
for f in sys.argv[1:]:
    pres, screen = [], []
    for line in open(f, errors="replace"):
        m = T.search(line)
        if not m:
            continue
        t = (int(m[1]) * 60 + int(m[2])) * 60000 + float(m[3]) * 1000
        if "frame times" in line:
            pres.append((t, num("upload", line) + num("present", line)))
        elif "frame on screen" in line:
            s = t - num("told", line)
            screen.append((s, s - num("wait", line)))
    draw, free = 0, []
    for (s0, _), (s, p) in zip(screen[60:], screen[61:]):
        if s - s0 < 25:
            continue
        near = min(pres, key=lambda x: abs(x[0] - p))
        free.append(s - p + near[1])
    h = collections.Counter(int(x) for x in free)
    print(f.split("/")[-1], len(free), "drift ms/s", round(((screen[-1][0] - screen[0][0]) % 16.6667), 1), sorted(h.items()))
