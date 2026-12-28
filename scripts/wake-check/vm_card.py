"""The network card of the virtual computer in scripts/wake-vm-check.sh, with Wake-on-LAN.

Usage: vm_card.py TAP ADDRESS/BITS MAC FOLDER

Makes the interface TAP with ADDRESS in this process's network namespace (lumen's), and carries Ethernet frames between
it and the virtual machine, whose sockets are in FOLDER. QEMU's cards have no Wake-on-LAN, so this program does that
part: while the machine sleeps nothing reaches it, and only a magic packet for MAC wakes it.
Prints "up", "asleep", "woken DESTINATION PORT" and "awake", each with the time.
"""

import fcntl
import json
import os
import select
import socket
import struct
import subprocess
import sys
import time

TUNSETIFF = 0x400454CA
IFF_TAP_NO_PI = 0x0002 | 0x1000
BROADCAST = b"\xff" * 6


def say(*words: object) -> None:
    print(time.strftime("%H:%M:%S"), *words, flush=True)


def udp_target(frame: bytes) -> str:
    if frame[12:14] == b"\x08\x00" and frame[23] == 17:
        udp = 14 + (frame[14] & 0x0F) * 4
        return f"{socket.inet_ntoa(frame[30:34])} {struct.unpack('!H', frame[udp + 2 : udp + 4])[0]}"
    return "?"


def main() -> None:
    tap_name, address, mac_text, folder = sys.argv[1:]
    mac = bytes.fromhex(mac_text.replace(":", ""))
    magic = BROADCAST + mac * 16
    tap = os.open("/dev/net/tun", os.O_RDWR)
    fcntl.ioctl(tap, TUNSETIFF, struct.pack("16sH22x", tap_name.encode(), IFF_TAP_NO_PI))
    subprocess.run(["ip", "address", "add", address, "dev", tap_name], check=True)
    subprocess.run(["ip", "link", "set", tap_name, "up"], check=True)
    # A broadcast to 255.255.255.255 goes out by the default route.
    subprocess.run(["ip", "route", "replace", "default", "dev", tap_name], check=True)

    computer = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
    computer.bind(f"{folder}/card.sock")
    os.chmod(f"{folder}/card.sock", 0o666)
    qmp = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    qmp.connect(f"{folder}/qmp.sock")
    qmp.sendall(b'{"execute": "qmp_capabilities"}\n')
    say("up")
    asleep = waking = False
    replies = b""
    while True:
        readable, _, _ = select.select([tap, computer, qmp], [], [])
        if qmp in readable:
            data = qmp.recv(65536)
            if not data:
                return
            *lines, replies = (replies + data).split(b"\n")
            for line in lines:
                message = json.loads(line)
                event = message.get("event")
                if event or "error" in message:
                    say("qemu:", event or message["error"]["desc"])
                if event == "SUSPEND":
                    asleep, waking = True, False
                    say("asleep")
                elif event == "WAKEUP":
                    asleep = False
                    say("awake")
        if computer in readable:
            os.write(tap, computer.recv(65536))
        if tap in readable:
            frame = os.read(tap, 65536)
            if not asleep:
                try:
                    computer.sendto(frame, f"{folder}/computer.sock")
                except OSError:
                    pass  # as a cable does when the other end is not there
            elif not waking and frame[:6] in (BROADCAST, mac) and magic in frame:
                waking = True  # lumen sends the packet to many ports; a card wakes its computer once
                say("woken", udp_target(frame))
                qmp.sendall(b'{"execute": "system_wakeup"}\n')


main()
