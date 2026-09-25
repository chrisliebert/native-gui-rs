#!/usr/bin/env python3
"""Fixture tests for scripts/check_webview_tax_page.py (B-193).

Builds a temporary docs tree from the real source files, then mutates the
calculator page in ways the checker must catch, plus one pristine pass.

Usage: python scripts/check_webview_tax_page_test.py
"""

from __future__ import annotations

import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_webview_tax_page as checker  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


def build_tree(tmp: Path, page_text: str) -> dict:
    (tmp / "docs" / "business").mkdir(parents=True)
    (tmp / "docs" / "benchmarks").mkdir(parents=True)
    page = tmp / "docs" / "business" / "webview-tax-calculator.html"
    page.write_text(page_text, encoding="utf-8")
    for rel in (checker.COMPARISON_REL, checker.ESSAY_REL, checker.RESULTS_REL):
        (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / rel, tmp / rel)
    return {
        "page": page,
        "comparison": tmp / checker.COMPARISON_REL,
        "essay": tmp / checker.ESSAY_REL,
        "results": tmp / checker.RESULTS_REL,
    }


def run_case(name: str, page_text: str, expect_issue: bool, expect_needle: str = "") -> bool:
    with tempfile.TemporaryDirectory() as raw:
        tree = build_tree(Path(raw), page_text)
        issues = checker.check_page(
            tree["page"], tree["comparison"], tree["essay"], tree["results"]
        )
    if expect_issue:
        ok = bool(issues) and (
            not expect_needle or any(expect_needle in issue for issue in issues)
        )
    else:
        ok = not issues
    status = "PASS" if ok else "FAIL"
    print(f"  {status}: {name}" + ("" if ok else f" -> {issues[:3]}"))
    return ok


def main() -> int:
    pristine = (ROOT / checker.PAGE_REL).read_text(encoding="utf-8")
    failures = 0

    print("webview-tax page checker fixtures")

    failures += not run_case("pristine page passes", pristine, expect_issue=False)

    failures += not run_case(
        "static fallback drift is caught",
        pristine.replace(">36.6 GiB<", ">99.9 GiB<"),
        expect_issue=True,
        expect_needle="ramtotal-electron",
    )

    failures += not run_case(
        "island figure drift vs comparison.md is caught",
        pristine.replace('"ramMiB": 16.34', '"ramMiB": 15.0'),
        expect_issue=True,
        expect_needle="native.ramMiB",
    )

    failures += not run_case(
        "remote script asset is rejected",
        pristine.replace("</body>", '<script src="https://cdn.example.com/x.js"></script></body>'),
        expect_issue=True,
        expect_needle="offline",
    )

    failures += not run_case(
        "remote stylesheet is rejected",
        pristine.replace(
            "</head>", '<link rel="stylesheet" href="https://cdn.example.com/x.css"></head>'
        ),
        expect_issue=True,
        expect_needle="offline",
    )

    total = 5
    passed = total - failures
    print(f"webview-tax page checker fixtures: {passed}/{total}")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
