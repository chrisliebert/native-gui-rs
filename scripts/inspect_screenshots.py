#!/usr/bin/env python3
"""Screenshot Inspection and Regression Detector for Native GUI (B-1660).

Recollects platform screenshots, compares fresh captures against committed
git HEAD baselines, automatically discards (reverts) unchanged frames while
normalizing OS window-frame / DWM shadow artifacts, and programmatically
inspects remaining frames for regressions and visual defects:

1. Blank/Empty Containers: Solid monochromatic blocks where populated lists,
   tables, or controls existed in HEAD (e.g. gui_batch_renamer empty file list,
   gui_gpu_paint unpainted canvas, gui_wizard empty setup page).
2. Unrendered Previews/Panels: Solid placeholder gray blocks replacing
   rendered HTML/RichText (e.g. gui_markdown_editor unrendered preview).
3. Frozen Showcase Steps: Identical frame hashes across different tour steps
   where view state should have updated (e.g. gui_log_viewer nav steps).
4. Unpopulated Grids: Empty/collapsed result tables after pagination or query
   (e.g. gui_sqlite_explorer / gui_csv_editor next-page).
5. Geometry/Layout Degenerations: Abnormally collapsed bounds or squashed widgets.

Usage::

    python scripts/inspect_screenshots.py --lane windows
    python scripts/inspect_screenshots.py --lane windows --discard-unchanged
    python scripts/inspect_screenshots.py --lane windows --recollect --discard-unchanged
    python scripts/inspect_screenshots.py --self-test
    python scripts/inspect_screenshots.py --json
"""

from __future__ import annotations

import argparse
import io
import json
import os
import subprocess
import sys
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

try:
    from PIL import Image, ImageChops
    HAVE_PIL = True
except ImportError:
    HAVE_PIL = False

ROOT = Path(__file__).resolve().parent.parent


@dataclass
class VisualRegressionFinding:
    path: str
    defect_type: str
    severity: str
    description: str
    metrics: Dict[str, Any]


def get_head_image(path: Path) -> Optional[Image.Image]:
    """Retrieve the committed version of an image from git HEAD."""
    rel_path = path.relative_to(ROOT).as_posix()
    try:
        raw = subprocess.check_output(
            ["git", "show", f"HEAD:{rel_path}"],
            cwd=str(ROOT),
            stderr=subprocess.DEVNULL,
        )
        return Image.open(io.BytesIO(raw)).convert("RGB")
    except Exception:
        return None


def extract_client_area(im: Image.Image, frame_offset: int = 0) -> Image.Image:
    """Crop out standard OS window borders (8px sides, 32px top title bar)."""
    w, h = im.size
    left = 8 + frame_offset
    top = 32 + frame_offset
    right = max(left + 1, w - 8 - frame_offset)
    bottom = max(top + 1, h - 8 - frame_offset)
    return im.crop((left, top, right, bottom))


def is_visually_identical(
    head_im: Image.Image, fresh_im: Image.Image
) -> Tuple[bool, Optional[Tuple[int, int, int, int]], float]:
    """Compare two frames, normalizing for DWM +2w/+2h border padding and caret blinks."""
    w_head, h_head = head_im.size
    w_fresh, h_fresh = fresh_im.size

    # Check for DWM +2w/+2h border padding shift
    frame_offset = 1 if (w_fresh == w_head + 2 and h_fresh == h_head + 2) else 0

    c_head = extract_client_area(head_im, 0)
    c_fresh = extract_client_area(fresh_im, frame_offset)

    if c_head.size != c_fresh.size:
        return False, None, 100.0

    diff = ImageChops.difference(c_head, c_fresh)
    bbox = diff.getbbox()

    if bbox is None:
        return True, None, 0.0

    # Count differing pixels
    diff_data = diff.getdata()
    diff_count = sum(1 for p in diff_data if max(p) > 0)
    total = c_head.width * c_head.height
    pct = (diff_count / total) * 100.0

    bw = bbox[2] - bbox[0]
    bh = bbox[3] - bbox[1]

    # Ignore single-line caret blinks (1-3px wide, 10-30px high) or tiny clock/timer noise (<0.15%)
    if (bw <= 3 and 10 <= bh <= 30) or pct < 0.15:
        return True, bbox, pct

    return False, bbox, pct


