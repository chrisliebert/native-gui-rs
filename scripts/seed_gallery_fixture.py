#!/usr/bin/env python3
"""Seed the `gui_photo_gallery` capture fixture from the project's own screenshots.

B-450/B-473 follow-up: the photo-gallery capture lanes pin `NGRS_GALLERY_FOLDER`
at a scratch folder so no lane ever scans (or commits) a personal photo
library. That folder used to hold synthetic color swatches; it now harvests a
deterministic, lane-spread selection of the committed gallery captures under
`docs/screenshots/`, so the gallery cell shows real native-gui-rs UI instead
of placeholder art. The selection is stable across runs and machines: files
are ranked per lane (`apps/` first, then `demos/`, then `widgets/`, then
alphabetical) and picked round-robin across the lanes.

Layout of the source tree (one directory per capture lane):

    docs/screenshots/<lane>/<category>/<example>.png

`gui_photo_gallery.png` itself is skipped (a capture of the gallery showing
the gallery would be self-referential), as is any `logs/` directory. When the
checkout has no captures yet (a fresh clone before its first capture run), the
script falls back to generating the original solid-color sample set with a
pure-stdlib PNG writer, so every lane stays runnable without Pillow.

Usage:
    python3 scripts/seed_gallery_fixture.py \
        --screenshots docs/screenshots \
        --dest target/capture-samples/b243-samples

    python3 scripts/seed_gallery_fixture.py --self-test
"""

from __future__ import annotations

import argparse
import struct
import sys
import tempfile
import zlib
from pathlib import Path

DEFAULT_LANES = ("linux-xfce4", "linux", "windows", "macos")
EXCLUDED_STEMS = {"gui_photo_gallery"}
CATEGORY_ORDER = ("apps", "demos", "widgets")
FALLBACK_PALETTE = (
    (0xC0, 0x39, 0x2B),
    (0xE6, 0x7E, 0x22),
    (0xF1, 0xC4, 0x0F),
    (0x2E, 0xCC, 0x71),
    (0x1A, 0xBC, 0x9C),
    (0x34, 0x98, 0xDB),
    (0x9B, 0x59, 0xB6),
    (0x34, 0x49, 0x5E),
    (0xE7, 0x4C, 0x3C),
    (0x16, 0xA0, 0x85),
    (0x8E, 0x44, 0xAD),
    (0xD3, 0x54, 0x00),
)


def _rank(path: Path) -> tuple[int, str]:
    """Category rank first (`apps` before `demos` before `widgets`), then path."""
    parts = path.as_posix()
    for index, folder in enumerate(CATEGORY_ORDER):
        if f"/{folder}/" in parts:
            return (index, parts)
    return (len(CATEGORY_ORDER), parts)


def collect(screenshots: Path, lanes: tuple[str, ...]) -> list[Path]:
    """All eligible captures, ranked per lane and interleaved round-robin."""
    per_lane: list[list[Path]] = []
    for lane in lanes:
        root = screenshots / lane
        if not root.is_dir():
            continue
        files = [
            path
            for path in root.rglob("*.png")
            if path.stem not in EXCLUDED_STEMS and "logs" not in path.parts
        ]
        files.sort(key=_rank)
        if files:
            per_lane.append(files)

    selected: list[Path] = []
    index = 0
    while True:
        progressed = False
        for lane_files in per_lane:
            if index < len(lane_files):
                selected.append(lane_files[index])
                progressed = True
        if not progressed:
            return selected
        index += 1


def png_size(path: Path) -> tuple[int, int] | None:
    """(width, height) for a readable PNG, else None."""
    try:
        header = path.read_bytes()[:24]
    except OSError:
        return None
    if len(header) < 24 or header[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return struct.unpack(">II", header[16:24])


def write_solid_png(path: Path, width: int, height: int, rgb: tuple[int, int, int]) -> None:
    """Minimal stdlib PNG writer for the fallback sample set."""

    def chunk(tag: bytes, payload: bytes) -> bytes:
        checksum = zlib.crc32(tag + payload) & 0xFFFFFFFF
        return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", checksum)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    row = b"\x00" + bytes(rgb) * width
    idat = zlib.compress(row * height, 9)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", ihdr)
        + chunk(b"IDAT", idat)
        + chunk(b"IEND", b"")
    )


