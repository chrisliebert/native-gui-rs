#!/usr/bin/env python3
"""Generate the book's complete screenshot atlas from the shared manifest."""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter
from pathlib import Path, PurePosixPath

sys.path.insert(0, str(Path(__file__).resolve().parent))
from screenshot_holds import load_holds, withheld_text  # noqa: E402


ROOT = Path(__file__).resolve().parents[1]
MANIFEST_PATH = ROOT / "docs" / "screenshots" / "manifest.json"
SHOWCASE_PATH = ROOT / "docs" / "screenshots" / "showcase.json"
OUTPUT_PATH = ROOT / "book" / "appendices" / "ap-g-screenshot-atlas.md"

PLATFORMS = (
    ("windows", "Windows · Win32", "Win32 Native"),
    ("macos", "macOS · Cocoa", "Cocoa AppKit"),
    ("linux", "Linux · GTK4", "GTK4 Adwaita"),
    ("web", "Web · WASM", "HTML5 DOM"),
    ("tui", "TUI · Cell Grid", "Terminal Grid"),
)

# Fixed inline display height (px) for every atlas comparison thumbnail.
# Normalizing display height keeps the cross-lane comparison rows visually even
# and baseline-aligned across each row regardless of each backend's native capture
# resolution (Cocoa Retina 2x, Win32 DPI scaling, Web, TUI cell grid).
ATLAS_THUMBNAIL_HEIGHT = 180
CATEGORY_ORDER = ("application", "demo", "widget")
CATEGORY_TITLES = {
    "application": "Applications",
    "demo": "Demos",
    "widget": "Widgets",
}


def load_json(path: Path) -> dict:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise ValueError(f"cannot read {path}: {exc}") from exc


def relative_screenshot_path(raw_path: str) -> str:
    path = PurePosixPath(raw_path)
    if path.is_absolute() or ".." in path.parts:
        raise ValueError(f"unsafe screenshot path in manifest: {raw_path!r}")
    return (Path("../../docs") / Path(*path.parts)).as_posix()


def cell_markup(
    entry: dict,
    platform: str,
    label: str,
    technology: str,
    thumbnail_height: int = ATLAS_THUMBNAIL_HEIGHT,
    holds: dict | None = None,
) -> str:
    info = entry["platforms"].get(platform, {})
    status = info.get("status", "pending")
    hold = (holds or {}).get((entry["id"], platform))
    if status == "captured" and hold:
        # Different app state or a visible defect: not shown next to the
        # other lanes until recaptured (docs/screenshots/comparison-holds.json).
        return f"{withheld_text(hold)}<br><sub>{technology}</sub>"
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
            f'[<img src="{relative_path}" alt="{alt}" height="{thumbnail_height}">]({relative_path})'
            f"<br><sub>{technology}</sub>"
        )
    if status == "unsupported":
        return "*Unsupported*"
    if status == "pending":
        return "*Pending capture*"
    return f"*{status.replace('_', ' ').title()}*"


def image_markup(
    alt: str,
    raw_path: str,
    technology: str,
    thumbnail_height: int = ATLAS_THUMBNAIL_HEIGHT,
) -> str:
    relative_path = relative_screenshot_path(raw_path)
    absolute_path = (ROOT / "docs" / Path(*PurePosixPath(raw_path).parts)).resolve()
    if not absolute_path.is_relative_to(ROOT / "docs" / "screenshots"):
        raise ValueError(f"screenshot path leaves docs/screenshots: {raw_path}")
    if not absolute_path.is_file():
        raise ValueError(f"missing screenshot: {raw_path}")
    return f'[<img src="{relative_path}" alt="{alt}" height="{thumbnail_height}">]({relative_path})<br><sub>{technology}</sub>'


def showcase_cell_markup(
    app_id: str,
    step_id: str,
    title: str,
    platform: str,
    label: str,
    technology: str,
    thumbnail_height: int = ATLAS_THUMBNAIL_HEIGHT,
) -> str:
    raw_path = PurePosixPath("screenshots", platform, "showcase", app_id, f"{step_id}.png")
    path = ROOT / "docs" / Path(*raw_path.parts)
    if not path.is_file():
        return "*Pending capture*"
    alt = f"{title} action screenshot on {label}"
    return image_markup(alt, raw_path.as_posix(), technology, thumbnail_height=thumbnail_height)


# Action states whose detail cannot be read at five-lane thumbnail size
# (r6b: each canvas ER capture printed about 120 px wide). Each captured
# lane is repeated below the row at the full text width.
PLATE_STEPS = {"gui_sqlite_explorer/er-diagram"}


