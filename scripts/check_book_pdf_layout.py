#!/usr/bin/env python3
"""Post-build layout check for the book PDF (B-1392 / B-1417 / page density).

Chrome shrinks the WHOLE document to fit when any element is wider than the
page, so a single over-wide table silently prints the book at ~84% scale and
the cover stops being full-bleed (this happened at 4ed608f2: 505 pages, 8.8 pt
body). That is invisible to `check_book.py`, which reads Markdown. This script
reads the built PDF and fails when:

1. the cover image on page 1 does not span the whole page (full-bleed lost);
2. the dominant body text size is outside 10.0-11.0 pt (document scaled);
3. (with ``--html``) a page ends with a heading or with a lead-in paragraph
   that introduces a table or figure (title stranded from what it introduces);
4. screenshot frames in one comparison row differ in width, height or top
   (the uniform frame rule in ``build_book_pdf.py``), a screenshot spills out
   of its frame, or a frame runs past the right edge of the text column.

It also prints whitespace metrics (trailing empty space at the bottom of each
page, in page-equivalents) so density changes can be compared between builds.

Usage::

    python scripts/check_book_pdf_layout.py book.pdf [--html compiled.html] [--json]

Needs PyMuPDF (``pip install pymupdf``); exits 2 when it is missing.
Exit codes: 0 clean, 1 issues found, 2 usage or dependency error.
"""

from __future__ import annotations

import argparse
import html as html_lib
import json
import re
import sys
from collections import Counter

HEADER_BAND_PT = 50.0
FOOTER_BAND_PT = 45.0
BODY_SIZE_RANGE = (10.0, 11.0)
FULL_BLEED_TOLERANCE_PT = 1.5
# Screenshot frame border (#c8d1da, used for nothing else) drawn by `build_book_pdf.py`.
FIGURE_FRAME_RGB = (0xC8 / 255, 0xD1 / 255, 0xDA / 255)
FIGURE_FRAME_TOLERANCE_PT = 1.0
RIGHT_MARGIN_TOLERANCE_PT = 2.0


def figure_frames(page) -> list:
    """Rects of the screenshot frames on a page (stroked in FIGURE_FRAME_RGB)."""
    frames = []
    for drawing in page.get_drawings():
        color = drawing.get("color")
        rect = drawing["rect"]
        if not color or rect.width < 30 or rect.height < 20:
            continue
        if all(abs(a - b) < 0.008 for a, b in zip(color[:3], FIGURE_FRAME_RGB)):
            frames.append(rect)
    # A rounded frame may be emitted as several paths; keep the outer boxes.
    unique = []
    for rect in sorted(frames, key=lambda r: (r.y0, r.x0)):
        if not any(abs(rect.x0 - u.x0) < 0.5 and abs(rect.y0 - u.y0) < 0.5 for u in unique):
            unique.append(rect)
    return unique


def frame_rows(frames: list) -> list[list]:
    """Groups frames whose vertical ranges overlap (one table row)."""
    rows: list[list] = []
    for rect in sorted(frames, key=lambda r: r.y0):
        for row in rows:
            if rect.y0 < max(r.y1 for r in row) and rect.y1 > min(r.y0 for r in row):
                row.append(rect)
                break
        else:
            rows.append([rect])
    return rows


