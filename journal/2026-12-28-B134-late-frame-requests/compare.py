#!/usr/bin/env python3
"""B134: compare.py CLIENT_LOG HOST_LOG: what held each frame request after a gap in the link, from the logs sniff.py
wrote on the Client (every send by ENet) and at the Host (every arrival). A datagram is the same bytes on both ends,
so its trip time is known, and so is which of ENet's sends of a request got there first. Frame requests are the
reliable packets on channel 1 and, with the fix, on 6 to 12."""
import collections
import sys

SIZES = {1: 8, 2: 48, 3: 44, 4: 8, 5: 4, 6: 6, 7: 8, 8: 24, 9: 8, 10: 12, 11: 16, 12: 24}
CHANNELS = {1, *range(6, 13)}


def reliable(data):
    """The (channel, sequence, sealed message's start) of each reliable packet in a datagram."""
    at = 4 if data[0] & 0x80 else 2
    while at + 4 <= len(data):
        kind = data[at] & 15
        if kind not in SIZES:
            return
        size = SIZES[kind]
        if kind in (6, 7, 8, 9, 12):
            where = at + (4 if kind == 6 else 6)
            size += int.from_bytes(data[where:where + 2], "big")
        if kind == 6:
            # The sealed message is different for each packet of each session, so it names the packet.
            yield data[at + 1], int.from_bytes(data[at + 2:at + 4], "big"), data[at + 6:at + 34]
        at += size


def read(path):
    video, client, host = [], [], []
    for line in open(path):
        t, what, rest = line.split()
        if what == "V":
            video.append(float(t))
        else:
            (client if what == "C" else host).append((float(t), bytes.fromhex(rest)))
    return video, client, host


video, sent, answers = read(sys.argv[1])
_, got, _ = read(sys.argv[2])
arrived = {}
for t, data in got:
    arrived.setdefault(data, t)
trips = [(t, arrived[data] - t) for t, data in sent if data in arrived]
offset = min(trip for _, trip in trips)
trips = [(t, trip - offset) for t, trip in trips]

requests = collections.OrderedDict()
for t, data in sent:
    for channel, seq, name in reliable(data):
        if channel in CHANNELS:
            requests.setdefault((channel, seq, name), []).append((t, arrived.get(data)))

gaps = []
for a, b in zip(video, video[1:]):
    if b - a >= 0.3:
        gaps.append((a, b))
print(f"{len(sent)} datagrams sent, {len(sent) - len(trips)} lost, {len(gaps)} gaps; trip = above the quickest one")
for n, (a, b) in enumerate(gaps):
    print(f"\ngap {n + 1}: no video at the Client for {b - a:.2f} s; t=0 is when video is back")
    late = [trip for t, trip in trips if b - 0.3 <= t <= b + 6]
    lost = sum(1 for t, data in sent if b <= t <= b + 6 and data not in arrived)
    print(f"  control datagrams sent from -0.3 to +6 s: slowest trip {max(late, default=0):.3f} s, lost after 0: {lost}")
    for (channel, seq, _), sends in requests.items():
        if not a - 0.3 <= sends[0][0] <= b + 6:
            continue
        there = [(h - offset, t) for t, h in sends if h is not None]
        line = f"  request ch {channel:2} seq {seq:3}: made {sends[0][0] - b:+.3f}, sent {len(sends)}x, "
        if there:
            h, t = min(there)
            line += f"at the Host {h - b:+.3f} (that copy sent {t - b:+.3f}, trip {h - t:.3f})"
        else:
            line += "never at the Host"
        print(line)
