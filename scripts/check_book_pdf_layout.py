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
   that introduces a table or figure (title stranded from what it introduces).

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
            f"{report['stranded_lead_ins']} stranded heading(s)/lead-in(s)"
        )
        for issue in report["issues"]:
            print(f"  issue: {issue}")
    return 1 if report["issues"] else 0


if __name__ == "__main__":
    sys.exit(main())