def check_figure_rows(page_number: int, frames: list, images: list, text_right: float) -> list[str]:
    """Frame-rule violations on one page (see module docstring, check 4)."""
    issues = []
    tol = FIGURE_FRAME_TOLERANCE_PT
    for row in frame_rows(frames):
        widths = [r.width for r in row]
        heights = [r.height for r in row]
        tops = [r.y0 for r in row]
        if max(widths) - min(widths) > tol or max(heights) - min(heights) > tol or max(tops) - min(tops) > tol:
            issues.append(
                f"page {page_number}: screenshot frames in one row differ "
                f"(w {min(widths):.1f}-{max(widths):.1f}, h {min(heights):.1f}-{max(heights):.1f}, "
                f"top {min(tops):.1f}-{max(tops):.1f} pt)"
            )
    for rect in frames:
        if rect.x1 > text_right + RIGHT_MARGIN_TOLERANCE_PT:
            issues.append(
                f"page {page_number}: screenshot frame ends at x={rect.x1:.1f} pt, past the text "
                f"column ({text_right:.1f} pt)"
            )
    for box in images:
        x0, y0, x1, y1 = box
        if x1 - x0 < 8 or y1 - y0 < 8:
            continue
        inside = [f for f in frames if x0 >= f.x0 - tol and x1 <= f.x1 + tol and y0 >= f.y0 - tol and y1 <= f.y1 + tol]
        overlaps = [f for f in frames if x0 < f.x1 and x1 > f.x0 and y0 < f.y1 and y1 > f.y0]
        if overlaps and not inside:
            issues.append(
                f"page {page_number}: screenshot at ({x0:.0f},{y0:.0f})-({x1:.0f},{y1:.0f}) spills out of its frame"
            )
    return issues


def heading_texts(compiled_html: str) -> set[str]:
    """Headings plus short lead-in paragraphs that directly precede a table/figure."""
    texts: set[str] = set()

    def clean(fragment: str) -> str:
        return re.sub(r"\s+", "", html_lib.unescape(re.sub(r"<[^>]+>", "", fragment)))

    for match in re.finditer(r"<h([1-6])([^>]*)>(.*?)</h\1>", compiled_html, re.S):
        if "cover" in match.group(2) or "toc" in match.group(2):
            continue  # the cover title and TOC heading are not body headings
        text = clean(match.group(3))
        if len(text) > 3:
            texts.add(text)
    lead_in = r'<p>((?:(?!</p>).){1,300})</p>\s*(?:<p>(?:(?!</p>).){1,300}</p>\s*)?<(?:table|div class="platform-card")'
    for match in re.finditer(lead_in, compiled_html, re.S):
        text = clean(match.group(1))
        if 3 < len(text) < 100:
            texts.add(text)
    return texts


