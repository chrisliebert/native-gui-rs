#!/usr/bin/env python3
"""Data + structure checker for docs/webview-tax-calculator.html (BIZ-002, B-193).

The calculator is only useful if its numbers keep matching the documents that own
them, so this checker parses both sides and compares:

- measured rows against ``docs/benchmarks/comparison.md`` (release exe MiB,
  time-to-window ms, working-set MiB);
- the Electron vendor-estimate row against ``docs/the-webview-tax.md``
  (converted from MB to MiB with 1 MB = 1.048576 MB, rounded);
- structure: every ``href`` that points into the repository resolves, the only
  external reference is the project repository, and no remote asset is loaded.

With ``node`` available it also runs ``scripts/webview_tax_calculator_smoke.mjs``
(the DOM-stub render smoke); without node that step is reported as skipped and the
data checks still decide the exit code.

Usage: python3 scripts/check_webview_tax_calculator.py
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAGE = os.path.join(ROOT, "docs", "webview-tax-calculator.html")
COMPARISON = os.path.join(ROOT, "docs", "benchmarks", "comparison.md")
TAX = os.path.join(ROOT, "docs", "the-webview-tax.md")
SMOKE = os.path.join(ROOT, "scripts", "webview_tax_calculator_smoke.mjs")

# page row id -> framework name in docs/benchmarks/comparison.md
MEASURED = {
    "native": "native-gui-rs",
    "tauri": "Tauri",
    "egui": "egui",
    "iced": "iced",
}


def comparison_row(name: str) -> dict[str, str] | None:
    with open(COMPARISON, encoding="utf-8") as fh:
        for line in fh:
            if line.startswith("| ") and name in line and "MiB" in line:
                cells = [c.strip() for c in line.strip("|\n").split("|")]
                if len(cells) >= 5:
                    return {
                        "exe": cells[1].split()[0],
                        "t2w": cells[2].split()[0],
                        "working_set": cells[3].split()[0],
                    }
    return None


def main() -> int:
    issues: list[str] = []

    with open(PAGE, encoding="utf-8") as fh:
        page = fh.read()

    def page_value(row_id: str, field: str) -> float:
        match = re.search(
            r'id: "%s".*?ramMib: ([\d.]+), diskMib: ([\d.]+), startupMs: ([\d.]+)'
            % re.escape(row_id),
            page,
            re.S,
        )
        if not match:
            raise SystemExit(f"page row not found: {row_id}")
        return {
            "ram": float(match.group(1)),
            "disk": float(match.group(2)),
            "startup": float(match.group(3)),
        }[field]

    # 1. Measured rows mirror comparison.md exactly.
    for row_id, doc_name in MEASURED.items():
        row = comparison_row(doc_name)
        if row is None:
            issues.append(f"comparison.md row missing: {doc_name}")
            continue
        for field, expected in (
            ("ram", float(row["working_set"])),
            ("disk", float(row["exe"])),
            ("startup", float(row["t2w"])),
        ):
            actual = page_value(row_id, field)
            if actual != expected:
                issues.append(f"{row_id}.{field}: page {actual} != docs {expected}")

    # 2. Electron estimate row is the documented vendor figure, MB -> MiB.
    with open(TAX, encoding="utf-8") as fh:
        tax = fh.read()
    if "~150 MB" not in tax or "~120 MB" not in tax:
        issues.append("the-webview-tax.md no longer carries the ~150/~120 MB estimate")
    match = re.search(r'id: "electron".*?ramMib: (\d+), diskMib: (\d+)', page, re.S)
    if not match:
        issues.append("electron row not found in the page")
    else:
        expected_ram = round(150 / 1.048576)
        expected_disk = round(120 / 1.048576)
        if int(match.group(1)) != expected_ram:
            issues.append(f"electron.ramMib: {match.group(1)} != converted {expected_ram}")
        if int(match.group(2)) != expected_disk:
            issues.append(f"electron.diskMib: {match.group(2)} != converted {expected_disk}")

    # 3. Structure: repo links resolve; only the repository is external; no remote assets.
    for href in re.findall(r'href="([^"]+)"', page):
        if href.startswith("https://"):
            if href != "https://github.com/chrisliebert/native-gui-rs":
                issues.append(f"unexpected external link: {href}")
            continue
        if href.startswith("#"):
            continue
        target = os.path.normpath(os.path.join(os.path.dirname(PAGE), href))
        if not os.path.exists(target):
            issues.append(f"broken repository link: {href}")
    for attr in re.findall(r'(?:src|srcset)="([^"]+)"', page):
        issues.append(f"page should not load remote or additional assets: {attr}")
    if "@import" in page:
        issues.append("page should not @import external styles")

    # 4. Optional runtime smoke.
    node = shutil.which("node")
    if node and os.path.exists(SMOKE):
        result = subprocess.run(
            [node, SMOKE], cwd=ROOT, capture_output=True, text=True
        )
        if result.returncode != 0:
            issues.append(f"node smoke failed:\n{result.stdout}{result.stderr}")
        else:
            print(result.stdout.strip())
    else:
        print("node smoke: skipped (node not installed)")

    if issues:
        print(f"webview-tax-calculator check: {len(issues)} issue(s)")
        for issue in issues:
            print(f"  ERROR: {issue}")
        return 1
    print("webview-tax-calculator check: 0 issue(s) — data matches the source docs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