def plate_markup(app_id: str, step_id: str, title: str) -> list[str]:
    lines = []
    for platform, label, technology in PLATFORMS:
        raw_path = PurePosixPath("screenshots", platform, "showcase", app_id, f"{step_id}.png")
        if not (ROOT / "docs" / Path(*raw_path.parts)).is_file():
            continue
        relative_path = relative_screenshot_path(raw_path.as_posix())
        lines.extend(
            [
                f'<p class="atlas-plate"><a href="{relative_path}"><img src="{relative_path}" '
                f'alt="{title} on {label}, full width"></a><br><sub>{label} · {technology}, full width</sub></p>',
                "",
            ]
        )
    return lines


def extract_existing_captions(output_path: Path) -> dict[str, str]:
    if not output_path.is_file():
        return {}
    captions: dict[str, str] = {}
    pattern = re.compile(
        r"^\*Figure G\.\d+:\s+.*?\(.*?`([a-z0-9_]+(?:/[a-z0-9_-]+)?)`.*?\)\s+across\s+[^\*]+?\.\s*(.*?)\*$",
        re.MULTILINE,
    )
    for m in pattern.finditer(output_path.read_text(encoding="utf-8")):
        key = m.group(1).strip()
        body = re.sub(r"^Withheld until recaptured:[^.]*\.\s*", "", m.group(2).strip())
        if body:
            captions[key] = body
    return captions


