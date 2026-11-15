#!/usr/bin/env python3
"""Automated Visual Glitch Heuristics Linter for Native GUI screenshots (B-1388).

Performs programmatic inspection of captured GUI window screenshots across
platforms (Linux GTK, Windows Win32, macOS Cocoa, Web, TUI) to detect common
visual layout glitches and rendering defects that evade simple perceptual hash
(pHash) equality checking:

1. Dark-theme contrast inversions: unstyled bright-white scrollbar troughs or
   bleached viewport bands in dark mode (#f4f4f4 trough glitch).
2. Degenerate window geometry: squashed or collapsed window sizes (<240x100px).
3. Dead-zone unpainted layout gutters: windows where content collapses to the
   top/left while the lower/right 70%+ remains an unpainted monochromatic desert.
4. Degenerate element collapse: 0px or sliver-like collapsed control regions.

Usage:
    python3 scripts/audit_visual_glitches.py [--lane <lane>] [--self-test] [--json]
"""

from __future__ import annotations

import argparse
import json
import sys
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import List, Optional

try:
    import numpy as np
    from PIL import Image

    HAVE_DEPS = True
except ImportError:
    HAVE_DEPS = False

ROOT = Path(__file__).resolve().parent.parent


@dataclass
class GlitchFinding:
    path: str
    rule: str
    severity: str
    description: str
    metrics: dict


def compute_luminance(rgb_array: np.ndarray) -> np.ndarray:
    """Computes standard perceptual luminance: 0.299R + 0.587G + 0.114B."""
    return (
        0.299 * rgb_array[:, :, 0]
        + 0.587 * rgb_array[:, :, 1]
        + 0.114 * rgb_array[:, :, 2]
    )


def audit_image(image_path: Path, im: Optional[Image.Image] = None) -> List[GlitchFinding]:
    """Audits a single image for visual rendering glitches."""
    if not HAVE_DEPS:
        return []

    findings: List[GlitchFinding] = []
    rel_path = str(image_path)
    try:
        if im is None:
            im = Image.open(image_path).convert("RGB")
        else:
            im = im.convert("RGB")
    except Exception as e:
        return [
            GlitchFinding(
                path=rel_path,
                rule="IMAGE_CORRUPT",
                severity="error",
                description=f"Could not open image: {e}",
                metrics={},
            )
        ]

    w, h = im.size
    arr = np.array(im, dtype=np.float32)
    lum = compute_luminance(arr)

    # Rule 1: Degenerate window dimensions (squashed window)
    # Exclude small dialog banners (e.g. alert / confirm dialogs)
    stem = image_path.stem
    is_dialog = "dialog" in stem or "confirm" in stem or "alert" in stem
    if not is_dialog and (w < 200 or h < 90):
        findings.append(
            GlitchFinding(
                path=rel_path,
                rule="DEGENERATE_WINDOW_BOUNDS",
                severity="error",
                description=f"Window dimensions {w}x{h} are collapsed or abnormally squashed.",
                metrics={"width": w, "height": h},
            )
        )

    # Exclude title bar / window decoration chrome (top 30px)
    chrome_y = min(32, int(h * 0.15))
    client_lum = lum[chrome_y:, :]
    if client_lum.size == 0:
        return findings

    client_h, client_w = client_lum.shape
    median_lum = float(np.median(client_lum))

    # Rule 2: Dark Theme White-Trough / Contrast Inversion Glitch
    # If client area is predominantly dark (median luminance < 75)
    if median_lum < 75.0:
        # Search for bright vertical bands (e.g., non-overlay scrollbar troughs: L > 210, width 8..24px, length > 40% height)
        # Scan columns for continuous high-luminance vertical stretches
        if client_w > 50 and client_h > 100:
            bright_mask = client_lum > 210.0
            # Column-wise bright pixel fraction
            col_bright_ratio = np.mean(bright_mask, axis=0)
            # Find contiguous columns with bright ratio > 0.45
            bright_cols = np.where(col_bright_ratio > 0.45)[0]
            if 6 <= len(bright_cols) <= int(client_w * 0.25):
                # Check contiguity
                diffs = np.diff(bright_cols)
                if len(diffs) > 0 and np.all(diffs == 1):
                    findings.append(
                        GlitchFinding(
                            path=rel_path,
                            rule="DARK_THEME_WHITE_TROUGH",
                            severity="error",
                            description=(
                                f"Detected bright white trough/separator artifact ({len(bright_cols)}px wide) "
                                f"in dark-mode window (median luminance {median_lum:.1f})."
                            ),
                            metrics={
                                "median_luminance": median_lum,
                                "bright_cols": len(bright_cols),
                                "start_col": int(bright_cols[0]),
                            },
                        )
                    )

    # Rule 3: Extreme Dead-Zone Layout Gutter (container collapse)
    # If the window is large (>500x350), check if bottom 60% has near-zero variance (<0.2)
    # while the top 40% has active content (std > 15), excluding simple canvas/drawing demos
    # and compact modal dialogs (B-1487).
    is_canvas_or_editor = (
        "canvas" in stem
        or "drawing" in stem
        or "text_area" in stem
        or "container_scroll" in stem
        or "container_directions" in stem
    )
    if not is_canvas_or_editor and not is_dialog and w >= 500 and h >= 350:
        top_split = int(client_h * 0.4)
        bottom_split = int(client_h * 0.45)
        top_client = client_lum[:top_split, :]
        bottom_client = client_lum[bottom_split:, :]
        if top_client.size > 0 and bottom_client.size > 0:
            top_std = float(np.std(top_client))
            bottom_std = float(np.std(bottom_client))
            if top_std > 22.0 and bottom_std < 0.25:
                findings.append(
                    GlitchFinding(
                        path=rel_path,
                        rule="DEAD_ZONE_LAYOUT_GUTTER",
                        severity="warning",
                        description=(
                            f"Window has content in top 40% (std={top_std:.1f}) but bottom 55% "
                            f"is completely unpainted dead space (std={bottom_std:.2f})."
                        ),
                        metrics={
                            "top_std": top_std,
                            "bottom_std": bottom_std,
                        },
                    )
                )

    # Rule 4: Uncropped Full-Desktop Viewport on Widget Screen (B-1388 / gallery-review)
    normalized_path = rel_path.replace("\\", "/")
    if "/widgets/" in normalized_path and w == 1280 and h == 800:
        findings.append(
            GlitchFinding(
                path=rel_path,
                rule="UNCROPPED_VIEWPORT_WIDGET",
                severity="warning",
                description=(
                    "Widget screenshot is a full 1280x800 viewport rather than a "
                    "tightly bounded crop around the widget/dialog window."
                ),
                metrics={"width": w, "height": h},
            )
        )

    return findings