def analyse(pdf_path: str, html_path: str | None) -> dict:
    import pymupdf  # noqa: PLC0415 (optional dependency)

    doc = pymupdf.open(pdf_path)
    page_w, page_h = doc[0].rect.width, doc[0].rect.height
    issues: list[str] = []

    cover = [info["bbox"] for info in doc[0].get_image_info()]
    full = any(
        b[0] <= FULL_BLEED_TOLERANCE_PT
        and b[1] <= FULL_BLEED_TOLERANCE_PT
        and b[2] >= page_w - FULL_BLEED_TOLERANCE_PT
        and b[3] >= page_h - FULL_BLEED_TOLERANCE_PT
        for b in cover
    )
    if not full:
        issues.append(
            "cover image does not span page 1 (full-bleed lost; the document was probably "
            f"scaled to fit): image boxes {[tuple(round(v, 1) for v in b) for b in cover]}"
        )

    sizes: Counter = Counter()
    for number in range(min(10, doc.page_count), min(80, doc.page_count)):
        for block in doc[number].get_text("dict")["blocks"]:
            for line in block.get("lines", []):
                for span in line["spans"]:
                    sizes[round(span["size"], 1)] += len(span["text"])
    body = sizes.most_common(1)[0][0] if sizes else 0.0
    if not BODY_SIZE_RANGE[0] <= body <= BODY_SIZE_RANGE[1]:
        issues.append(
            f"dominant body text is {body} pt, outside {BODY_SIZE_RANGE} "
            "(Chrome scaled the document; look for an element wider than the page)"
        )

    # Right edge of the text column: the widest body text lines.
    rights = sorted(
        block[2]
        for number in range(min(10, doc.page_count), min(80, doc.page_count))
        for block in doc[number].get_text("blocks")
        if block[4].strip() and block[1] > HEADER_BAND_PT and block[3] < page_h - FOOTER_BAND_PT
    )
    text_right = rights[int(len(rights) * 0.98)] if rights else page_w
    figure_rows_checked = 0
    for index, page in enumerate(doc):
        frames = figure_frames(page)
        if not frames:
            continue
        figure_rows_checked += len(frame_rows(frames))
        images = [info["bbox"] for info in page.get_image_info()]
        issues.extend(check_figure_rows(index + 1, frames, images, text_right))

    if html_path:
        # Every table cell holding an image must have gone through the frame
        # transform; an unframed cell means the rule was bypassed.
        compiled = open(html_path, encoding="utf-8").read()
        unframed = re.findall(
            r"<td(?![^>]*figure-cell)[^>]*>(?:(?!</td>).)*?<img\b", compiled, re.S
        )
        if unframed:
            issues.append(f"{len(unframed)} table image cell(s) without a screenshot frame in {html_path}")

    heads = heading_texts(open(html_path, encoding="utf-8").read()) if html_path else set()
    stranded: list[tuple[int, str]] = []
    gaps: list[float] = []
    area = page_h - HEADER_BAND_PT - FOOTER_BAND_PT
    for index, page in enumerate(doc):
        bottoms = []
        last_text = None
        for block in page.get_text("blocks"):
            if block[4].strip() and block[1] > HEADER_BAND_PT and block[3] < page_h - FOOTER_BAND_PT:
                bottoms.append(block[3])
                if last_text is None or block[3] >= last_text[3]:
                    last_text = block
        for info in page.get_image_info():
            box = info["bbox"]
            if box[3] - box[1] > 20:
                bottoms.append(min(box[3], page_h - FOOTER_BAND_PT))
        for drawing in page.get_drawings():
            rect = drawing["rect"]
            if 20 < rect.height < area * 0.9 and rect.width > 100:
                bottoms.append(min(rect.y1, page_h - FOOTER_BAND_PT))
        bottom = max(bottoms) if bottoms else HEADER_BAND_PT
        gaps.append(max(0.0, (page_h - FOOTER_BAND_PT - bottom) / area))
        if heads and last_text is not None and re.sub(r"\s+", "", last_text[4]) in heads:
            stranded.append((index + 1, last_text[4].strip().replace("\n", " ")[:70]))
    for number, text in stranded:
        issues.append(f"page {number} ends with a heading or lead-in: {text!r}")

    return {
        "pdf": pdf_path,
        "pages": doc.page_count,
        "body_pt": body,
        "cover_full_bleed": full,
        "trailing_gap_page_equivalents": round(sum(gaps), 1),
        "pages_trailing_gap_over_25pct": sum(g > 0.25 for g in gaps),
        "pages_trailing_gap_over_50pct": sum(g > 0.5 for g in gaps),
        "stranded_lead_ins": len(stranded),
        "figure_rows_checked": figure_rows_checked,
        "text_right_pt": round(text_right, 1),
        "issues": issues,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("pdf")
    parser.add_argument("--html", help="compiled book HTML (build_book_pdf.py --keep-html)")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    try:
        import pymupdf  # noqa: F401,PLC0415
    except ImportError:
        print("check_book_pdf_layout: PyMuPDF is required (pip install pymupdf)", file=sys.stderr)
        return 2
    report = analyse(args.pdf, args.html)
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print(
            f"book pdf layout: {report['pages']} pages, body {report['body_pt']} pt, "
            f"cover full-bleed {report['cover_full_bleed']}, trailing whitespace "
            f"{report['trailing_gap_page_equivalents']} page-equivalents "
            f"({report['pages_trailing_gap_over_25pct']} pages >25% empty, "
            f"{report['pages_trailing_gap_over_50pct']} >50%), "
            f"{report['stranded_lead_ins']} stranded heading(s)/lead-in(s), "
            f"{report['figure_rows_checked']} screenshot frame row(s) checked"
        )
        for issue in report["issues"]:
            print(f"  issue: {issue}")
    return 1 if report["issues"] else 0


if __name__ == "__main__":
    sys.exit(main())
