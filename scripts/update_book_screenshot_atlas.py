#!/usr/bin/env python3
"""Generate the book's complete screenshot atlas from the shared manifest."""

from __future__ import annotations

import argparse
import json
import sys
from collections import Counter
from pathlib import Path, PurePosixPath


ROOT = Path(__file__).resolve().parents[1]
MANIFEST_PATH = ROOT / "docs" / "screenshots" / "manifest.json"
OUTPUT_PATH = ROOT / "book" / "appendices" / "ap-g-screenshot-atlas.md"

PLATFORMS = (
    ("windows", "Windows · Win32", "Win32 Native"),
    ("macos", "macOS · Cocoa", "Cocoa AppKit"),
    ("linux", "Linux · GTK4", "GTK4 Adwaita"),
    ("web", "Web · WASM", "HTML5 DOM"),
    ("tui", "TUI · Cell Grid", "Terminal Grid"),
)
CATEGORY_ORDER = ("application", "demo", "widget")
CATEGORY_TITLES = {
    "application": "Applications",
    "demo": "Demos",
    "widget": "Widgets",
}


def load_manifest() -> dict:
    try:
        return json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise ValueError(f"cannot read {MANIFEST_PATH}: {exc}") from exc


def relative_screenshot_path(raw_path: str) -> str:
    path = PurePosixPath(raw_path)
    if path.is_absolute() or ".." in path.parts:
        raise ValueError(f"unsafe screenshot path in manifest: {raw_path!r}")
    return (Path("../../docs") / Path(*path.parts)).as_posix()


def cell_markup(entry: dict, platform: str, label: str, technology: str) -> str:
    info = entry["platforms"].get(platform, {})
    status = info.get("status", "pending")
    if status == "captured":
        raw_path = info.get("path")
        if not raw_path:
            raise ValueError(f"{entry['id']} / {platform}: captured cell has no path")
        relative_path = relative_screenshot_path(raw_path)
        absolute_path = (ROOT / "docs" / Path(*PurePosixPath(raw_path).parts)).resolve()
        if not absolute_path.is_relative_to(ROOT / "docs" / "screenshots"):
            raise ValueError(f"{entry['id']} / {platform}: path leaves docs/screenshots")
        if not absolute_path.is_file():
            raise ValueError(f"{entry['id']} / {platform}: missing {raw_path}")
        alt = f"{entry['title']} screenshot on {label}"
        return (
            f"[![{alt}]({relative_path})]({relative_path})"
            f"<br><sub>{technology}</sub>"
        )
    if status == "unsupported":
        return "*Unsupported*"
    if status == "pending":
        return "*Pending capture*"
    return f"*{status.replace('_', ' ').title()}*"


def render(manifest: dict) -> str:
    entries = manifest.get("entries")
    if not isinstance(entries, list):
        raise ValueError("manifest has no entries list")

    seen_ids: set[str] = set()
    counts: Counter[str] = Counter()
    captured = 0
    for entry in entries:
        example_id = entry.get("id")
        if not example_id or example_id in seen_ids:
            raise ValueError(f"manifest contains a missing or duplicate example id: {example_id!r}")
        seen_ids.add(example_id)
        for platform, _, _ in PLATFORMS:
            if entry.get("platforms", {}).get(platform, {}).get("status") == "captured":
                counts[platform] += 1
                captured += 1

    updated = str(manifest.get("last_updated", "unknown"))[:10]
    lines = [
        "# Appendix G — Complete Screenshot Atlas",
        "",
        "This atlas is generated from [`docs/screenshots/manifest.json`](../../docs/screenshots/manifest.json). "
        "Each comparison row uses the same example across Windows Win32, macOS Cocoa, Linux GTK4, Web WASM, "
        "and TUI Cell Grid. Captured thumbnails link to their full-resolution PNGs; pending and unsupported "
        "cells keep their manifest status visible.",
        "",
        f"**Manifest snapshot:** {updated} · {len(entries)} examples · {captured} captured screenshots "
        f"(Windows {counts['windows']}/{len(entries)}, macOS {counts['macos']}/{len(entries)}, "
        f"Linux {counts['linux']}/{len(entries)}, Web {counts['web']}/{len(entries)}, "
        f"TUI {counts['tui']}/{len(entries)}).",
        "",
        "A valid manifest proves that each captured file exists and passes the gallery's mechanical checks. "
        "It does not prove that the image matches current code or that the layout is correct. Read the "
        "comparison notes in [Chapter 25](../part-4-quality/ch-25-screenshots-visual-qa.md) and consult "
        "the active backlog before making a parity claim.",
        "",
    ]

    ordered_categories = list(CATEGORY_ORDER)
    other_categories = sorted(
        {entry.get("category", "other") for entry in entries} - set(CATEGORY_ORDER)
    )
    ordered_categories.extend(other_categories)

    figure = 0
    for category in ordered_categories:
        category_entries = [
            entry for entry in entries if entry.get("category", "other") == category
        ]
        if not category_entries:
            continue
        title = CATEGORY_TITLES.get(category, category.replace("_", " ").title())
        lines.extend([f"## {title}", ""])

        for entry in category_entries:
            figure += 1
            label = f"**{entry['title']}** (`{entry['id']}`)"
            lines.append(label)
            lines.append("")
            lines.append("| " + " | ".join(p[1] for p in PLATFORMS) + " |")
            lines.append("|" + "|".join(":---:" for _ in PLATFORMS) + "|")
            cells = [
                cell_markup(entry, platform, platform_label, technology)
                for platform, platform_label, technology in PLATFORMS
            ]
            lines.append("| " + " | ".join(cells) + " |")
            lanes = ", ".join(p[1].replace(" · ", " ") for p in PLATFORMS)
            lines.append("")
            lines.append(
                f"*Figure G.{figure}: {entry['title']} (`{entry['id']}`) across {lanes}.*"
            )
            lines.append("")

    lines.extend(
        [
            "*Sources:* `scripts/update_book_screenshot_atlas.py`, `docs/screenshots/manifest.json`, "
            "`docs/screenshots/{windows,macos,linux,web,tui}/`.",
            "",
            "**See also:** [Chapter 25 — Screenshots and Visual QA](../part-4-quality/ch-25-screenshots-visual-qa.md).",
            "",
        ]
    )
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="fail if the generated atlas differs from the manifest",
    )
    args = parser.parse_args()

    try:
        expected = render(load_manifest())
    except ValueError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1

    if args.check:
        try:
            actual = OUTPUT_PATH.read_text(encoding="utf-8")
        except OSError as exc:
            print(f"ERROR: cannot read {OUTPUT_PATH}: {exc}", file=sys.stderr)
            return 1
        if actual != expected:
            print(f"Screenshot atlas is stale: {OUTPUT_PATH}", file=sys.stderr)
            return 1
        print("Screenshot atlas is current.")
        return 0

    OUTPUT_PATH.write_text(expected, encoding="utf-8")
    print(f"Updated {OUTPUT_PATH.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