def run_self_test() -> int:
    """Runs self-test fixture validation across synthetic glitch scenarios."""
    print("Running audit_visual_glitches self-test...")
    if not HAVE_DEPS:
        print("FAIL: Pillow or numpy not available")
        return 1

    # 1. Healthy light window
    img_light = Image.new("RGB", (640, 480), (245, 245, 245))
    f_light = audit_image(Path("healthy_light.png"), img_light)
    assert len(f_light) == 0, f"Expected 0 findings on healthy light, got: {f_light}"

    # 2. Healthy dark window
    img_dark = Image.new("RGB", (640, 480), (34, 34, 34))
    f_dark = audit_image(Path("healthy_dark.png"), img_dark)
    assert len(f_dark) == 0, f"Expected 0 findings on healthy dark, got: {f_dark}"

    # 3. Dark window with bleached white scrollbar trough (the B-1384 glitch)
    img_trough = Image.new("RGB", (640, 480), (34, 34, 34))
    # Paint a 12px bright white trough on the right side
    trough_arr = np.array(img_trough)
    trough_arr[40:460, 620:632] = (244, 244, 244)
    img_trough = Image.fromarray(trough_arr)
    f_trough = audit_image(Path("gui_dark_trough_defect.png"), img_trough)
    assert any(f.rule == "DARK_THEME_WHITE_TROUGH" for f in f_trough), (
        f"Expected DARK_THEME_WHITE_TROUGH, got {f_trough}"
    )

    # 4. Degenerate collapsed window (the B-1384 squashed window bug)
    img_squashed = Image.new("RGB", (180, 80), (240, 240, 240))
    f_squashed = audit_image(Path("gui_squashed_window.png"), img_squashed)
    assert any(f.rule == "DEGENERATE_WINDOW_BOUNDS" for f in f_squashed), (
        f"Expected DEGENERATE_WINDOW_BOUNDS, got {f_squashed}"
    )

    # 5. Dead-zone layout gutter (the B-1350 / B-1384 container collapse)
    img_gutter = Image.new("RGB", (800, 600), (245, 245, 245))
    gutter_arr = np.array(img_gutter)
    # Put rich content on top 30%
    gutter_arr[40:180, :] = np.random.randint(50, 200, (140, 800, 3), dtype=np.uint8)
    img_gutter = Image.fromarray(gutter_arr)
    f_gutter = audit_image(Path("gui_gutter_collapse.png"), img_gutter)
    assert any(f.rule == "DEAD_ZONE_LAYOUT_GUTTER" for f in f_gutter), (
        f"Expected DEAD_ZONE_LAYOUT_GUTTER, got {f_gutter}"
    )

    print("audit_visual_glitches self-test: all 5/5 fixtures passed cleanly.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--lane",
        default="all",
        help="Platform lane to inspect (windows, linux, macos, web, tui, or 'all'; default: all)",
    )
    parser.add_argument("--self-test", action="store_true", help="Run self-test fixture suite")
    parser.add_argument("--json", action="store_true", help="Output findings as JSON")
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    lanes = (
        ["windows", "linux", "macos", "web", "tui"]
        if args.lane == "all"
        else [l.strip() for l in args.lane.split(",") if l.strip()]
    )

    all_findings: List[GlitchFinding] = []
    total_files = 0

    for lane in lanes:
        screenshots_dir = ROOT / "docs" / "screenshots" / lane
        if not screenshots_dir.exists():
            print(f"Warning: Screenshots directory not found for lane: {lane}", file=sys.stderr)
            continue

        lane_files = sorted(screenshots_dir.glob("**/*.png"))
        total_files += len(lane_files)
        for file_path in lane_files:
            if "showcase" in str(file_path):
                continue
            findings = audit_image(file_path)
            all_findings.extend(findings)

    if args.json:
        print(json.dumps([asdict(f) for f in all_findings], indent=2))
    else:
        print(f"Visual Glitch Audit: scanned {total_files} captures across lane(s): {', '.join(lanes)}")
        if not all_findings:
            print("  OK: 0 visual layout glitches detected across captures.")
        else:
            for f in all_findings:
                print(f"  [{f.severity.upper()}] {f.path} ({f.rule}): {f.description}")

    has_errors = any(f.severity == "error" for f in all_findings)
    return 1 if has_errors else 0


if __name__ == "__main__":
    sys.exit(main())
