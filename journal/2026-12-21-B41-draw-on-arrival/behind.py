"""How many frames were shown one refresh later than the first they could make: python3 behind.py LOG...
A frame can make a refresh 22 ms after it arrived (pacing.rs LEAD). Also where in a refresh the frames arrived."""
import re
import sys

T = re.compile(r"T(\d\d):(\d\d):([\d.]+)Z")
num = lambda k, s: float(re.search(rf"\b{k}=([\d.e-]+)", s).group(1))
R = 1000 / 60
for f in sys.argv[1:]:
    pres, rows = [], []
    for line in open(f, errors="replace"):
        m = T.search(line)
        if not m:
            continue
        t = (int(m[1]) * 60 + int(m[2])) * 60000 + float(m[3]) * 1000
        if "frame times" in line:
            pres.append((t, t - sum(num(k, line) for k in ("redraw", "upload", "present"))))
        elif "frame on screen" in line:
            s = t - num("told", line)
            p = s - num("wait", line)
            if not pres:
                continue
            near = min(pres[-6:], key=lambda x: abs(x[0] - p))
            rows.append((t, s - near[1]))
    rows = rows[60:]
    late = [a for _, a in rows if a > 22 + R + 0.5]
    print(f"{f.split('/')[-1]}: {len(rows)} frames, {100 * len(late) / len(rows):.0f}% a refresh later than they could be")
    for i in range(0, len(rows), 600):
        part = sorted(a for _, a in rows[i:i + 600])
        n = sum(a > 22 + R + 0.5 for a in part)
        print(f"   from {(rows[i][0] - rows[0][0]) / 1000:4.0f} s: arrival to screen median {part[len(part) // 2]:5.1f} ms, late {100 * n // len(part)}%")
