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



# Capture cards for the launch-post screenshot tour. Inner windows come from
# the current Windows gallery (captured after Common Controls v6).
CAPTURES = [
    {
        "out": ROOT / "docs/screenshots/blog/native-window.png",
        "accent": CYAN,
        "title": "REAL NATIVE WINDOWS",
        "subtitle": "One shared Rust API. The controls belong to the operating system.",
        "footer": "WINDOWS (WIN32)",
        "shots": [ROOT / "docs/screenshots/windows/apps/gui_controls_lab.png"],
        "layout": "one",
    },
    {
        "out": ROOT / "docs/screenshots/blog/data-grid.png",
        "accent": (52, 211, 153),
        "title": "DATA THAT FEELS AT HOME",
        "subtitle": "Tables, rows, selection, activation, and updates in one portable model.",
        "footer": "BUILD TOOLS, NOT TOY SCREENS",
        "shots": [ROOT / "docs/screenshots/windows/widgets/gui_widget_data_grid.png"],
        "layout": "one",
    },
    {
        "out": ROOT / "docs/screenshots/blog/desktop-composition.png",
        "accent": (251, 146, 60),
        "title": "COMPOSE THE WHOLE DESKTOP",
        "subtitle": "Split panes, tabs, navigation, and content surfaces share one widget graph.",
        "footer": "NATIVE COMPOSITION WITHOUT PER-OS UI TREES",
        "shots": [
            ROOT / "docs/screenshots/windows/widgets/gui_widget_split_pane.png",
            ROOT / "docs/screenshots/windows/widgets/gui_widget_tabs.png",
        ],
        "layout": "row",
    },
    {
        "out": ROOT / "docs/screenshots/blog/widget-vocabulary.png",
        "accent": (192, 132, 252),
        "title": "THE WIDGET VOCABULARY KEEPS GROWING",
        "subtitle": "Dialogs, inputs, progress, and hierarchy are not afterthoughts. They are the product.",
        "footer": "MORE NATIVE SURFACES. MORE REUSABLE BUILDING BLOCKS.",
        "shots": [
            ROOT / "docs/screenshots/windows/widgets/gui_widget_combo_box.png",
            ROOT / "docs/screenshots/windows/widgets/gui_widget_text_input.png",
            ROOT / "docs/screenshots/windows/widgets/gui_widget_progress_bar.png",
        ],
        "layout": "row",
        # The text-input example is tall; keep the chrome, field, and themed buttons.
        "crops": {1: ((0, 0, 1, 0.40), (0, 0.81, 1, 1.0))},
    },
]


def framed_shot(path: Path, max_w: int, max_h: int, crop=None) -> Image.Image:
    im = Image.open(path).convert("RGB")
    if crop and isinstance(crop, tuple) and crop and isinstance(crop[0], tuple):
        # Several vertical bands, stacked, so a tall example can keep its
        # chrome and themed buttons without the empty space in between.
        bands = [im.crop((int(im.width * l), int(im.height * t), int(im.width * r), int(im.height * b))) for l, t, r, b in crop]
        h = sum(b.height for b in bands)
        stacked = Image.new("RGB", (im.width, h), (255, 255, 255))
        y = 0
        for b in bands:
            stacked.paste(b, (0, y))
            y += b.height
        im = stacked
    elif crop:
        l, t, r, b = crop
        im = im.crop((int(im.width * l), int(im.height * t), int(im.width * r), int(im.height * b)))
    border = 7
    scale = min((max_w - 2 * border) / im.width, (max_h - 2 * border) / im.height)
    nw, nh = max(1, int(im.width * scale)), max(1, int(im.height * scale))
    im = im.resize((nw, nh), Image.Resampling.LANCZOS)
    canvas = Image.new("RGB", (nw + 2 * border, nh + 2 * border), (15, 18, 28))
    canvas.paste(im, (border, border))
    return canvas


def build_capture(spec: dict) -> None:
    img = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(img)
    accent = spec["accent"]
    d.rounded_rectangle((48, 48, W - 48, H - 40), radius=24, fill=CARD, outline=CARD_EDGE, width=2)
    d.rectangle((48, 40, W - 48, 50), fill=accent)
    d.text((86, 80), spec["title"], font=font(40, True), fill=TEXT)
    d.text((88, 132), spec["subtitle"], font=font(21), fill=SUB)

    area = (80, 200, W - 80, 720)
    aw, ah = area[2] - area[0], area[3] - area[1]
    shots = spec["shots"]
    crops = spec.get("crops") or {}
    frames = [framed_shot(p, (aw - 20 * (len(shots) - 1)) // len(shots) if spec["layout"] == "row" else aw,
                           ah, crops.get(i)) for i, p in enumerate(shots)]
    if spec["layout"] == "one":
        fr = frames[0]
        x = area[0] + (aw - fr.width) // 2
        y = area[1] + (ah - fr.height) // 2
        img.paste(fr, (x, y))
    else:
        gap = 20
        total = sum(fr.width for fr in frames) + gap * (len(frames) - 1)
        x = area[0] + (aw - total) // 2
        for fr in frames:
            y = area[1] + (ah - fr.height) // 2
            img.paste(fr, (x, y))
            x += fr.width + gap

    d.text((86, 752), spec["footer"], font=font(22, True), fill=accent)
    out = spec["out"]
    out.parent.mkdir(parents=True, exist_ok=True)
    img.save(out, "PNG", optimize=True)
    print(f"Generated {out.relative_to(ROOT)} ({W}x{H})")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--output", type=Path, default=OUT, help="architecture card output path")
    ap.add_argument("--captures", action="store_true", help="also refresh the four launch-tour capture cards")
    ap.add_argument("--captures-only", action="store_true", help="refresh only the four launch-tour capture cards")
    args = ap.parse_args()
    if not args.captures_only:
        build(args.output)
    if args.captures or args.captures_only:
        for spec in CAPTURES:
            build_capture(spec)


if __name__ == "__main__":
    main()
