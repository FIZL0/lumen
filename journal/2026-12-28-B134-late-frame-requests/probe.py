#!/usr/bin/env python3
"""B134: does a priority mark get a small packet through the Wi-Fi sooner while the link is bad?
probe.py send HOST PORT SECONDS   on the Client: every 20 ms one packet of each mark (IP TOS), side by side
probe.py receive PORT SECONDS     at the Host: prints "tos seq sent arrived"
probe.py report FILE              how long each mark's packets took
"""
import socket, struct, sys, time

MARKS = [0x00, 0xA0, 0xC0]  # best effort, CS5 (Wi-Fi's video queue), CS6 (its voice queue)
if sys.argv[1] == "send":
    socks = []
    for tos in MARKS:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.setsockopt(socket.IPPROTO_IP, socket.IP_TOS, tos)
        socks.append(s)
    end, seq = time.time() + float(sys.argv[4]), 0
    while time.time() < end:
        for i in range(3):  # each mark goes first in turn
            k = (seq + i) % 3
            try:
                socks[k].sendto(struct.pack("!BId", MARKS[k], seq, time.time()) + bytes(60), (sys.argv[2], int(sys.argv[3])))
            except OSError:
                pass
        seq += 1
        time.sleep(0.02)
elif sys.argv[1] == "receive":
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    s.bind(("0.0.0.0", int(sys.argv[2])))
    s.settimeout(0.5)
    end = time.time() + float(sys.argv[3])
    while time.time() < end:
        try:
            d = s.recv(2048)
        except socket.timeout:
            continue
        now = time.time()
        tos, seq, sent = struct.unpack("!BId", d[:13])
        print(tos, seq, f"{sent:.4f} {now:.4f}")
else:
    rows = [(int(a), int(b), float(c), float(d)) for a, b, c, d in map(str.split, open(sys.argv[2]))]
    offset = min(d - c for _, _, c, d in rows)
    sent = max(r[1] for r in rows) + 1
    trips = {m: {b: d - c - offset for a, b, c, d in rows if a == m} for m in MARKS}
    for m in MARKS:
        v = sorted(trips[m].values())
        late = [sum(1 for x in v if x > lim) for lim in (0.1, 0.2, 0.5, 1, 2)]
        print(f"TOS {m:#04x}: {sent - len(v)} of {sent} lost, slowest {v[-1]:.3f} s, "
              f"over 0.1/0.2/0.5/1/2 s: {late}")
    held = sorted(b for b, t in trips[0].items() if t > 0.2)
    for m in MARKS[1:]:
        both = [trips[m][b] for b in held if b in trips[m]]
        if both:
            print(f"when the unmarked one took over 0.2 s ({len(held)}), TOS {m:#04x} took {sorted(both)[len(both)//2]:.3f} s "
                  f"in the middle, {sum(1 for x in both if x > 0.2)} of {len(both)} over 0.2 s")
