#!/usr/bin/env python3
"""Writes the 12-tile gui_photo_gallery capture fixture (stdlib only).

Used by scripts/capture_macos_screenshots.sh. Colours and 'Sample N' labels
match the Linux/Windows capture fixture.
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

FONT = {
    'S': [0x1E, 0x20, 0x1E, 0x01, 0x01, 0x22, 0x1C],
    'a': [0x00, 0x00, 0x1C, 0x02, 0x1E, 0x22, 0x1E],
    'm': [0x00, 0x00, 0x14, 0x2A, 0x2A, 0x2A, 0x22],
    'p': [0x00, 0x00, 0x1C, 0x22, 0x1C, 0x20, 0x20],
    'l': [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x0E],
    'e': [0x00, 0x00, 0x1C, 0x22, 0x3E, 0x20, 0x1C],
    ' ': [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    '0': [0x1C, 0x22, 0x26, 0x2A, 0x32, 0x22, 0x1C],
    '1': [0x08, 0x18, 0x08, 0x08, 0x08, 0x08, 0x1C],
    '2': [0x1C, 0x22, 0x02, 0x0C, 0x10, 0x20, 0x3E],
    '3': [0x1C, 0x22, 0x02, 0x0C, 0x02, 0x22, 0x1C],
    '4': [0x04, 0x0C, 0x14, 0x24, 0x3E, 0x04, 0x04],
    '5': [0x3E, 0x20, 0x3C, 0x02, 0x02, 0x22, 0x1C],
    '6': [0x1C, 0x20, 0x20, 0x3C, 0x22, 0x22, 0x1C],
    '7': [0x3E, 0x02, 0x04, 0x08, 0x10, 0x10, 0x10],
    '8': [0x1C, 0x22, 0x22, 0x1C, 0x22, 0x22, 0x1C],
    '9': [0x1C, 0x22, 0x22, 0x1E, 0x02, 0x02, 0x1C],
}


def chunk(tag: bytes, data: bytes) -> bytes:
    crc = zlib.crc32(tag + data) & 0xFFFFFFFF
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", crc)


def write_sample_png(path: str, rgb: bytes, label: str) -> None:
    scale = 4
    glyph_w = 6 * scale
    glyph_h = 7 * scale
    total_w = len(label) * glyph_w
    start_x = (WIDTH - total_w) // 2
    start_y = (HEIGHT - glyph_h) // 2

    pixels = [[rgb for _ in range(WIDTH)] for _ in range(HEIGHT)]
    white = b"\xff\xff\xff"
    for ci, ch in enumerate(label):
        rows = FONT.get(ch, FONT[" "])
        char_x = start_x + ci * glyph_w
        for r, row_bits in enumerate(rows):
            for c in range(6):
                if (row_bits >> (5 - c)) & 1:
                    for dy in range(scale):
                        for dx in range(scale):
                            px = char_x + c * scale + dx
                            py = start_y + r * scale + dy
                            if 0 <= px < WIDTH and 0 <= py < HEIGHT:
                                pixels[py][px] = white

    raw = bytearray()
    for row in pixels:
        raw.append(0)
        for p in row:
            raw.extend(p)

    png = (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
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
        label = f"Sample {index}"
        write_sample_png(
            os.path.join(out, f"sample-{index:02d}.png"),
            bytes.fromhex(color),
            label,
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())