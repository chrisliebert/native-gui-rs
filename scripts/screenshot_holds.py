#!/usr/bin/env python3
"""Screenshot lanes withheld from book comparison figures.

`docs/screenshots/comparison-holds.json` lists (example, lane) captures that
must not be shown next to the other lanes because they show a different
application state or a visible defect (overlapping, clipped, missing or
collapsed controls). Book figures and the Appendix G atlas print a
"Withheld" cell for those lanes instead of the image, and `check_book.py`
fails if a held capture is shown. A hold is removed only after the lane is
recaptured from a commit that fixes the cause and the row has been inspected
side by side. Source PNGs are never edited.
"""

from __future__ import annotations

import json
import re
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]
HOLDS_PATH = ROOT / "docs" / "screenshots" / "comparison-holds.json"
LANES = ("windows", "macos", "linux", "web", "tui")

# `docs/screenshots/<lane>/<group>/<example>.png` as referenced from Markdown.
SCREENSHOT_REF_RE = re.compile(
    r"docs/screenshots/(?P<lane>windows|macos|linux|web|tui)/"
    r"(?P<group>[a-z]+)/(?P<example>[A-Za-z0-9_]+)\.png"
)


def load_holds(path: Path = HOLDS_PATH) -> dict[tuple[str, str], dict]:
    """(example, lane) -> hold entry; validates the file shape."""
    data = json.loads(path.read_text(encoding="utf-8"))
    holds: dict[tuple[str, str], dict] = {}
    for entry in data.get("holds", []):
        example = entry.get("example", "")
        lane = entry.get("lane", "")
        if lane not in LANES or not re.fullmatch(r"[A-Za-z0-9_]+", example):
            raise ValueError(f"bad comparison hold: {entry!r}")
        if not entry.get("reason") or not re.fullmatch(r"B-\d+", entry.get("backlog", "")):
            raise ValueError(f"comparison hold needs a reason and a backlog id: {entry!r}")
        key = (example, lane)
        if key in holds:
            raise ValueError(f"duplicate comparison hold: {key}")
        holds[key] = entry
    return holds


def withheld_text(entry: dict) -> str:
    """Markdown emphasis shown in place of a held capture."""
    return f"*Withheld: {entry['reason']} ({entry['backlog']}).*"


def held_references(text: str, holds: dict[tuple[str, str], dict]) -> list[tuple[int, str, str]]:
    """(line, example, lane) for every held capture shown as an image in `text`.

    Only image references count (`![..](..)` or `<img src=..>`); a plain link
    to the full-resolution PNG in prose is not a figure.
    """
    found = []
    image_re = re.compile(r"!\[[^\]]*\]\(([^)]+)\)|<img\b[^>]*\bsrc=\"([^\"]+)\"")
    for number, line in enumerate(text.splitlines(), 1):
        for match in image_re.finditer(line):
            ref = SCREENSHOT_REF_RE.search(match.group(1) or match.group(2) or "")
            if ref and (ref.group("example"), ref.group("lane")) in holds:
                found.append((number, ref.group("example"), ref.group("lane")))
    return found


_CELL_IMAGE_RE = re.compile(
    r"\[!\[[^\]]*\]\((?P<path>[^)]+)\)\]\([^)]+\)"  # [![alt](path)](path)
    r"|\[<img\b[^>]*\bsrc=\"(?P<html>[^\"]+)\"[^>]*>\]\([^)]+\)"  # [<img src=..>](path)
)


def withhold_cells(text: str, holds: dict[tuple[str, str], dict]) -> str:
    """Replaces linked images of held captures with their Withheld text."""

    def replace(match: re.Match) -> str:
        ref = SCREENSHOT_REF_RE.search(match.group("path") or match.group("html") or "")
        if not ref:
            return match.group(0)
        entry = holds.get((ref.group("example"), ref.group("lane")))
        return withheld_text(entry) if entry else match.group(0)

    return _CELL_IMAGE_RE.sub(replace, text)


def relative(path: str) -> str:
    return PurePosixPath(path).as_posix()
