#!/usr/bin/env python3
"""Generate the launch-blog architecture card (docs/screenshots/blog/architecture-diagram.png).

The card lists every backend behind the shared `Ui` model: GTK4, Win32, Cocoa,
Web, TUI and Mock. It is drawn from code (no captures), so rerun this script
whenever the backend list changes. The other blog cards embed platform
captures and are refreshed after those lanes are recaptured.
"""

from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/screenshots/blog/architecture-diagram.png"
W, H = 1400, 860
BG = (13, 21, 39)
CARD = (27, 38, 62)
CARD_EDGE = (52, 70, 102)
CORE = (38, 78, 112)
CYAN = (56, 210, 236)
TEXT = (238, 244, 252)
SUB = (165, 180, 202)

# (label, detail, colour)
BACKENDS = [
    ("GTK4", "Linux", (56, 210, 236)),
    ("Win32", "Windows", (251, 191, 36)),
    ("Cocoa", "macOS", (217, 70, 239)),
    ("Web", "wasm + DOM", (96, 165, 250)),
    ("TUI", "terminal cells", (251, 146, 60)),
    ("Mock", "headless tests", (74, 222, 128)),
]


def font(size: int, bold: bool = False) -> ImageFont.ImageFont:
    name = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    for base in ("/usr/share/fonts/truetype/dejavu", "/usr/share/fonts/dejavu"):
        path = Path(base) / name
        if path.exists():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def centered(draw, box, text, fnt, fill):
    x0, y0, x1, y1 = box
    l, t, r, b = draw.textbbox((0, 0), text, font=fnt)
    draw.text(((x0 + x1 - (r - l)) / 2 - l, (y0 + y1 - (b - t)) / 2 - t), text, font=fnt, fill=fill)


def build(out: Path) -> None:
    img = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((48, 48, W - 48, H - 40), radius=24, fill=CARD, outline=CARD_EDGE, width=2)
    d.rectangle((48, 40, W - 48, 50), fill=CYAN)
    d.text((86, 80), "ONE MODEL. SIX DESTINATIONS.", font=font(40, True), fill=TEXT)
    d.text((88, 132), "Native controls on three desktops, plus Web, terminal and headless lanes from the same code.",
           font=font(21), fill=SUB)

    core = (W / 2 - 350, 270, W / 2 + 350, 405)
    d.rounded_rectangle(core, radius=20, fill=CORE, outline=CYAN, width=3)
    centered(d, core, "Ui + WidgetSpec + UiEvent", font(40, True), TEXT)

    n = len(BACKENDS)
    margin, gap = 96, 24
    bw = (W - 2 * margin - (n - 1) * gap) / n
    top, bottom = 560, 680
    for i, (label, detail, colour) in enumerate(BACKENDS):
        x0 = margin + i * (bw + gap)
        box = (x0, top, x0 + bw, bottom)
        cx = x0 + bw / 2
        start_x = core[0] + 60 + i * (core[2] - core[0] - 120) / (n - 1)
        d.line((start_x, core[3], cx, top), fill=colour, width=3)
        d.rounded_rectangle(box, radius=16, fill=(32, 46, 72), outline=colour, width=3)
        centered(d, (x0, top + 18, x0 + bw, top + 66), label, font(28, True), TEXT)
        centered(d, (x0, top + 70, x0 + bw, top + 104), detail, font(18), SUB)

    d.text((110, 752), "NATIVE RENDERING + HEADLESS CONFIDENCE + AN OPEN ROADMAP", font=font(22, True), fill=CYAN)
    out.parent.mkdir(parents=True, exist_ok=True)
    img.save(out, "PNG", optimize=True)
    print(f"Generated {out.relative_to(ROOT)} ({W}x{H})")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--output", type=Path, default=OUT)
    build(ap.parse_args().output)


if __name__ == "__main__":
    main()