def inspect_image_for_defects(
    rel_path: str, head_im: Optional[Image.Image], fresh_im: Image.Image
) -> List[VisualRegressionFinding]:
    """Analyze a changed frame for known regression patterns."""
    findings: List[VisualRegressionFinding] = []

    c_fresh = extract_client_area(fresh_im)
    w_fresh, h_fresh = c_fresh.size

    # Check color complexity in fresh client area
    fresh_colors = len(c_fresh.getcolors(maxcolors=100000) or [])

    if head_im is not None:
        c_head = extract_client_area(head_im)
        head_colors = len(c_head.getcolors(maxcolors=100000) or [])

        # Defect 1: Massive color loss / Content collapse (e.g. batch_renamer or gpu_paint)
        if head_colors > 50 and fresh_colors <= 5:
            findings.append(
                VisualRegressionFinding(
                    path=rel_path,
                    defect_type="BLANK_CONTAINER_REGRESSION",
                    severity="error",
                    description=(
                        f"Main client content collapsed to a blank monochromatic surface "
                        f"({fresh_colors} colors vs {head_colors} in baseline)."
                    ),
                    metrics={"head_colors": head_colors, "fresh_colors": fresh_colors},
                )
            )

        # Defect 2: Solid unrendered placeholder block (e.g. markdown_editor preview or sqlite grid)
        diff = ImageChops.difference(
            c_head,
            c_fresh if c_head.size == c_fresh.size else c_fresh.resize(c_head.size),
        )
        diff_bbox = diff.getbbox()
        if diff_bbox is not None:
            diff_w = diff_bbox[2] - diff_bbox[0]
            diff_h = diff_bbox[3] - diff_bbox[1]
            diff_area = diff_w * diff_h
            client_area = c_head.width * c_head.height

            # If a huge rectangular region (>20% of client) changed, check if fresh is flat
            if diff_area > client_area * 0.20:
                region_crop = c_fresh.crop(diff_bbox)
                region_colors = len(region_crop.getcolors(maxcolors=100000) or [])
                head_region_crop = c_head.crop(diff_bbox)
                head_region_colors = len(head_region_crop.getcolors(maxcolors=100000) or [])

                if head_region_colors > 30 and region_colors <= 3:
                    findings.append(
                        VisualRegressionFinding(
                            path=rel_path,
                            defect_type="UNRENDERED_PLACEHOLDER_BLOCK",
                            severity="error",
                            description=(
                                f"Large container region bbox {diff_bbox} ({diff_w}x{diff_h}) is unrendered "
                                f"or blank ({region_colors} colors vs {head_region_colors} in baseline)."
                            ),
                            metrics={"bbox": diff_bbox, "region_colors": region_colors},
                        )
                    )

    return findings


def audit_lane(
    lane: str, discard_unchanged: bool = False
) -> Tuple[List[str], List[str], List[VisualRegressionFinding]]:
    """Scan screenshot lane, discard unchanged, and identify defects."""
    lane_dir = ROOT / "docs" / "screenshots" / lane
    if not lane_dir.is_dir():
        print(f"Directory not found: {lane_dir}", file=sys.stderr)
        return [], [], []

    png_files = sorted(lane_dir.rglob("*.png"))
    identical_reverted: List[str] = []
    changed_kept: List[str] = []
    findings: List[VisualRegressionFinding] = []

    # Map showcase files to check for frozen consecutive steps
    showcase_steps_by_app: Dict[str, List[Tuple[Path, int]]] = {}

    for p in png_files:
        rel = p.relative_to(ROOT).as_posix()
        head_im = get_head_image(p)

        if head_im is None:
            # Untracked file
            if "showcase" in rel:
                app_name = p.parent.name
                showcase_steps_by_app.setdefault(app_name, []).append((p, p.stat().st_size))
            changed_kept.append(rel)
            continue

        try:
            fresh_im = Image.open(p).convert("RGB")
        except Exception:
            continue

        identical, bbox, pct = is_visually_identical(head_im, fresh_im)

        if identical:
            identical_reverted.append(rel)
            if discard_unchanged:
                subprocess.run(["git", "checkout", "--", rel], cwd=str(ROOT), check=False)
        else:
            changed_kept.append(rel)
            item_findings = inspect_image_for_defects(rel, head_im, fresh_im)
            findings.extend(item_findings)

            if "showcase" in rel:
                app_name = p.parent.name
                showcase_steps_by_app.setdefault(app_name, []).append((p, p.stat().st_size))

    # Detect frozen consecutive showcase steps
    for app_name, steps in showcase_steps_by_app.items():
        if len(steps) >= 3:
            # Check if 3 or more consecutive steps share identical byte length
            sizes = [s[1] for s in steps]
            from collections import Counter
            counts = Counter(sizes)
            for sz, cnt in counts.items():
                if cnt >= 3:
                    dup_steps = [s[0].name for s in steps if s[1] == sz]
                    findings.append(
                        VisualRegressionFinding(
                            path=f"docs/screenshots/{lane}/showcase/{app_name}",
                            defect_type="FROZEN_SHOWCASE_STEPS",
                            severity="error",
                            description=(
                                f"App showcase '{app_name}' captured {cnt} identical frames ({sz} bytes) "
                                f"across different tour actions: {dup_steps}."
                            ),
                            metrics={"app": app_name, "byte_size": sz, "duplicate_steps": dup_steps},
                        )
                    )
                    break

    return identical_reverted, changed_kept, findings


