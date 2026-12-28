"""The network card of a sleeping computer, for scripts/wake-check.sh.

Usage: sleeping_nic.py INTERFACE

Waits on INTERFACE as a card with Wake-on-LAN does: it has no IP address and answers nothing, and only reads the
Ethernet frames that reach it. Prints "asleep MAC" once it listens, and "woken DESTINATION PORT" and exits 0 at the
first magic packet for its own MAC (six FF bytes, then the MAC 16 times, anywhere in a frame it would accept).
"""

import socket
import struct
import subprocess
import sys
import time

ETH_P_ALL = 3
BROADCAST = b"\xff" * 6


def main() -> None:
    interface = sys.argv[1]
    # The caller moves the interface into this process's network namespace once that exists.
    deadline = time.monotonic() + 10
    while interface not in [name for _, name in socket.if_nameindex()]:
        if time.monotonic() > deadline:
            sys.exit(f"no interface {interface}")
        time.sleep(0.05)
    subprocess.run(["ip", "link", "set", interface, "up"], check=True)
    with socket.socket(socket.AF_PACKET, socket.SOCK_RAW, socket.htons(ETH_P_ALL)) as card:
        card.bind((interface, 0))
        mac = card.getsockname()[4]
        magic = BROADCAST + mac * 16
        print("asleep", mac.hex(":"), flush=True)
        while True:
            frame = card.recv(65535)
            if frame[:6] not in (BROADCAST, mac) or magic not in frame:
                continue
            where = "?"
            # IPv4 with UDP inside: say where the packet was sent.
            if frame[12:14] == b"\x08\x00" and frame[23] == 17:
                udp = 14 + (frame[14] & 0x0F) * 4
                port = struct.unpack("!H", frame[udp + 2 : udp + 4])[0]
                where = f"{socket.inet_ntoa(frame[30:34])} {port}"
            print("woken", where, flush=True)
            return


main()