def seed(screenshots: Path, dest: Path, lanes: tuple[str, ...], count: int) -> tuple[int, str]:
    """Populate `dest`; returns (files written, provenance note)."""
    dest.mkdir(parents=True, exist_ok=True)

    written = 0
    seen: set[str] = set()
    for source in collect(screenshots, lanes):
        if written >= count:
            break
        if png_size(source) is None:
            continue
        lane = source.relative_to(screenshots).parts[0]
        name = f"{lane}-{source.stem}.png"
        if name in seen:
            continue
        seen.add(name)
        (dest / name).write_bytes(source.read_bytes())
        written += 1

    if written > 0:
        return written, "project-screenshots"

    for index, rgb in enumerate(FALLBACK_PALETTE[:count], start=1):
        write_solid_png(dest / f"sample-{index:02d}.png", 320, 220, rgb)
        written += 1
    return written, "fallback-palette"


def self_test() -> int:
    """Fixture checks for the selection rules and the fallback writer."""
    failures = 0

    def check(condition: bool, label: str) -> None:
        nonlocal failures
        if not condition:
            failures += 1
            print(f"self-test FAIL: {label}")

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp) / "screenshots"
        # Two lanes; alphabetical order that would interleave badly without
        # the category rank, and one self-referential + log file to exclude.
        for lane in ("linux-xfce4", "windows"):
            for category in ("apps", "widgets"):
                folder = root / lane / category
                folder.mkdir(parents=True)
                for name in ("zzz_example", "aaa_example"):
                    write_solid_png(folder / f"{name}.png", 4, 4, (1, 2, 3))
            (root / lane / "apps" / "gui_photo_gallery.png").write_bytes(b"x")
            logs = root / lane / "logs"
            logs.mkdir()
            (logs / "lane.png").write_bytes(b"x")

        picked = collect(root, DEFAULT_LANES)
        check(len(picked) == 8, f"collects 8 eligible captures (got {len(picked)})")
        check(
            all("gui_photo_gallery" not in path.stem for path in picked),
            "skips gui_photo_gallery.png",
        )
        check(all("logs" not in path.parts for path in picked), "skips logs/")
        check(
            picked[0].parent.name == "apps" and picked[1].parent.name == "apps",
            "round-robin leads with apps across lanes",
        )
        check(
            [path.parent.parent.name for path in picked[:2]] == ["linux-xfce4", "windows"],
            "lanes interleave",
        )
        check(
            len({f"{path.parent.parent.name}-{path.stem}" for path in picked}) == 4,
            "lane-qualified names collapse duplicate stems deterministically",
        )

        dest = Path(tmp) / "dest"
        written, provenance = seed(root, dest, DEFAULT_LANES, 12)
        check(written == 4 and provenance == "project-screenshots", "seeds from captures")
        check(png_size(dest / "linux-xfce4-aaa_example.png") == (4, 4), "copies valid PNGs")
        check(len(list(dest.glob("*.png"))) == 4, "deduplicates repeated stems")

        empty = Path(tmp) / "empty"
        fallback_dest = Path(tmp) / "fallback"
        written, provenance = seed(empty, fallback_dest, DEFAULT_LANES, 12)
        check(written == 12 and provenance == "fallback-palette", "falls back to swatches")
        check(
            png_size(fallback_dest / "sample-01.png") == (320, 220),
            "fallback writes a valid 320x220 PNG",
        )

        first = [path.name for path in collect(root, DEFAULT_LANES)]
        second = [path.name for path in collect(root, DEFAULT_LANES)]
        check(first == second, "selection is deterministic")

    if failures:
        print(f"seed_gallery_fixture self-test: {failures} failure(s)")
        return 1
    print("seed_gallery_fixture self-test: all checks passed")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--screenshots", help="committed gallery root, e.g. docs/screenshots")
    parser.add_argument("--dest", help="fixture directory to (re)fill")
    parser.add_argument("--count", type=int, default=12, help="files to seed (default: 12)")
    parser.add_argument(
        "--lanes",
        default=",".join(DEFAULT_LANES),
        help="comma-separated lane directories, in interleave order",
    )
    parser.add_argument("--self-test", action="store_true", help="run fixture checks and exit")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    if not args.screenshots or not args.dest:
        parser.error("--screenshots and --dest are required unless --self-test is used")

    lanes = tuple(lane.strip() for lane in args.lanes.split(",") if lane.strip())
    written, provenance = seed(Path(args.screenshots), Path(args.dest), lanes, args.count)
    if provenance == "fallback-palette":
        print(
            "seed_gallery_fixture: no project captures found; wrote the generated "
            "sample fallback",
            file=sys.stderr,
        )
    print(f"seed_gallery_fixture: {written} files in {args.dest} ({provenance})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
