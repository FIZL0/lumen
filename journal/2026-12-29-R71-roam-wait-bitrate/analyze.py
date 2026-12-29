#!/usr/bin/env python3
"""R71: analyze.py RUNS_DIR [CSV]: the longest wait of probe.py's unmarked packets after each roam, per bitrate, from
the files run.sh wrote (NAME.probe, NAME.roam, NAME.lumen). CSV gets one line per roam."""
import glob
import os
import re
import statistics
import sys

WINDOW = 14.5  # seconds after the roam command, before the next one


def run(path):
    stem = path[: -len(".probe")]
    kbps = int(stem.rsplit("-", 1)[1])
    rows = [(int(s), float(a), float(b)) for t, s, a, b in map(str.split, open(path)) if t == "0"]
    offset = min(b - a for _, a, b in rows)  # the two clocks, and the quickest trip
    wait = {s: b - a - offset for s, a, b in rows}
    sent = {s: a for s, a, _ in rows}
    # A lost packet has no send time: take the one before it, 20 ms apart.
    for s in range(max(sent) + 1):
        if s not in sent:
            sent[s] = sent.get(s - 1, min(sent.values())) + 0.02
    lines = open(stem + ".roam").read().splitlines()
    roams = []
    for i, line in enumerate(lines):
        m = re.match(r"(\S+) roam (far|near) from ?(\S*)", line)
        if not m:
            continue
        at, to, before = float(m[1]), m[2], m[3]
        moved = re.match(r"\S+ moved \w+ to ?(\S*)", lines[i + 1])[1]
        after = re.search(r"rx (\d+)", lines[i + 2])[1]
        previous = re.search(r"rx (\d+)", lines[i - 1])[1]
        in_window = [s for s, a in sent.items() if at - 0.5 <= a < at + WINDOW]
        got = [wait[s] for s in in_window if s in wait]
        # A lost packet's news is as late as the first later packet that did arrive.
        next_arrival, held = None, 0.0
        for s in sorted(sent, reverse=True):
            if s in wait:
                arrival = sent[s] + wait[s]
                next_arrival = arrival if next_arrival is None else min(next_arrival, arrival)
            if s in in_window and next_arrival is not None:
                held = max(held, next_arrival - sent[s])
        roams.append(
            {
                "held": held,
                "run": os.path.basename(stem),
                "kbps": kbps,
                "to": to,
                "from": before,
                "moved": moved,  # empty: between two access points 2 s after the command
                "longest": max(got, default=float("nan")),
                "over_200ms": sum(w > 0.2 for w in got) * 0.02,
                "lost": len(in_window) - len(got),
                "received_mbps": (int(after) - int(previous)) * 8 / 15 / 1e6,
            }
        )
    return roams


def table(title, roams):
    print(f"\n### {title}\n")
    print("| Asked bitrate | Roams | Received, median | Longest wait: median | 90th pct | Worst | Roams over 1 s | Over 2 s | Lost, median |")
    print("|---|---|---|---|---|---|---|---|---|")
    for kbps in sorted({r["kbps"] for r in roams}, reverse=True):
        rs = [r for r in roams if r["kbps"] == kbps]
        w = sorted(r["longest"] for r in rs)
        name = f"{kbps // 1000} Mbps" if kbps else "no Stream"
        print(
            f"| {name} | {len(rs)} | {statistics.median(r['received_mbps'] for r in rs):.1f} Mbps "
            f"| {statistics.median(w):.2f} s | {w[round(0.9 * (len(w) - 1))]:.2f} s | {w[-1]:.2f} s "
            f"| {sum(x > 1 for x in w)} | {sum(x > 2 for x in w)} | {statistics.median(r['lost'] for r in rs):.0f} |"
        )


roams = [r for p in sorted(glob.glob(os.path.join(sys.argv[1], "*.probe"))) for r in run(p)]
table("All roams", roams)
table("Roams to the far access point", [r for r in roams if r["to"] == "far"])
moved = [r for r in roams if r["to"] == "far" and r["moved"] not in ("", r["from"])]
table("Roams that had taken it to the far access point 2 s later", moved)
# The same with lost packets counted: how long until anything sent at or after a moment got through. Roams that did
# not stay on their access point, those still between two 2 s later among them.
away = [r for r in roams if r["to"] == "far" and r["moved"] != r["from"]]
table("Far roams that left the access point, lost packets counted", [r | {"longest": r["held"]} for r in away])
table("All far roams, lost packets counted", [r | {"longest": r["held"]} for r in roams if r["to"] == "far"])
table("Roams to the near access point", [r for r in roams if r["to"] == "near"])
print("\nRuns in which lumen lowered its bitrate, or lost the Stream:")
for p in sorted(glob.glob(os.path.join(sys.argv[1], "*.lumen"))):
    text = open(p).read()
    low, lost = text.count("starting the Stream again at a lower"), text.count("the Stream is lost")
    if low or lost:
        print(f"  {os.path.basename(p)[:-6]}: lowered {low}, lost {lost}")
if len(sys.argv) > 2:
    with open(sys.argv[2], "w") as f:
        f.write(",".join(roams[0]) + "\n")
        for r in roams:
            f.write(",".join(f"{v:.3f}" if isinstance(v, float) else str(v) for v in r.values()) + "\n")
