# Counts the TOS byte of the UDP packets leaving the container this runs beside, per source port, for 20 s.
import collections
import socket
import time

s = socket.socket(socket.AF_PACKET, socket.SOCK_DGRAM, socket.htons(3))
s.settimeout(1)
seen = collections.Counter()
end = time.time() + 20
while time.time() < end:
    try:
        d, addr = s.recvfrom(65535)
    except OSError:
        continue
    if addr[2] != 4 or len(d) < 28 or d[0] >> 4 != 4 or d[9] != 17:  # 4: outgoing
        continue
    ihl = (d[0] & 15) * 4
    seen[(int.from_bytes(d[ihl : ihl + 2], "big"), d[1])] += 1
for (port, tos), n in sorted(seen.items()):
    print(f"source port {port}: TOS {tos:#04x}, {n} packets")
