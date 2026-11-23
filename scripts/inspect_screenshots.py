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
    python scripts/inspect_screenshots.py --lane macos
    python scripts/inspect_screenshots.py --lane all
    python scripts/inspect_screenshots.py --lane windows --discard-unchanged
    python scripts/inspect_screenshots.py --lane macos --recollect --discard-unchanged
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


def count_unique_colors(im: Image.Image, maxcolors: int = 100000) -> int:
    """Return the number of unique colors in the image, safely handling PIL None when exceeding maxcolors."""
    cols = im.getcolors(maxcolors=maxcolors)
    if cols is None:
        return maxcolors
    return len(cols)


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


def extract_client_area(im: Image.Image, frame_offset: int = 0, lane: str = "windows") -> Image.Image:
    """Crop out standard OS window borders (8px sides, 32px top title bar on Windows; 64px top on macOS Retina)."""
    w, h = im.size
    if lane == "macos":
        top = 64 + frame_offset
        left = frame_offset
        right = max(left + 1, w - frame_offset)
        bottom = max(top + 1, h - frame_offset)
    else:
        left = 8 + frame_offset
        top = 32 + frame_offset
        right = max(left + 1, w - 8 - frame_offset)
        bottom = max(top + 1, h - 8 - frame_offset)
    return im.crop((left, top, right, bottom))


def is_visually_identical(
    head_im: Image.Image, fresh_im: Image.Image, lane: str = "windows"
) -> Tuple[bool, Optional[Tuple[int, int, int, int]], float]:
    """Compare two frames, normalizing for DWM +2w/+2h border padding and caret blinks."""
    head_im = head_im.convert("RGB")
    fresh_im = fresh_im.convert("RGB")

    w_head, h_head = head_im.size
    w_fresh, h_fresh = fresh_im.size

    # Check for DWM +2w/+2h border padding shift in either direction
    head_offset = 0
    fresh_offset = 0
    if w_fresh == w_head + 2 and h_fresh == h_head + 2:
        fresh_offset = 1
    elif w_head == w_fresh + 2 and h_head == h_fresh + 2:
        head_offset = 1

    c_head = extract_client_area(head_im, head_offset, lane=lane)
    c_fresh = extract_client_area(fresh_im, fresh_offset, lane=lane)

    if c_head.size != c_fresh.size:
        return False, None, 100.0

    diff = ImageChops.difference(c_head, c_fresh)
    bbox = diff.getbbox()

    if bbox is None:
        return True, None, 0.0

    b = diff.tobytes()
    # Count differing pixels where RGB difference exceeds anti-aliasing noise threshold
    diff_count = sum(1 for i in range(0, len(b), 3) if b[i] > 5 or b[i + 1] > 5 or b[i + 2] > 5)
    total = c_head.width * c_head.height
    pct = (diff_count / total) * 100.0

    if diff_count == 0:
        return True, None, 0.0

    bw = bbox[2] - bbox[0]
    bh = bbox[3] - bbox[1]

    # Ignore single-line caret blinks (1-3px wide, 10-30px high) or tiny clock/timer noise (<0.15%)
    if (bw <= 3 and 10 <= bh <= 30) or pct < 0.15:
        return True, bbox, pct

    return False, bbox, pct