def render(
    manifest: dict,
    showcase_manifest: dict,
    existing_captions: dict[str, str] | None = None,
    thumbnail_height: int = ATLAS_THUMBNAIL_HEIGHT,
    holds: dict | None = None,
) -> str:
    holds = load_holds() if holds is None else holds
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

    showcase_apps = showcase_manifest.get("apps")
    if not isinstance(showcase_apps, list):
        raise ValueError("showcase manifest has no apps list")

    app_ids: set[str] = set()
    step_keys: set[tuple[str, str]] = set()
    showcase_counts: Counter[str] = Counter()
    showcase_captures: set[str] = set()
    for app in showcase_apps:
        app_id = app.get("app")
        if not app_id or app_id in app_ids or PurePosixPath(app_id).name != app_id:
            raise ValueError(f"showcase manifest has an unsafe or duplicate app id: {app_id!r}")
        app_ids.add(app_id)
        steps = app.get("steps")
        if not isinstance(steps, list):
            raise ValueError(f"showcase app {app_id} has no steps list")
        for step in steps:
            step_id = step.get("id")
            key = (app_id, step_id or "")
            if not step_id or PurePosixPath(step_id).name != step_id or key in step_keys:
                raise ValueError(f"showcase manifest has an unsafe or duplicate step id: {key!r}")
            step_keys.add(key)
            for platform, _, _ in PLATFORMS:
                raw_path = PurePosixPath(
                    "screenshots", platform, "showcase", app_id, f"{step_id}.png"
                )
                if (ROOT / "docs" / Path(*raw_path.parts)).is_file():
                    showcase_counts[platform] += 1
                    showcase_captures.add(raw_path.as_posix())

    for platform, _, _ in PLATFORMS:
        showcase_dir = ROOT / "docs" / "screenshots" / platform / "showcase"
        if not showcase_dir.exists():
            continue
        for path in showcase_dir.rglob("*.png"):
            raw_path = path.relative_to(ROOT / "docs").as_posix()
            if raw_path not in showcase_captures:
                raise ValueError(f"unlisted showcase screenshot: docs/{raw_path}")

    updated = str(manifest.get("last_updated", "unknown"))[:10]
    lines = [
        "# Appendix G — Complete Screenshot Atlas",
        "",
        "This atlas is generated from the primary and action-state screenshot catalogs: "
        "[`docs/screenshots/manifest.json`](../../docs/screenshots/manifest.json) and "
        "[`docs/screenshots/showcase.json`](../../docs/screenshots/showcase.json). "
        "Each comparison row uses the same example across Windows Win32, macOS Cocoa, Linux GTK4, Web WASM, "
        "and TUI Cell Grid. Captured thumbnails link to their full-resolution PNGs; in the printed book every "
        "lane of a row sits in an identical frame at one shared scale. Cells without an image are labeled Pending Capture, Unsupported, "
        "or Withheld. A withheld capture shows a different application state from the other lanes or a "
        "visible defect; it is listed with its backlog row in "
        "[`docs/screenshots/comparison-holds.json`](../../docs/screenshots/comparison-holds.json) and stays "
        "out of the comparison until it is recaptured.",
        "",
        f"**Example-matrix snapshot:** {updated} · {len(entries)} examples · {captured} captured screenshots "
        f"(Windows {counts['windows']}/{len(entries)}, macOS {counts['macos']}/{len(entries)}, "
        f"Linux {counts['linux']}/{len(entries)}, Web {counts['web']}/{len(entries)}, "
        f"TUI {counts['tui']}/{len(entries)}).",
        "",
        f"**Action showcases:** {len(step_keys)} states across {len(showcase_apps)} applications · "
        f"{sum(showcase_counts.values())} captured PNGs "
        f"(Windows {showcase_counts['windows']}, macOS {showcase_counts['macos']}, "
        f"Linux {showcase_counts['linux']}, Web {showcase_counts['web']}, "
        f"TUI {showcase_counts['tui']}).",
        "",
        "The screenshot verification scripts check catalog references and image files. They do not prove that "
        "an image matches current code or that its layout is correct. Read the "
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
                cell_markup(
                    entry,
                    platform,
                    platform_label,
                    technology,
                    thumbnail_height=thumbnail_height,
                    holds=holds,
                )
                for platform, platform_label, technology in PLATFORMS
            ]
            lines.append("| " + " | ".join(cells) + " |")
            held = [
                p[1].replace(" · ", " ")
                for p in PLATFORMS
                if (entry["id"], p[0]) in holds
                and entry["platforms"].get(p[0], {}).get("status") == "captured"
            ]
            lanes = ", ".join(
                p[1].replace(" · ", " ")
                for p in PLATFORMS
                if p[1].replace(" · ", " ") not in held
                and entry["platforms"].get(p[0], {}).get("status") == "captured"
            ) or "no lane yet"
            lines.append("")
            caption = f"*Figure G.{figure}: {entry['title']} (`{entry['id']}`) across {lanes}."
            if held:
                # Held lanes show a different state or a defect; earlier notes
                # that explained the differences away are dropped.
                caption += f" Withheld until recaptured: {', '.join(held)}."
            else:
                extra_note = (existing_captions or {}).get(entry["id"])
                if extra_note:
                    caption += f" {extra_note}"
            lines.append(caption + "*")
            lines.append("")

    lines.extend(
        [
            "## Action showcase states",
            "",
            "These captures show named results reached through an app action. A missing lane cell means that state has no screenshot in the showcase catalog yet.",
            "",
        ]
    )
    example_titles = {entry["id"]: entry["title"] for entry in entries}
    for app in showcase_apps:
        app_id = app["app"]
        app_title = example_titles.get(app_id, app_id)
        lines.extend([f"### {app_title} (`{app_id}`)", ""])
        for step in app["steps"]:
            step_id = step["id"]
            step_title = step["title"]
            figure += 1
            lines.append(f"**{step_title}** (`{step_id}`) — {step['description']}")
            lines.append("")
            lines.append(f"Trigger: {step['trigger']}.")
            lines.append("")
            lines.append("| " + " | ".join(p[1] for p in PLATFORMS) + " |")
            lines.append("|" + "|".join(":---:" for _ in PLATFORMS) + "|")
            cells = []
            for platform, platform_label, technology in PLATFORMS:
                cell = showcase_cell_markup(
                    app_id,
                    step_id,
                    f"{app_title} — {step_title}",
                    platform,
                    platform_label,
                    technology,
                    thumbnail_height=thumbnail_height,
                )
                cells.append(cell)
            lines.append("| " + " | ".join(cells) + " |")
            # Name only the lanes that have a capture (B-1484: the caption
            # listed all five lanes under rows with one image).
            lanes = ", ".join(
                p[1].replace(" · ", " ")
                for p in PLATFORMS
                if (
                    ROOT / "docs" / "screenshots" / p[0] / "showcase" / app_id / f"{step_id}.png"
                ).is_file()
            ) or "no lane yet"
            # Action-state captions keep their hand-written notes too (keyed
            # `app/step`), e.g. why a lane is pending recapture (B-1393).
            step_note = (existing_captions or {}).get(f"{app_id}/{step_id}")
            caption = f"*Figure G.{figure}: {app_title}, {step_title} (`{app_id}/{step_id}`) across {lanes}."
            caption += f" {step_note}*" if step_note else "*"
            lines.extend(["", caption, ""])
            if f"{app_id}/{step_id}" in PLATE_STEPS:
                lines.extend(plate_markup(app_id, step_id, f"{app_title} — {step_title}"))

    lines.extend(
        [
            "*Sources:* `scripts/update_book_screenshot_atlas.py`, `docs/screenshots/manifest.json`, "
            "`docs/screenshots/showcase.json`, `docs/screenshots/{windows,macos,linux,web,tui}/`.",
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
    parser.add_argument(
        "--thumbnail-height",
        type=int,
        default=ATLAS_THUMBNAIL_HEIGHT,
        help="Fixed inline display height (px) for atlas thumbnails",
    )
    args = parser.parse_args()

    try:
        existing_captions = extract_existing_captions(OUTPUT_PATH)
        expected = render(
            load_json(MANIFEST_PATH),
            load_json(SHOWCASE_PATH),
            existing_captions,
            thumbnail_height=args.thumbnail_height,
        )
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
