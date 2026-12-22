#!/usr/bin/env python3
"""Packs PNG files into a macOS .icns icon file, with no library beyond Python's own.

Usage: scripts/icns.py OUT.icns PNG...

Each PNG must be square, one of 16, 32, 64, 128, 256, 512 or 1024 px. Every size goes in under each icns
type that takes it (a 32 px image is both the 32 px icon and the 16 px icon at 2x), so macOS finds an image
for every size and scale. scripts/icons.sh calls this; lists what it wrote.
"""
import struct
import sys

# icns type -> pixel size. The PNG-carrying types macOS 10.7 and later read.
TYPES = [
    ("icp4", 16),
    ("icp5", 32),
    ("ic11", 32),  # 16 at 2x
    ("ic12", 64),  # 32 at 2x
    ("ic07", 128),
    ("ic08", 256),
    ("ic13", 256),  # 128 at 2x
    ("ic09", 512),
    ("ic14", 512),  # 256 at 2x
    ("ic10", 1024),  # 512 at 2x
]

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


def png_size(data, name):
    if data[:8] != PNG_SIGNATURE or data[12:16] != b"IHDR":
        sys.exit(f"{name}: not a PNG")
    width, height = struct.unpack(">II", data[16:24])
    if width != height:
        sys.exit(f"{name}: {width}x{height} is not square")
    return width


def main():
    if len(sys.argv) < 3:
        sys.exit("usage: icns.py OUT.icns PNG...")
    out, pngs = sys.argv[1], sys.argv[2:]
    by_size = {}
    for name in pngs:
        with open(name, "rb") as f:
            data = f.read()
        by_size[png_size(data, name)] = data
    entries = []
    for kind, size in TYPES:
        if size in by_size:
            data = by_size[size]
            entries.append(kind.encode() + struct.pack(">I", 8 + len(data)) + data)
            print(f"{kind} {size}x{size}")
    missing = sorted({s for _, s in TYPES} - set(by_size))
    if missing:
        sys.exit(f"no PNG for {missing} px")
    body = b"".join(entries)
    with open(out, "wb") as f:
        f.write(b"icns" + struct.pack(">I", 8 + len(body)) + body)


if __name__ == "__main__":
    main()
