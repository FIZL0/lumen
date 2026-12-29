#!/usr/bin/env python3
"""B134: log what passes a network interface on a Stream's control and video ports (needs root or CAP_NET_RAW).
sniff.py INTERFACE CONTROL_PORT SECONDS OUT
Run it on the Client (it sees a packet as lumen's socket hands it to the Wi-Fi driver) and beside the Host (it sees
a packet arrive) at once; compare.py puts the two logs together. The video port is CONTROL_PORT - 1.
"""
import socket, struct, sys, time

iface, port, seconds, out = sys.argv[1], int(sys.argv[2]), float(sys.argv[3]), sys.argv[4]
s = socket.socket(socket.AF_PACKET, socket.SOCK_DGRAM, socket.htons(3))
s.bind((iface, 3))
s.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 24)
s.setsockopt(socket.SOL_SOCKET, 35, 1)  # SO_TIMESTAMPNS: the kernel's time, however late this script reads
s.settimeout(0.5)
end = time.time() + seconds
video = {}
with open(out, "w") as f:
    while time.time() < end:
        try:
            p, extra, _, _ = s.recvmsg(4096, 64)
        except socket.timeout:
            continue
        now = next((a + b / 1e9 for a, b in (struct.unpack("qq", d[:16]) for _, k, d in extra if k == 35)), time.time())
        if len(p) < 28 or p[0] >> 4 != 4 or p[9] != 17:
            continue
        ihl = (p[0] & 15) * 4
        src, dst = struct.unpack("!HH", p[ihl:ihl + 4])
        if port - 1 in (src, dst):
            if src == port - 1:
                video[int(now * 100)] = video.get(int(now * 100), 0) + 1
        elif port in (src, dst):
            f.write(f"{now:.4f} {'C' if dst == port else 'H'} {p[ihl + 8:].hex()}\n")
    for t, n in sorted(video.items()):
        f.write(f"{t / 100:.2f} V {n}\n")
