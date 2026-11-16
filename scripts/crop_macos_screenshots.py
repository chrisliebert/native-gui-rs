#!/usr/bin/env python3
"""Crop macOS full-screen screenshot captures down to the example window.

Why this exists (B-445): ``screencapture -l<id>`` silently fell back to a
whole-display grab when handed a System Events (AX) window id instead of a
CoreGraphics window id, so the 2026-09-17 macOS capture lane committed 49
full-desktop PNGs (editor + wallpaper + dock) instead of window crops. This
utility re-crops those assets by detecting the window rectangle in each image
and doubles as an audit tool for future captures: a report of "already tight"
means the asset is a real window crop.

Detection (no per-app metadata needed):

1. The three macOS traffic-light buttons (red/yellow/green circles) are located
   by colour and validated as a horizontal triple *whose gaps are bright* --
   the example window has white decorations, while other windows on screen (an
   editor with dark decorations) fail that check and are not mistaken for the
   target.
2. The top and left edges are found with luminance walks from inside the title
   bar: the window title bar is bright and the first dark pixel crossing out of
   the window is the edge.
3. The right edge is the end of the last sustained bright run along the
   traffic-light row (>= 100 px). Title glyphs and light text in the editor
   behind produce only short runs, so they are skipped.
4. The bottom edge is the median, across columns, of the first row whose
   following window is not bright (primary), or -- for windows with dark
   content, where the primary mode is implausible -- of the first row whose
   following window is deep-shadow dark (shadow mode).

Usage:
  python scripts/crop_macos_screenshots.py                        # dry-run
  python scripts/crop_macos_screenshots.py --write                # in place
  python scripts/crop_macos_screenshots.py --out-dir target/...   # review copy
  python scripts/crop_macos_screenshots.py --rect gui_x=1,2,3,4   # override

Requires pillow + numpy (``pip install pillow numpy``).
"""

from __future__ import annotations

import argparse
import sys
from dataclasses import dataclass, field
from pathlib import Path

try:
    import numpy as np
    from PIL import Image
except ImportError as exc:  # pragma: no cover - dependency guard
    print(f"error: {exc}; install with 'pip install pillow numpy'", file=sys.stderr)
    raise SystemExit(2)

ROOT_DIR = Path(__file__).resolve().parent.parent
DEFAULT_DIR = ROOT_DIR / "docs" / "screenshots" / "macos"

# Luminance above this counts as window decorations (title bar is white).
LIGHT = 200
# Windows of pixels used to decide "we are past the window".
BRIGHT_RUN = 60  # no bright pixel for this many rows/cols => past the edge
SHADOW_RUN = 20  # deep-shadow dark for this many rows => past the edge
SHADOW_MAX = 30
# A sustained bright run this long on the title row is window decorations.
RIGHT_RUN = 100
# Traffic-light button blob geometry (Retina pixels).
BLOB_MIN = 18
BLOB_MAX = 40
# Expected offsets of the red button centre from the window's top-left corner.
# Every native-gui example window in the 2026-09-17 capture set measures
# exactly (30, 30); foreign windows vary (System Settings uses (50, 50)), so
# the range both admits rendering jitter and rejects look-alike decorations.
LIGHT_OFFSET_MIN = 25
LIGHT_OFFSET_MAX = 37


@dataclass
class Detection:
    status: str  # ok | already | manual | suspect | fail
    reason: str = ""
    rect: tuple[int, int, int, int] | None = None  # x0, y0, x1, y1 (exclusive)
    notes: list[str] = field(default_factory=list)


@dataclass
class Lights:
    red_cx: int
    red_cy: int
    red_x0: int
    red_y0: int
    green_x1: int


def _luminance(rgb: np.ndarray) -> np.ndarray:
    return rgb[..., 0] * 0.299 + rgb[..., 1] * 0.587 + rgb[..., 2] * 0.114


def _color_blobs(mask: np.ndarray, y_limit: int) -> list[tuple[int, int, int, int]]:
    """Return (x0, x1, y0, y1) blobs of plausible traffic-light size."""
    ys, xs = np.nonzero(mask)
    keep = ys < y_limit
    ys, xs = ys[keep], xs[keep]
    if ys.size == 0:
        return []
    # Group rows into bands so each connected blob's rows stay together.
    rows, counts = np.unique(ys, return_counts=True)
    rows = rows[counts >= 4]
    if rows.size == 0:
        return []
    bands: list[list[int]] = [[int(rows[0])]]
    for y in rows[1:]:
        if y - bands[-1][-1] <= 3:
            bands[-1].append(int(y))
        else:
            bands.append([int(y)])
    blobs = []
    for band in bands:
        sel = (ys >= band[0]) & (ys <= band[-1])
        x0, x1 = int(xs[sel].min()), int(xs[sel].max())
        w, h = x1 - x0 + 1, band[-1] - band[0] + 1
        if BLOB_MIN <= w <= BLOB_MAX and BLOB_MIN <= h <= BLOB_MAX:
            blobs.append((x0, x1, band[0], band[-1]))
    return blobs


