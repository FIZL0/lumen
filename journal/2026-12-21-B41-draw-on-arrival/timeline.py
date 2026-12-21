"""Prints what happened to each frame, in ms on one clock: python3 timeline.py LOG [FIRST] [COUNT].
arr: the decoded frame reached the window (present less its stages); pres: present returned; screen: Metal's time;
every: ms since the picture before it on the screen; frames replaced between two pictures are listed as R."""
import re
import sys

T = re.compile(r"T(\d\d):(\d\d):([\d.]+)Z")
num = lambda k, s: float(re.search(rf"\b{k}=([\d.e-]+)", s).group(1))
events = []
for line in open(sys.argv[1], errors="replace"):
    m = T.search(line)
    if not m:
        continue
    t = (int(m[1]) * 60 + int(m[2])) * 60000 + float(m[3]) * 1000
    if "frame times" in line:
        events.append((t, "pres", t - sum(num(k, line) for k in ("redraw", "upload", "present")), num("present", line)))
    elif "frame on screen" in line:
        events.append((t, "screen", t - num("told", line), num("wait", line)))
    elif "frame replaced" in line:
        events.append((t, "R", t, 0))
events.sort()
first, count = (int(a) for a in (sys.argv[2:] + ["600", "40"])[:2])
zero, last, before = None, None, None
for t, kind, a, b in events[first:first + count]:
    zero = zero or t
    if kind == "pres":
        print(f"{t - zero:8.1f} pres    arrived {a - zero:8.1f} ({a - (last or a):5.1f} after the last)  blocked {b:4.1f}")
        last = a
    elif kind == "screen":
        print(f"{a - zero:8.1f}   screen  waited {b:5.1f}  every {a - (before or a):5.1f}")
        before = a
    else:
        print(f"{t - zero:8.1f} R")
