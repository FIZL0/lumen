#!/usr/bin/env python3
"""R74: analyze.py RUNS_DIR [CSV]: R71's measure of each roam, per load, from the files run.sh wrote (NAME.probe,
NAME.roam, NAME.lumen; NAME is r<round>-<load>). "held" counts lost packets: how long from a send until it, or
anything sent after it, got through. CSV gets one line per roam."""
import glob
import os
import re
import statistics
import sys

WINDOW = 14.5  # seconds after the roam command, before the next one
ORDER = ["none", "udp3", "udp15", "udp15m", "check", "stream", "unmarked"]


def run(path):
    stem = path[: -len(".probe")]
    load = stem.rsplit("-", 1)[1]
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
        after = re.search(r"rx (\d+) cpu (\d+) (\d+)", lines[i + 2])
        previous = re.search(r"rx (\d+) (?:ap \S* )?cpu (\d+) (\d+)", lines[i - 1])
        rx, busy, total = (int(after[n]) - int(previous[n]) for n in (1, 2, 3))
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
                "run": os.path.basename(stem),
                "load": load,
                "to": to,
                "from": before,
                "moved": moved,  # empty: between two access points 2 s after the command
                "held": held,
                "longest": max(got, default=float("nan")),
                "lost": len(in_window) - len(got),
                "received_mbps": rx * 8 / 15 / 1e6,
                "cpu_percent": 100 * busy / total,
            }
        )
    return roams


def table(title, roams, key):
    print(f"\n### {title}\n")
    print("| Load | Roams | Received, median | CPU busy, median | Median | 90th pct | Worst | Over 2 s | Lost, median |")
    print("|---|---|---|---|---|---|---|---|---|")
    for load in ORDER:
        rs = [r for r in roams if r["load"] == load]
        if not rs:
            continue
        w = sorted(r[key] for r in rs if r[key] == r[key])  # NaN: nothing arrived in that window
        print(
            f"| {load} | {len(rs)} | {statistics.median(r['received_mbps'] for r in rs):.1f} Mbps "
            f"| {statistics.median(r['cpu_percent'] for r in rs):.0f} % "
            f"| {statistics.median(w):.2f} s | {w[round(0.9 * (len(w) - 1))]:.2f} s | {w[-1]:.2f} s "
            f"| {sum(x > 2 for x in w)} | {statistics.median(r['lost'] for r in rs):.0f} |"
        )


roams = [r for p in sorted(glob.glob(os.path.join(sys.argv[1], "*.probe"))) for r in run(p)]
far = [r for r in roams if r["to"] == "far"]
table("Far roams that left the access point: hold (lost packets counted)", [r for r in far if r["moved"] != r["from"]], "held")
table("All far roams: hold", far, "held")
table("Roams back to the near access point: hold", [r for r in roams if r["to"] == "near"], "held")
table("All roams: longest wait of arrived packets", roams, "longest")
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