def find_traffic_lights(rgb: np.ndarray, lum: np.ndarray) -> list[Lights]:
    """Locate candidate red/yellow/green title-bar triples.

    Other windows on screen can carry a matching triple, so each candidate is
    additionally validated by the bright title bar between the red and yellow
    buttons; the example window's white title bar passes, dark title bars do
    not. Callers treat more than one surviving candidate as an ambiguous
    capture (two example windows on screen at once).
    """
    r = rgb[..., 0].astype(np.int16)
    g = rgb[..., 1].astype(np.int16)
    b = rgb[..., 2].astype(np.int16)
    y_limit = int(rgb.shape[0] * 0.6)
    reds = _color_blobs((r > 200) & (g < 130) & (b < 130) & (r - g > 90) & (r - b > 90), y_limit)
    yellows = _color_blobs((r > 220) & (g > 160) & (g < 215) & (b < 115), y_limit)
    greens = _color_blobs((g > 170) & (r < 125) & (b < 125) & (g - r > 70), y_limit)
    found: list[Lights] = []
    for rx0, rx1, ry0, ry1 in reds:
        rcx, rcy = (rx0 + rx1) // 2, (ry0 + ry1) // 2
        for yx0, yx1, yy0, yy1 in yellows:
            ycx = (yx0 + yx1) // 2
            if abs(((yy0 + yy1) // 2) - rcy) > 6 or not (34 <= ycx - rcx <= 58):
                continue
            for gx0, gx1, gy0, gy1 in greens:
                gcx = (gx0 + gx1) // 2
                if abs(((gy0 + gy1) // 2) - rcy) > 6 or not (68 <= gcx - rcx <= 116):
                    continue
                if abs((ycx - rcx) - (gcx - ycx)) > 8:
                    continue
                # Context check: title bar between the red and yellow buttons is
                # bright for the example window, dark for editor windows.
                gap = lum[ry0 : ry1 + 1 : 2, rx1 + 4 : rx1 + 15]
                if gap.size == 0 or (gap > LIGHT).mean() < 0.9:
                    continue
                found.append(Lights(rcx, rcy, rx0, ry0, gx1))
    return found


def _walk_light(lum_line: np.ndarray, start: int, step: int) -> int:
    """Walk while bright; return the first non-bright index (clamped)."""
    i = start
    while 0 <= i < len(lum_line) and lum_line[i] > LIGHT:
        i += step
    return min(max(i, 0), len(lum_line) - 1)


def _last_bright_run_end(bright: np.ndarray, min_run: int) -> int | None:
    """End index (exclusive) of the last run of >= min_run bright pixels."""
    best_end = None
    run = 0
    for i, v in enumerate(bright):
        if v:
            run += 1
        else:
            if run >= min_run:
                best_end = i
            run = 0
    if run >= min_run:
        best_end = len(bright)
    return best_end


def _first_quiet(lum_line: np.ndarray, start: int, run: int, threshold: float) -> int | None:
    """First index >= start whose following ``run`` pixels are all <= threshold."""
    if start + run > len(lum_line):
        return None
    conv = np.convolve((lum_line[start:] <= threshold).astype(np.int16), np.ones(run, np.int16), "valid")
    hits = np.nonzero(conv == run)[0]
    return start + int(hits[0]) if hits.size else None


def _median_bottom(lum: np.ndarray, left: int, right: int, start: int, run: int, threshold: float) -> int | None:
    candidates = [b for x in range(left + 40, right - 40, 40) if (b := _first_quiet(lum[:, x], start, run, threshold)) is not None]
    return int(np.median(candidates)) if candidates else None


def detect_window(rgb: np.ndarray) -> Detection:
    h, w = rgb.shape[:2]
    lum = _luminance(rgb)
    candidates = find_traffic_lights(rgb, lum)
    if not candidates:
        return Detection("fail", "no example-window title bar in capture (window missing; re-capture)")
    if len(candidates) > 1:
        return Detection("fail", f"{len(candidates)} example-window title bars on screen (leftover window; re-capture)")
    lights = candidates[0]
    cx, cy = lights.red_cx, lights.red_cy
    top = _walk_light(lum[:cy, cx], lights.red_y0 - 3, -1) + 1
    left = _walk_light(lum[cy, :cx], lights.red_x0 - 3, -1) + 1

    right = _last_bright_run_end(lum[cy] > LIGHT, RIGHT_RUN)
    if right is None or right <= lights.green_x1:
        right = _first_quiet(lum[cy], lights.green_x1 + 6, BRIGHT_RUN, LIGHT) or w

    start = top + max(BRIGHT_RUN, 80)
    bottom = _median_bottom(lum, left, right, start, BRIGHT_RUN, LIGHT)
    mode = "bright"
    if bottom is None or bottom - top < 250:
        bottom = _median_bottom(lum, left, right, top + 200, SHADOW_RUN, SHADOW_MAX)
        mode = "shadow"
    if bottom is None:
        bottom = h

    notes: list[str] = []
    status = "ok"
    dx, dy = lights.red_cx - left, lights.red_cy - top
    if not (LIGHT_OFFSET_MIN <= dx <= LIGHT_OFFSET_MAX) or not (LIGHT_OFFSET_MIN <= dy <= LIGHT_OFFSET_MAX):
        status = "suspect"
        notes.append(f"light offset ({dx},{dy}) outside expected range")
    if right >= w - 2 and w - left < 0.97 * w:
        status = "suspect"
        notes.append("right edge not found before image border")
    if bottom >= h - 2 and h - top < 0.97 * h:
        status = "suspect"
        notes.append("bottom edge not found before image border")
    if bottom - top < 150 or right - left < 200:
        status = "suspect"
        notes.append(f"implausible window size {right - left}x{bottom - top}")
    if left <= 2 and top <= 2 and right >= w - 2 and bottom >= h - 2:
        return Detection("already", "window fills the frame; capture is already tight", (0, 0, w, h))
    if status == "ok":
        # The crop must end on the window: just inside the right edge is title
        # decorations, and just below the bottom edge is shadow/dark background.
        mid_x = (left + right) // 2
        if lum[cy, right - 2] <= LIGHT:
            status = "suspect"
            notes.append("pixel inside right edge is not bright decoration")
        elif lum[min(bottom + 2, h - 1), mid_x] > 90:
            status = "suspect"
            notes.append("pixel below bottom edge is not dark background")
        else:
            notes.append(f"lights at ({dx},{dy}) from corner; bottom mode {mode}")
    return Detection(status, "; ".join(notes), (left, top, right, bottom))


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Crop macOS captures to the example window.")
    parser.add_argument("paths", nargs="*", type=Path, default=[], help="PNG files or directories (default: docs/screenshots/macos)")
    parser.add_argument("--write", action="store_true", help="overwrite PNGs in place (default: dry-run report)")
    parser.add_argument("--out-dir", type=Path, help="write crops to a different directory instead of in place")
    parser.add_argument(
        "--rect",
        action="append",
        default=[],
        metavar="STEM=X,Y,W,H",
        help="manual crop box (pixels) for one file stem; bypasses detection",
    )
    parser.add_argument(
        "--skip",
        action="append",
        default=[],
        metavar="STEM",
        help="leave a file untouched (e.g. capture shows the wrong window; needs re-capture)",
    )
    return parser


def collect_pngs(paths: list[Path]) -> list[Path]:
    files: list[Path] = []
    for p in paths or [DEFAULT_DIR]:
        if p.is_dir():
            files.extend(sorted(p.rglob("*.png")))
        elif p.suffix.lower() == ".png":
            files.append(p)
        else:
            print(f"warn: ignoring {p}", file=sys.stderr)
    return files


def parse_rects(specs: list[str]) -> dict[str, tuple[int, int, int, int]]:
    rects: dict[str, tuple[int, int, int, int]] = {}
    for spec in specs:
        stem, _, values = spec.partition("=")
        try:
            x, y, w, h = (int(v) for v in values.replace(" ", "").split(","))
        except ValueError:
            raise SystemExit(f"error: bad --rect '{spec}' (want stem=x,y,w,h)")
        rects[stem] = (x, y, x + w, y + h)
    return rects


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    overrides = parse_rects(args.rect)
    skip = set(args.skip)
    files = collect_pngs(args.paths)
    if not files:
        print("no PNGs found", file=sys.stderr)
        return 1

    print(f"{'status':<8} {'file':<44} {'crop x,y,w,h':<26} detail")
    print("-" * 110)
    unresolved = 0
    written = 0
    for path in files:
        with Image.open(path) as im:
            rgb = np.asarray(im.convert("RGB"))
        stem = path.stem
        if stem in skip:
            det = Detection("skip", "excluded by --skip")
        elif stem in overrides:
            x0, y0, x1, y1 = overrides[stem]
            det = Detection("manual", "manual --rect", (x0, y0, x1, y1))
        else:
            det = detect_window(rgb)
        rect_txt = ""
        if det.rect:
            x0, y0, x1, y1 = det.rect
            rect_txt = f"{x0},{y0},{x1 - x0},{y1 - y0}"
        print(f"{det.status:<8} {str(path.relative_to(ROOT_DIR) if path.is_relative_to(ROOT_DIR) else path):<44} {rect_txt:<26} {det.reason}")

        if det.status in ("fail", "skip", "suspect"):
            unresolved += 1
            continue
        if det.status in ("ok", "manual"):
            if args.write or args.out_dir:
                x0, y0, x1, y1 = det.rect
                crop = Image.fromarray(rgb[y0:y1, x0:x1])
                if args.out_dir:
                    dest = args.out_dir / path.name
                    dest.parent.mkdir(parents=True, exist_ok=True)
                else:
                    dest = path
                crop.save(dest)
                written += 1
    print("-" * 110)
    print(f"{len(files)} files, {written} written, {unresolved} unresolved")
    return 1 if unresolved else 0


if __name__ == "__main__":
    raise SystemExit(main())
