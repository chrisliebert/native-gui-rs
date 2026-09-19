#!/usr/bin/env python3
"""Convert XWD (X Window Dump) files to PNG via Pillow.

Used by ``scripts/capture_linux_xfce4_screenshots.sh``: the live-session
XFCE4 lane captures the example's own window with ``xwd`` (never the root
window) and needs a converter because this host has no ImageMagick, scrot,
or xfce4-screenshooter scripting path.

XWD layout (window dump format, version 7, ZPixmap):

* 25 big-endian ``uint32`` header fields (100 bytes),
* the window name (``header_size - 100`` bytes),
* ``ncolors`` colour-map entries of 12 bytes each (a TrueColor dump still
  carries the window's 256-entry map), then
* pixel rows padded to ``bytes_per_line``.

Only the TrueColor ZPixmap layouts that ``xwd`` emits on X11 hosts are
accepted (32 bpp and 24 bpp; 16 bpp best-effort); anything else fails loudly
instead of writing a corrupt PNG.

Usage:
    python3 scripts/xwd_to_png.py input.xwd output.png
    python3 scripts/xwd_to_png.py --self-test
"""

from __future__ import annotations

import argparse
import struct
import sys

try:
    from PIL import Image
except ImportError:  # pragma: no cover - exercised only on hosts without Pillow
    Image = None

HEADER_BYTES = 100
XWD_FILE_VERSION = 7
Z_PIXMAP_FORMAT = 2

# ``byte_order`` field values.
LSB_FIRST = 0
MSB_FIRST = 1


class XwdError(ValueError):
    """Raised when the file is not a supported XWD dump."""


def raw_mode(bits_per_pixel: int, byte_order: int) -> str:
    """Return the Pillow raw decoder mode for an XWD pixel layout."""
    if bits_per_pixel == 32:
        return "BGRX" if byte_order == LSB_FIRST else "XRGB"
    if bits_per_pixel == 24:
        return "BGR" if byte_order == LSB_FIRST else "RGB"
    if bits_per_pixel == 16:
        # Pillow's 16-bit raw modes are little-endian packed 5/6/5.
        return "BGR;16" if byte_order == LSB_FIRST else "RGB;16"
    raise XwdError(
        f"unsupported XWD bits_per_pixel={bits_per_pixel} "
        "(supported: 16, 24, 32)"
    )


def decode_xwd(data: bytes) -> "Image.Image":
    """Decode an XWD byte string into a PIL RGB image."""
    if Image is None:
        raise XwdError("Pillow is required to convert XWD files (pip install pillow)")
    if len(data) < HEADER_BYTES:
        raise XwdError(f"file is too small to be an XWD dump ({len(data)} bytes)")

    fields = struct.unpack(">25I", data[:HEADER_BYTES])
    (
        header_size,
        file_version,
        pixmap_format,
        depth,
        width,
        height,
    ) = fields[0:6]
    byte_order = fields[7]
    bits_per_pixel = fields[11]
    bytes_per_line = fields[12]
    ncolors = fields[19]

    if file_version != XWD_FILE_VERSION:
        raise XwdError(f"unsupported XWD version {file_version} (expected 7)")
    if pixmap_format != Z_PIXMAP_FORMAT:
        raise XwdError(f"unsupported XWD pixmap format {pixmap_format} (expected 2/ZPixmap)")
    if width == 0 or height == 0:
        raise XwdError(f"XWD dump has degenerate geometry {width}x{height}")
    if header_size < HEADER_BYTES or header_size > len(data):
        raise XwdError(f"invalid XWD header_size {header_size}")

    pixel_offset = header_size + ncolors * 12
    if pixel_offset + bytes_per_line * height > len(data):
        raise XwdError(
            "XWD pixel data is truncated "
            f"(need {pixel_offset + bytes_per_line * height} bytes, have {len(data)})"
        )

    mode = raw_mode(bits_per_pixel, byte_order)
    pixels = data[pixel_offset : pixel_offset + bytes_per_line * height]
    return Image.frombytes("RGB", (width, height), pixels, "raw", mode, bytes_per_line)


def self_test() -> int:
    """Round-trip synthetic XWD dumps (no X server required)."""
    failures = 0

    def check(name: str, condition: bool) -> None:
        nonlocal failures
        if condition:
            print(f"  ok: {name}")
        else:
            failures += 1
            print(f"  FAIL: {name}")

    def synth(width: int, height: int, ncolors: int, byte_order: int,
              rows: list[bytes]) -> bytes:
        bytes_per_line = max(len(row) for row in rows)
        padded = [row.ljust(bytes_per_line, b"\0") for row in rows]
        header = [0] * 25
        header[0] = HEADER_BYTES
        header[1] = XWD_FILE_VERSION
        header[2] = Z_PIXMAP_FORMAT
        header[3] = 24
        header[4] = width
        header[5] = height
        header[7] = byte_order
        header[11] = 32
        header[12] = bytes_per_line
        header[19] = ncolors
        blob = struct.pack(">25I", *header)
        blob += b"\0" * (ncolors * 12)
        blob += b"".join(padded)
        return blob

    # Two 1x1 dumps: known BGRX pixels, one without and one with a colormap.
    blue = struct.pack("<4B", 0xFF, 0x00, 0x00, 0xFF)  # B=255 -> blue
    red = struct.pack("<4B", 0x00, 0x00, 0xFF, 0xFF)  # R=255 -> red
    for label, ncolors in (("no colormap", 0), ("with colormap", 4)):
        image = decode_xwd(synth(1, 1, ncolors, LSB_FIRST, [blue]))
        check(f"{label}: pixel decodes", image.getpixel((0, 0)) == (0, 0, 255))

    image = decode_xwd(synth(1, 1, 0, LSB_FIRST, [red]))
    check("second colour decodes", image.getpixel((0, 0)) == (255, 0, 0))

    # Row padding must be stripped via bytes_per_line, not assumed tight.
    padded = synth(1, 2, 0, LSB_FIRST, [blue, red])
    image = decode_xwd(padded)
    check(
        "padded rows decode",
        image.getpixel((0, 0)) == (0, 0, 255) and image.getpixel((0, 1)) == (255, 0, 0),
    )

    # Truncated dumps must fail, not decode garbage.
    try:
        decode_xwd(padded[:-4])
        check("truncated dump rejected", False)
    except XwdError:
        check("truncated dump rejected", True)

    print(f"xwd_to_png self-test: {'PASS' if failures == 0 else 'FAIL'} ({failures} failures)")
    return 1 if failures else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Convert an XWD window dump to PNG")
    parser.add_argument("input", nargs="?", help="input .xwd file")
    parser.add_argument("output", nargs="?", help="output .png file")
    parser.add_argument("--self-test", action="store_true", help="run the built-in fixture tests")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()
    if not args.input or not args.output:
        parser.error("input and output paths are required (or use --self-test)")

    try:
        data = open(args.input, "rb").read()
        image = decode_xwd(data)
    except (OSError, XwdError) as exc:
        print(f"xwd_to_png: {exc}", file=sys.stderr)
        return 1

    image.save(args.output, "PNG")
    return 0


if __name__ == "__main__":
    sys.exit(main())
