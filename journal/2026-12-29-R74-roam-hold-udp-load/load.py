#!/usr/bin/env python3
"""R74: plain downlink UDP with no lumen.
load.py send PORT MBPS SECONDS [TOS]
                                 on the desktop: waits for the sink's hello, then 60 bursts a second of 1400-byte
                                 packets at MBPS, one burst per "frame", to wherever the hello came from. TOS marks
                                 them (0xa0: the CS5 Sunshine puts on video, Wi-Fi's video queue)
load.py sink HOST PORT SECONDS   on the T490: says hello once a second (so its firewall lets the packets in), reads
                                 and drops everything, and prints how much came
"""
import socket
import struct
import sys
import time

SIZE, TICK = 1400, 1 / 60

s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
if sys.argv[1] == "send":
    s.bind(("0.0.0.0", int(sys.argv[2])))
    if len(sys.argv) > 5:
        s.setsockopt(socket.IPPROTO_IP, socket.IP_TOS, int(sys.argv[5], 0))
    _, peer = s.recvfrom(100)
    s.setblocking(False)
    per_tick = float(sys.argv[3]) * 1e6 / 8 * TICK
    start = time.time()
    owed, seq, next_tick = 0.0, 0, start
    while time.time() < start + float(sys.argv[4]):
        owed += per_tick
        while owed >= SIZE:
            try:
                s.sendto(struct.pack("!I", seq) + bytes(SIZE - 4), peer)
            except OSError:
                pass
            seq += 1
            owed -= SIZE
        try:
            _, peer = s.recvfrom(100)
        except OSError:
            pass
        next_tick += TICK
        time.sleep(max(0, next_tick - time.time()))
    print(f"sent {seq} packets")
else:
    s.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 22)
    s.settimeout(0.2)
    end = time.time() + float(sys.argv[4])
    hello, got, top = 0.0, 0, 0
    while time.time() < end:
        if time.time() - hello >= 1:
            hello = time.time()
            try:
                s.sendto(b"hello", (sys.argv[2], int(sys.argv[3])))
            except OSError:
                pass
        try:
            d = s.recv(2048)
        except OSError:
            continue
        got += 1
        top = max(top, struct.unpack("!I", d[:4])[0])
    print(f"received {got} of {top + 1} packets, {got * SIZE} bytes")
