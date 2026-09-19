#!/usr/bin/env python3
"""Content probe for committed screenshot cells (GALLERY-034 / B-491).

The widget-manifest verifier historically treated any PNG at or below 1 KB as
blank, which false-positives on legitimately sparse windows: the committed
``gui_widget_spin_box`` cell renders the value "4" with -/+ steppers in 857
bytes (B-477). This probe checks *content* instead of file size:

* the file must exceed ``--min-bytes`` (default 256) so empty/corrupt files
  still fail;
* at least ``--min-content`` (default 0.0005) of sampled pixels must differ
  from the dominant quantized colour by more than 24 (per channel) — a uniform
  frame fails while a sparse-but-real window passes (the sparsest committed
  cells — the GTK button windows — measure 0.0007; fully uniform frames
  measure 0.0000);
* ``--allow-blank`` exempts a cell that is empty *by design* (the Window
  widget example is an intentionally empty window).

Pillow is optional: when it is unavailable the probe degrades to the size
floor and says so, so the verifier keeps working on hosts and CI images
without Pillow.

Usage:
    python3 scripts/check_screenshot_content.py shot1.png [shot2.png ...]
    python3 scripts/check_screenshot_content.py --allow-blank gui_widget_window.png
    python3 scripts/check_screenshot_content.py --self-test
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

try:
    from PIL import Image
except ImportError:  # pragma: no cover - exercised only without Pillow
    Image = None

SAMPLE_MAX = 240
QUANTUM = 32
CHANNEL_DELTA = 24
DEFAULT_MIN_BYTES = 256
DEFAULT_MIN_CONTENT = 0.0005


def content_fraction(image: "Image.Image") -> float:
    """Fraction of sampled pixels that differ from the dominant colour."""
    image = image.convert("RGB")
    width, height = image.size
    scale = min(1.0, SAMPLE_MAX / max(width, height))
    sampled = (max(1, int(width * scale)), max(1, int(height * scale)))
    if sampled != (width, height):
        image = image.resize(sampled)
    pixels = list(image.getdata())
    buckets: dict[tuple[int, int, int], int] = {}
    for red, green, blue in pixels:
        key = (red // QUANTUM, green // QUANTUM, blue // QUANTUM)
        buckets[key] = buckets.get(key, 0) + 1
    modal = max(buckets, key=lambda key: buckets[key])
    target = tuple(channel * QUANTUM + QUANTUM // 2 for channel in modal)
    different = sum(
        1
        for red, green, blue in pixels
        if max(
            abs(red - target[0]), abs(green - target[1]), abs(blue - target[2])
        )
        > CHANNEL_DELTA
    )
    return different / len(pixels)


def check(
    path: str | Path,
    min_bytes: int = DEFAULT_MIN_BYTES,
    min_content: float = DEFAULT_MIN_CONTENT,
    allow_blank: bool = False,
) -> str | None:
    """Return a problem description for a screenshot, or None when it passes."""
    png = Path(path)
    if not png.is_file():
        return "file missing"
    size = png.stat().st_size
    if size < min_bytes:
        return f"blank/too small ({size} bytes < {min_bytes})"
    if allow_blank:
        return None
    if Image is None:
        # Degraded mode: size floor only (kept deliberately loud).
        return None if size > min_bytes else f"blank/too small ({size} bytes)"
    try:
        with Image.open(png) as image:
            fraction = content_fraction(image)
    except Exception as exc:  # noqa: BLE001 - report any decode failure
        return f"unreadable ({exc})"
    if fraction < min_content:
        return f"uniform frame (content {fraction:.4f} < {min_content})"
    return None


def self_test() -> int:
    """Fixture round-trip: sparse-valid passes, uniform fails, tiny fails."""
    if Image is None:
        print("check_screenshot_content self-test: SKIPPED (Pillow unavailable)")
        return 3

    import tempfile

    from PIL import ImageDraw

    failures = 0
    with tempfile.TemporaryDirectory() as tmp:
        sparse = Path(tmp) / "sparse.png"
        image = Image.new("RGB", (640, 480), (248, 248, 249))
        draw = ImageDraw.Draw(image)
        draw.rectangle([16, 16, 200, 44], fill=(255, 255, 255), outline=(60, 60, 60))
        draw.line([24, 30, 192, 30], fill=(30, 30, 30), width=2)
        image.save(sparse)
        if check(sparse) is None:
            print("  ok: sparse-but-real window passes")
        else:
            failures += 1
            print(f"  FAIL: sparse window rejected: {check(sparse)}")

        # A single small widget must pass even though it covers far less than
        # one percent of the window (the committed GTK button cells do).
        sliver = Path(tmp) / "sliver.png"
        small = Image.new("RGB", (640, 480), (248, 248, 249))
        ImageDraw.Draw(small).rectangle(
            [16, 16, 90, 30], fill=(255, 255, 255), outline=(60, 60, 60)
        )
        small.save(sliver)
        if check(sliver) is None:
            print("  ok: single-small-widget window passes")
        else:
            failures += 1
            print(f"  FAIL: small-widget window rejected: {check(sliver)}")

        uniform = Path(tmp) / "uniform.png"
        Image.new("RGB", (640, 480), (240, 240, 240)).save(uniform)
        problem = check(uniform)
        if problem and problem.startswith("uniform frame"):
            print("  ok: uniform frame rejected")
        else:
            failures += 1
            print(f"  FAIL: uniform frame accepted ({problem})")

        tiny = Path(tmp) / "tiny.png"
        tiny.write_bytes(b"\x89PNG\r\n\x1a\n" + b"\0" * 90)
        problem = check(tiny)
        if problem and problem.startswith("blank/too small"):
            print("  ok: tiny file rejected by size floor")
        else:
            failures += 1
            print(f"  FAIL: tiny file accepted ({problem})")

        if check(uniform, allow_blank=True) is None:
            print("  ok: allow_blank exempts a by-design empty cell")
        else:
            failures += 1
            print("  FAIL: allow_blank did not exempt the uniform fixture")

    print(
        "check_screenshot_content self-test: "
        f"{'PASS' if failures == 0 else 'FAIL'} ({failures} failures)"
    )
    return 1 if failures else 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Check screenshot cells for content")
    parser.add_argument("paths", nargs="*", help="PNG files to check")
    parser.add_argument("--min-bytes", type=int, default=DEFAULT_MIN_BYTES)
    parser.add_argument("--min-content", type=float, default=DEFAULT_MIN_CONTENT)
    parser.add_argument(
        "--allow-blank",
        action="store_true",
        help="accept a uniform frame (empty-by-design cells)",
    )
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()
    if not args.paths:
        parser.error("give at least one PNG path (or use --self-test)")

    failed = False
    for path in args.paths:
        problem = check(
            path,
            min_bytes=args.min_bytes,
            min_content=args.min_content,
            allow_blank=args.allow_blank,
        )
        if problem:
            failed = True
            print(f"FAIL {path}: {problem}")
        else:
            print(f"ok   {path}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
