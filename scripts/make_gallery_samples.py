#!/usr/bin/env python3
"""Writes the 12-tile gui_photo_gallery capture fixture (stdlib only).

Used by scripts/capture_macos_screenshots.sh, where ImageMagick is not
available. Colours match the Linux/Windows capture fixture.
"""
import os
import struct
import sys
import zlib

COLORS = [
    "c0392b", "e67e22", "f1c40f", "2ecc71", "1abc9c", "3498db",
    "9b59b6", "34495e", "e74c3c", "16a085", "8e44ad", "d35400",
]
WIDTH, HEIGHT = 320, 220


def chunk(tag: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(tag + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)


def write_png(path: str, rgb: bytes) -> None:
    row = b"\x00" + rgb * WIDTH
    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(row * HEIGHT, 9))
        + chunk(b"IEND", b"")
    )
    with open(path, "wb") as handle:
        handle.write(png)


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: make_gallery_samples.py <output-dir>", file=sys.stderr)
        return 2
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for index, color in enumerate(COLORS, 1):
        write_png(os.path.join(out, f"sample-{index:02d}.png"), bytes.fromhex(color))
    return 0


if __name__ == "__main__":
    sys.exit(main())