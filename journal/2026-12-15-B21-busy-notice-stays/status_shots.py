"""B21: which restart-window.sh screenshots show a status box in the top-left corner.

Usage: python3 -I status_shots.py <workdir> <script-output>
Prints each 2-after shot's time and how much its top-left corner differs from 1-before's (the status box is a
dark frame with white text; the Test host's desktop there does not change).
"""
import re
import sys

from PIL import Image, ImageChops, ImageStat

work, out = sys.argv[1], sys.argv[2]
box = (0, 0, 420, 160)
base = Image.open(f"{work}/shots/1-before.png").convert("L").crop(box)
times = {}
for line in open(out):
    m = re.match(r"t57: (\S+) screenshot (\S+)\.png", line)
    if m:
        times[m.group(2)] = m.group(1)
for name in sorted(times):
    if not name.startswith("2-after"):
        continue
    img = Image.open(f"{work}/shots/{name}.png").convert("L").crop(box)
    diff = ImageStat.Stat(ImageChops.difference(img, base)).mean[0]
    print(f"{times[name]} {name} corner-diff={diff:6.2f} {'STATUS' if diff > 3 else ''}")