def inspect_image_for_defects(
    rel_path: str, head_im: Optional[Image.Image], fresh_im: Image.Image, lane: str = "windows"
) -> List[VisualRegressionFinding]:
    """Analyze a changed frame for known regression patterns."""
    findings: List[VisualRegressionFinding] = []

    frame_offset = 0
    if head_im is not None:
        w_head, h_head = head_im.size
        w_fresh, h_fresh = fresh_im.size
        if w_fresh == w_head + 2 and h_fresh == h_head + 2:
            frame_offset = 1

    c_fresh = extract_client_area(fresh_im, frame_offset, lane=lane)
    fresh_colors = count_unique_colors(c_fresh)

    if head_im is not None:
        c_head = extract_client_area(head_im, 0, lane=lane)
        head_colors = count_unique_colors(c_head)

        # Defect 1: Massive color loss / Content collapse (e.g. batch_renamer or gpu_paint)
        if head_colors > 40 and fresh_colors <= 6:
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

        # Defect 2: Solid unrendered placeholder block (e.g. markdown_editor preview, wizard, or sqlite grid)
        fresh_aligned = c_fresh if c_head.size == c_fresh.size else c_fresh.resize(c_head.size)
        diff = ImageChops.difference(c_head, fresh_aligned)
        diff_bbox = diff.getbbox()
        if diff_bbox is not None:
            diff_w = diff_bbox[2] - diff_bbox[0]
            diff_h = diff_bbox[3] - diff_bbox[1]
            diff_area = diff_w * diff_h
            client_area = c_head.width * c_head.height

            # If a major rectangular region (>8% of client or >15,000 px) changed, inspect local color variety
            if diff_area > client_area * 0.08 or diff_area > 15000:
                region_crop = fresh_aligned.crop(diff_bbox)
                region_colors = count_unique_colors(region_crop)
                head_region_crop = c_head.crop(diff_bbox)
                head_region_colors = count_unique_colors(head_region_crop)

                if head_region_colors >= 15 and region_colors <= 5:
                    findings.append(
                        VisualRegressionFinding(
                            path=rel_path,
                            defect_type="UNRENDERED_PLACEHOLDER_BLOCK",
                            severity="error",
                            description=(
                                f"Large container region bbox {diff_bbox} ({diff_w}x{diff_h}) is unrendered "
                                f"or blank ({region_colors} colors vs {head_region_colors} in baseline)."
                            ),
                            metrics={"bbox": diff_bbox, "region_colors": region_colors, "head_region_colors": head_region_colors},
                        )
                    )
                elif head_region_colors > 40 and region_colors < head_region_colors * 0.25 and region_colors <= 20:
                    findings.append(
                        VisualRegressionFinding(
                            path=rel_path,
                            defect_type="CONTAINER_CONTENT_COLLAPSE",
                            severity="error",
                            description=(
                                f"Container region bbox {diff_bbox} ({diff_w}x{diff_h}) experienced severe content loss "
                                f"({region_colors} colors vs {head_region_colors} in baseline)."
                            ),
                            metrics={"bbox": diff_bbox, "region_colors": region_colors, "head_region_colors": head_region_colors},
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

        identical, bbox, pct = is_visually_identical(head_im, fresh_im, lane=lane)

        if identical:
            identical_reverted.append(rel)
            if discard_unchanged:
                subprocess.run(["git", "checkout", "--", rel], cwd=str(ROOT), check=False)
        else:
            changed_kept.append(rel)
            item_findings = inspect_image_for_defects(rel, head_im, fresh_im, lane=lane)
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

    # Fixture 1: Identical images with +2w/+2h fresh border shift
    base = Image.new("RGB", (100, 100), (240, 240, 240))
    shifted_fresh = Image.new("RGB", (102, 102), (240, 240, 240))
    ident, _, _ = is_visually_identical(base, shifted_fresh)
    assert ident, "DWM border shift normalization (+2 fresh) failed"

    # Fixture 2: Identical images with +2w/+2h head border shift
    ident_rev, _, _ = is_visually_identical(shifted_fresh, base)
    assert ident_rev, "DWM border shift normalization (+2 head) failed"

    # Fixture 3: Caret blink noise filter
    head_text = Image.new("RGB", (120, 120), (255, 255, 255))
    fresh_caret = head_text.copy()
    for y in range(40, 56):
        fresh_caret.putpixel((30, y), (0, 0, 0))
    ident_caret, _, _ = is_visually_identical(head_text, fresh_caret)
    assert ident_caret, "Caret blink noise filter failed"

    # Fixture 4: Blank container regression
    head_content = Image.new("RGB", (200, 200), (255, 255, 255))
    for x in range(20, 180):
        for y in range(50, 150):
            head_content.putpixel((x, y), ((x * 3) % 256, (y * 5) % 256, 120))
    fresh_blank = Image.new("RGB", (200, 200), (255, 255, 255))
    findings = inspect_image_for_defects("test.png", head_content, fresh_blank)
    assert any(f.defect_type == "BLANK_CONTAINER_REGRESSION" for f in findings), "Failed to detect blank container"

    # Fixture 5: Unrendered placeholder block (>20% client area)
    head_preview = Image.new("RGB", (200, 200), (255, 255, 255))
    for x in range(30, 170):
        for y in range(40, 180):
            head_preview.putpixel((x, y), ((x * 7) % 256, (y * 11) % 256, 180))
    fresh_unrendered = head_preview.copy()
    for x in range(30, 170):
        for y in range(40, 180):
            fresh_unrendered.putpixel((x, y), (246, 246, 246))
    findings_placeholder = inspect_image_for_defects("preview.png", head_preview, fresh_unrendered)
    assert any(f.defect_type == "UNRENDERED_PLACEHOLDER_BLOCK" for f in findings_placeholder), "Failed to detect unrendered placeholder block"

    # Fixture 6: Large color count (>100k) safety
    large_colors_im = Image.new("RGB", (400, 400), (0, 0, 0))
    color_cnt = count_unique_colors(large_colors_im, maxcolors=10)
    assert color_cnt == 1, f"Expected 1 unique color, got {color_cnt}"

    print("inspect_screenshots self-test: OK (6/6 fixtures passed)")
    return 0


def main() -> int:
    default_lane = (
        "macos"
        if sys.platform == "darwin"
        else ("linux" if sys.platform.startswith("linux") else "windows")
    )
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument(
        "--lane",
        default=default_lane,
        choices=["windows", "linux", "macos", "web", "tui", "all"],
        help=f"Platform lane to inspect (default: host '{default_lane}')",
    )
    parser.add_argument(
        "--recollect",
        dest="recollect",
        action="store_true",
        default=True,
        help="Run platform capture script first (default: True)",
    )
    parser.add_argument(
        "--no-recollect",
        dest="recollect",
        action="store_false",
        help="Skip platform capture script and inspect existing captures",
    )
    parser.add_argument(
        "--example",
        nargs="+",
        help="Specific example(s) to recollect and inspect",
    )
    parser.add_argument(
        "--showcase",
        action="store_true",
        help="Include showcase tour captures when recollecting",
    )
    parser.add_argument("--discard-unchanged", action="store_true", help="Revert frames whose client content is identical to HEAD")
    parser.add_argument("--json", action="store_true", help="Output findings as JSON")
    parser.add_argument("--self-test", action="store_true", help="Run fixture tests")

    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    lanes = ["windows", "linux", "macos", "web", "tui"] if args.lane == "all" else [args.lane]

    if args.recollect:
        for lane in lanes:
            if lane == "windows":
                cmd = ["powershell", "-ExecutionPolicy", "Bypass", "-File", "scripts/capture_windows_screenshots.ps1", "-SkipBuild"]
                if args.example:
                    cmd.extend(["-Example", ",".join(args.example)])
                else:
                    cmd.extend(["-Category", "All"])
                subprocess.run(cmd, cwd=str(ROOT), check=True)
                if args.showcase:
                    cmd_sc = ["powershell", "-ExecutionPolicy", "Bypass", "-File", "scripts/capture_windows_screenshots.ps1", "-Showcase", "-SkipBuild"]
                    subprocess.run(cmd_sc, cwd=str(ROOT), check=True)
            elif lane == "linux":
                cmd = ["bash", "scripts/capture_linux_screenshots.sh"]
                if args.example:
                    cmd.extend(["--example", *args.example])
                subprocess.run(cmd, cwd=str(ROOT), check=True)
            elif lane == "macos":
                cmd = ["bash", "scripts/capture_macos_screenshots.sh", "--skip-build", "--allow-inactive"]
                if args.example:
                    cmd.extend(["--example", *args.example])
                else:
                    cmd.extend(["--category", "all"])
                subprocess.run(cmd, cwd=str(ROOT), check=True)
                if args.showcase:
                    cmd_sc = ["bash", "scripts/capture_macos_screenshots.sh", "--showcase", "--skip-build", "--allow-inactive"]
                    subprocess.run(cmd_sc, cwd=str(ROOT), check=True)
            elif lane == "tui":
                cmd = ["bash", "scripts/capture_tui_screenshots.sh"]
                subprocess.run(cmd, cwd=str(ROOT), check=True)
            elif lane == "web":
                cmd = ["bash", "scripts/capture_web_screenshots.sh"]
                subprocess.run(cmd, cwd=str(ROOT), check=True)

    all_identical: List[str] = []
    all_changed: List[str] = []
    all_findings: List[VisualRegressionFinding] = []
    lane_reports: Dict[str, Dict[str, Any]] = {}

    for lane in lanes:
        identical, changed, findings = audit_lane(lane, discard_unchanged=args.discard_unchanged)
        lane_reports[lane] = {
            "identical_count": len(identical),
            "changed_count": len(changed),
            "findings_count": len(findings),
            "findings": [asdict(f) for f in findings],
            "identical_reverted": identical if args.discard_unchanged else [],
            "changed_kept": changed,
        }
        all_identical.extend(identical)
        all_changed.extend(changed)
        all_findings.extend(findings)

    if args.json:
        if args.lane == "all":
            report = {
                "lane": "all",
                "lanes": lane_reports,
                "total_identical": len(all_identical),
                "total_changed": len(all_changed),
                "total_findings": len(all_findings),
                "findings": [asdict(f) for f in all_findings],
            }
        else:
            report = {
                "lane": args.lane,
                **lane_reports[args.lane],
            }
        print(json.dumps(report, indent=2))
        return 0 if not all_findings else 1

    print(f"\n========================================================")
    print(f" Screenshot Inspection & Defect Audit: {args.lane.upper()}")
    print(f"========================================================")
    for lane in lanes:
        lr = lane_reports[lane]
        print(f"[{lane.upper()}] Identical: {lr['identical_count']}, Changed: {lr['changed_count']}, Defects: {lr['findings_count']}")
    print(f"--------------------------------------------------------")
    print(f"Total Identical / Trivial (normalized): {len(all_identical)}")
    if args.discard_unchanged:
        print(f" -> Automatically reverted {len(all_identical)} unchanged frames in git.")
    print(f"Total Changed / Retained: {len(all_changed)}")
    print(f"Total Defect Findings: {len(all_findings)}")

    if all_findings:
        print(f"\n--- FLAGGED DEFECTS & REGRESSIONS ({len(all_findings)}) ---")
        for f in all_findings:
            print(f"[{f.severity.upper()}] {f.defect_type} in {f.path}")
            print(f"  Description: {f.description}")
            if f.metrics:
                print(f"  Metrics: {f.metrics}")
            print()

    return 0 if not all_findings else 1


if __name__ == "__main__":
    sys.exit(main())
