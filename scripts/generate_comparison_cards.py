#!/usr/bin/env python3
"""Rebuild the three-platform widget comparison cards from current captures.

Writes:
  docs/screenshots/comparisons/card_widget_button.png
  docs/screenshots/comparisons/card_widget_window.png
  docs/screenshots/comparisons/card_multi_widget.png
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs" / "screenshots" / "comparisons"

W, H = 1400, 860
BG = (13, 21, 39)
CARD = (27, 38, 62)
CARD_EDGE = (52, 70, 102)
CYAN = (56, 210, 236)
PURPLE = (192, 132, 252)
ORANGE = (251, 146, 60)
TEXT = (238, 244, 252)
SUB = (165, 180, 202)
MUTED = (100, 116, 139)
PANEL = (17, 24, 39)


def font(size, bold=False):
    name = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    for base in (Path("/usr/share/fonts/truetype/dejavu"), Path("/usr/share/fonts/dejavu")):
        path = base / name
        if path.exists():
            return ImageFont.truetype(str(path), size)
    return ImageFont.load_default()


def pill(draw, cx, y, label, color, fnt):
    l, t, r, b = draw.textbbox((0, 0), label, font=fnt)
    tw, th = r - l, b - t
    pad_x, pad_y = 14, 6
    box = [cx - tw / 2 - pad_x, y, cx + tw / 2 + pad_x, y + th + pad_y * 2]
    draw.rounded_rectangle(box, radius=12, fill=(20, 28, 44), outline=color, width=2)
    draw.text((cx - tw / 2 - l, y + pad_y - t), label, font=fnt, fill=TEXT)


def framed(im, max_w, max_h):
    im = im.convert("RGB")
    border = 6
    scale = min((max_w - 2 * border) / im.width, (max_h - 2 * border) / im.height)
    nw, nh = max(1, int(im.width * scale)), max(1, int(im.height * scale))
    im = im.resize((nw, nh), Image.Resampling.LANCZOS)
    canvas = Image.new("RGB", (nw + 2 * border, nh + 2 * border), (15, 18, 28))
    canvas.paste(im, (border, border))
    return canvas


CARDS = [
    {
        "out": "card_widget_button.png",
        "accent": CYAN,
        "title": "NATIVE PUSH BUTTON CONTROL",
        "subtitle": "Native platform buttons rendering authentic OS styling, focus rings, and activation feedback.",
        "footer": "WIN32 · COCOA · GTK4",
        "fine": "GENUINE OPERATING SYSTEM CONTROLS · ONE SHARED RUST API · RUNNABLE EXAMPLE: examples/gui_widget_button.rs",
        "shots": {
            "WINDOWS 11 (WIN32)": ROOT / "docs/screenshots/windows/widgets/gui_widget_button.png",
            "MACOS (COCOA)": ROOT / "docs/screenshots/macos/widgets/gui_widget_button.png",
            "LINUX (GTK4)": ROOT / "docs/screenshots/linux/widgets/gui_widget_button.png",
        },
    },
    {
        "out": "card_widget_window.png",
        "accent": CYAN,
        "title": "MINIMAL NATIVE WINDOW FRAME",
        "subtitle": "Genuine operating system window chrome across Windows Win32, macOS Cocoa, and Linux GTK4.",
        "footer": "WIN32 · COCOA · GTK4",
        "fine": "GENUINE OPERATING SYSTEM CONTROLS · ONE SHARED RUST API · RUNNABLE EXAMPLE: examples/gui_widget_window.rs",
        "shots": {
            "WINDOWS 11 (WIN32)": ROOT / "docs/screenshots/windows/widgets/gui_widget_window.png",
            "MACOS (COCOA)": ROOT / "docs/screenshots/macos/widgets/gui_widget_window.png",
            "LINUX (GTK4)": ROOT / "docs/screenshots/linux/widgets/gui_widget_window.png",
        },
    },
    {
        "out": "card_multi_widget.png",
        "accent": PURPLE,
        "title": "COMPOSITE NATIVE CONTROLS COMPOSITION",
        "subtitle": "Buttons, labels, text inputs, and choice controls composed within genuine platform hierarchies.",
        "footer": "WIN32 · COCOA · GTK4",
        "fine": "GENUINE OPERATING SYSTEM CONTROLS · ONE SHARED RUST API · RUNNABLE EXAMPLE: examples/gui_multi_widget.rs",
        "shots": {
            "WINDOWS 11 (WIN32)": ROOT / "docs/screenshots/windows/widgets/gui_multi_widget.png",
            "MACOS (COCOA)": ROOT / "docs/screenshots/macos/widgets/gui_multi_widget.png",
            "LINUX (GTK4)": ROOT / "docs/screenshots/linux/widgets/gui_multi_widget.png",
        },
    },
]


def build(spec):
    img = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(img)
    accent = spec["accent"]
    d.rounded_rectangle((48, 48, W - 48, H - 40), radius=24, fill=CARD, outline=CARD_EDGE, width=2)
    d.rectangle((48, 40, W - 48, 50), fill=accent)
    d.text((86, 80), spec["title"], font=font(36, True), fill=TEXT)
    d.text((88, 132), spec["subtitle"], font=font(20), fill=SUB)

    labels = list(spec["shots"].keys())
    paths = list(spec["shots"].values())
    colors = [CYAN, PURPLE, ORANGE]
    margin, gap = 80, 20
    n = 3
    pw = (W - 2 * margin - (n - 1) * gap) / n
    top, bottom = 190, 720
    ph = bottom - top
    for i, (lab, path, col) in enumerate(zip(labels, paths, colors)):
        x0 = margin + i * (pw + gap)
        d.rounded_rectangle((x0, top, x0 + pw, bottom), radius=20, fill=PANEL)
        pill(d, x0 + pw / 2, top + 18, lab, col, font(13, True))
        shot = Image.open(path)
        fr = framed(shot, int(pw - 36), int(ph - 80))
        px = int(x0 + (pw - fr.width) / 2)
        py = int(top + 58 + (ph - 80 - fr.height) / 2)
        img.paste(fr, (px, py))

    d.text((86, 752), spec["footer"], font=font(20, True), fill=accent)
    d.text((86, 788), spec["fine"], font=font(12), fill=MUTED)
    out = OUT / spec["out"]
    img.save(out, "PNG", optimize=True)
    print(f"wrote {out.relative_to(ROOT)} ({img.size[0]}x{img.size[1]})")


def main():
    for spec in CARDS:
        for path in spec["shots"].values():
            if not path.is_file():
                raise SystemExit(f"missing capture: {path}")
        build(spec)


if __name__ == "__main__":
    main()
