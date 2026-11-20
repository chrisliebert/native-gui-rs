#!/usr/bin/env python3
"""Installs the 12-tile gui_photo_gallery capture fixture.

Default: copy the pre-rendered PNGs in scripts/fixtures/photo-gallery-samples/
into the output directory so every capture lane (Windows, macOS, Linux) shows
the same smooth "Sample N" captions without depending on Pillow or
ImageMagick at capture time.

Pass --regenerate to rebuild those fixture PNGs with a system TrueType font
(DejaVu Sans Bold, Arial, Segoe UI, or Helvetica) via Pillow. Capture scripts
should keep using the default copy path.
"""
from __future__ import annotations

import os
import shutil
import sys

FIXTURE_DIR = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "fixtures",
    "photo-gallery-samples",
)
COLORS = [
    "c0392b",
    "e67e22",
    "f1c40f",
    "2ecc71",
    "1abc9c",
    "3498db",
    "9b59b6",
    "34495e",
    "e74c3c",
    "16a085",
    "8e44ad",
    "d35400",
]
WIDTH, HEIGHT = 320, 220
FONT_SIZE = 48
FONT_CANDIDATES = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/Library/Fonts/Arial Bold.ttf",
    r"C:\Windows\Fonts\arialbd.ttf",
    r"C:\Windows\Fonts\segoeuib.ttf",
    r"C:\Windows\Fonts\arial.ttf",
]


def fixture_name(index: int) -> str:
    return f"sample-{index:02d}.png"


def copy_fixtures(out: str) -> int:
    os.makedirs(out, exist_ok=True)
    for index in range(1, len(COLORS) + 1):
        name = fixture_name(index)
        src = os.path.join(FIXTURE_DIR, name)
        if not os.path.isfile(src):
            print(f"missing fixture {src}", file=sys.stderr)
            return 1
        shutil.copyfile(src, os.path.join(out, name))
    return 0


def find_font() -> str:
    for path in FONT_CANDIDATES:
        if os.path.isfile(path):
            return path
    raise FileNotFoundError(
        "no TrueType font found; install DejaVu Sans, Liberation Sans, Arial, or Segoe UI"
    )


def regenerate_fixtures() -> int:
    try:
        from PIL import Image, ImageDraw, ImageFont
    except ImportError as error:
        print(f"Pillow is required to regenerate fixtures: {error}", file=sys.stderr)
        return 1
    font = ImageFont.truetype(find_font(), FONT_SIZE)
    os.makedirs(FIXTURE_DIR, exist_ok=True)
    for index, color in enumerate(COLORS, 1):
        rgb = tuple(int(color[j : j + 2], 16) for j in (0, 2, 4))
        image = Image.new("RGB", (WIDTH, HEIGHT), rgb)
        draw = ImageDraw.Draw(image)
        label = f"Sample {index}"
        bbox = draw.textbbox((0, 0), label, font=font)
        text_width = bbox[2] - bbox[0]
        text_height = bbox[3] - bbox[1]
        x = (WIDTH - text_width) // 2 - bbox[0]
        y = (HEIGHT - text_height) // 2 - bbox[1]
        draw.text((x, y), label, font=font, fill=(255, 255, 255))
        image.save(os.path.join(FIXTURE_DIR, fixture_name(index)), "PNG")
    return 0


def main(argv: list[str]) -> int:
    if len(argv) == 2 and argv[1] == "--regenerate":
        return regenerate_fixtures()
    if len(argv) == 2:
        return copy_fixtures(argv[1])
    print(
        "usage: make_gallery_samples.py <output-dir>\n"
        "       make_gallery_samples.py --regenerate",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