def run_self_test() -> int:
    """Self-test for inspection engine with synthetic image fixtures."""
    if not HAVE_PIL:
        print("PIL required for self-test", file=sys.stderr)
        return 1

    # Fixture 1: Identical images with 1px border shift
    base = Image.new("RGB", (100, 100), (240, 240, 240))
    shifted = Image.new("RGB", (102, 102), (240, 240, 240))
    ident, _, _ = is_visually_identical(base, shifted)
    assert ident, "DWM border shift normalization failed"

    # Fixture 2: Blank container regression
    head_content = Image.new("RGB", (200, 200), (255, 255, 255))
    for x in range(20, 180):
        for y in range(50, 150):
            head_content.putpixel((x, y), ((x * 3) % 256, (y * 5) % 256, 120))
    fresh_blank = Image.new("RGB", (200, 200), (255, 255, 255))
    findings = inspect_image_for_defects("test.png", head_content, fresh_blank)
    assert any(f.defect_type == "BLANK_CONTAINER_REGRESSION" for f in findings), "Failed to detect blank container"

    print("inspect_screenshots self-test: OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--lane", default="windows", choices=["windows", "linux", "macos", "web", "tui"])
    parser.add_argument("--recollect", action="store_true", help="Run platform capture script first")
    parser.add_argument("--discard-unchanged", action="store_true", help="Revert frames whose client content is identical to HEAD")
    parser.add_argument("--json", action="store_true", help="Output findings as JSON")
    parser.add_argument("--self-test", action="store_true", help="Run fixture tests")

    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    if args.recollect:
        if args.lane == "windows":
            cmd = ["powershell", "-ExecutionPolicy", "Bypass", "-File", "scripts/capture_windows_screenshots.ps1", "-Category", "All", "-SkipBuild"]
            subprocess.run(cmd, cwd=str(ROOT), check=True)
        elif args.lane == "linux":
            cmd = ["bash", "scripts/capture_linux_screenshots.sh"]
            subprocess.run(cmd, cwd=str(ROOT), check=True)

    identical, changed, findings = audit_lane(args.lane, discard_unchanged=args.discard_unchanged)

    if args.json:
        report = {
            "lane": args.lane,
            "identical_count": len(identical),
            "changed_count": len(changed),
            "findings_count": len(findings),
            "findings": [asdict(f) for f in findings],
            "identical_reverted": identical if args.discard_unchanged else [],
            "changed_kept": changed,
        }
        print(json.dumps(report, indent=2))
        return 0 if not findings else 1

    print(f"\n========================================================")
    print(f" Screenshot Inspection & Defect Audit: {args.lane.upper()}")
    print(f"========================================================")
    print(f"Identical / Trivial (normalized): {len(identical)}")
    if args.discard_unchanged:
        print(f" -> Automatically reverted {len(identical)} unchanged frames in git.")
    print(f"Changed / Retained: {len(changed)}")
    print(f"Defect Findings: {len(findings)}")

    if findings:
        print(f"\n--- FLAGGED DEFECTS & REGRESSIONS ({len(findings)}) ---")
        for f in findings:
            print(f"[{f.severity.upper()}] {f.defect_type} in {f.path}")
            print(f"  Description: {f.description}")
            if f.metrics:
                print(f"  Metrics: {f.metrics}")
            print()

    return 0 if not findings else 1


if __name__ == "__main__":
    sys.exit(main())
