#!/usr/bin/env python3
"""Checker for the WebView Tax calculator page (B-193 / BIZ-002).

The page `docs/business/webview-tax-calculator.html` is lead-generation material:
every figure on it must trace back to the source documents, the static fallback
cells must agree with what the page's own script computes, and the page must
never depend on a remote asset. This checker enforces all three.

Sources of truth:
- `docs/benchmarks/comparison.md`  - measured rows (native-gui-rs, egui, iced, Tauri)
- `docs/audits/the-webview-tax.md`        - Electron vendor estimates + the native 2026-09-13 sample
- `docs/benchmarks/benchmark-results.md`      - the native footprint notes the page cites

Usage:
    python scripts/check_webview_tax_page.py [--root .]
    python scripts/check_webview_tax_page.py --self-test   # (see *_test.py instead)

Exit code 0 = clean; 1 = issues (printed).
"""

from __future__ import annotations

import argparse
import html
import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path

PAGE_REL = "docs/business/webview-tax-calculator.html"
COMPARISON_REL = "docs/benchmarks/comparison.md"
ESSAY_REL = "docs/audits/the-webview-tax.md"
RESULTS_REL = "docs/benchmarks/benchmark-results.md"

DEFAULT_SESSIONS = 250
GiB = 1024


class _Parser(HTMLParser):
    """Minimal parse-runner: raises on malformed markup the parser notices."""

    def error(self, message):  # pragma: no cover - legacy hook
        raise RuntimeError(message)


def extract_island(page_text: str) -> dict:
    match = re.search(
        r'<script type="application/json" id="webview-tax-data">\s*(\{.*?\})\s*</script>',
        page_text,
        re.DOTALL,
    )
    if not match:
        raise ValueError("data island (#webview-tax-data) not found")
    return json.loads(match.group(1))


def parse_comparison(text: str) -> dict:
    """Pull the measured result rows out of comparison.md."""
    rows = {}
    for line in text.splitlines():
        if not line.startswith("|"):
            continue
        cells = [c.strip() for c in line.strip("|").split("|")]
        if len(cells) < 5:
            continue
        name, exe, ttw, ws = cells[0], cells[1], cells[2], cells[3]
        key = None
        if name == "native-gui-rs":
            key = "native"
        elif name.startswith("egui"):
            key = "egui"
        elif name.startswith("iced"):
            key = "iced"
        elif name == "Tauri":
            key = "tauri"
        if key is None:
            continue
        exe_m = re.match(r"^([0-9.]+) MiB$", exe)
        ws_m = re.match(r"^([0-9.]+) MiB$", ws)
        ttw_m = re.match(r"^([0-9.]+) ms$", ttw)
        if exe_m and ws_m and ttw_m:
            rows[key] = {
                "exe": float(exe_m.group(1)),
                "ws": float(ws_m.group(1)),
                "ttw": float(ttw_m.group(1)),
            }
    return rows


def parse_essay_electron(text: str) -> dict:
    """Pull the Electron vendor-estimate row and the native measured sample."""
    electron = re.search(
        r"\|\s*Electron\s*\|\s*~(\d+)\s*MB\s*\|\s*~(\d+)\s*MB\s*\|", text
    )
    tauri_estimate = re.search(
        r"\|\s*Tauri \(WebKit\)\s*\|\s*~(\d+)\s*MB\s*\|\s*~(\d+)\s*MB\s*\|", text
    )
    sample = re.search(
        r"(\d+\.\d+) MiB working set / (\d+\.\d+) MiB private commit, (\d+\.\d+) MiB\s*\n?binary",
        text,
    )
    out = {}
    if electron:
        out["electron"] = (float(electron.group(1)), float(electron.group(2)))
    if tauri_estimate:
        out["tauri_estimate"] = (
            float(tauri_estimate.group(1)),
            float(tauri_estimate.group(2)),
        )
    if sample:
        out["native_sample"] = (
            float(sample.group(1)),
            float(sample.group(2)),
            float(sample.group(3)),
        )
    return out


def extract_data_cells(page_text: str) -> dict:
    cells: dict[str, list[str]] = {}
    for name, value in re.findall(r'data-cell="([^"]+)">([^<]*)<', page_text):
        cells.setdefault(name, []).append(html.unescape(value).strip())
    return cells


def extract_data_out(page_text: str) -> dict:
    cells: dict[str, list[str]] = {}
    for name, value in re.findall(r'data-out="([^"]+)">([^<]*)<', page_text):
        cells.setdefault(name, []).append(html.unescape(value).strip())
    return cells


def extract_bar_widths(page_text: str) -> dict:
    widths = {}
    for name, width in re.findall(
        r'data-bar="([^"]+)"\s+style="width:([0-9.]+)%"', page_text
    ):
        widths[name] = float(width)
    return widths


def fmt_mib(value: float) -> str:
    """Mirror the page's JS fmtMiB()."""
    if abs(value) >= GiB:
        return f"{value / GiB:.1f} GiB"
    rounded = round(value * 100) / 100
    if abs(rounded - round(rounded)) < 1e-9:
        return f"{round(rounded)} MiB"
    return f"{rounded} MiB"


def per_session(value: float, estimate: bool, unit_mb: bool = False) -> str:
    """Mirror the page's JS perSessionText()/bundleSessionText()."""
    if estimate:
        return f"\u2248{value:g} MB"
    text = f"{value:.2f}"
    if text.endswith("0"):
        text = text[:-1]
    return text + " MiB"


def check_page(
    page_path: Path,
    comparison_path: Path,
    essay_path: Path,
    results_path: Path,
) -> list[str]:
    issues: list[str] = []
    page_text = page_path.read_text(encoding="utf-8")
    page_visible = html.unescape(page_text)
    comparison_text = comparison_path.read_text(encoding="utf-8")
    essay_text = essay_path.read_text(encoding="utf-8")
    results_text = results_path.read_text(encoding="utf-8")

    # 1. Markup parses.
    try:
        _Parser().feed(page_text)
    except Exception as exc:  # pragma: no cover - defensive
        issues.append(f"page does not parse as HTML: {exc}")

    # 2. Data island parses.
    try:
        island = extract_island(page_text)
    except (ValueError, json.JSONDecodeError) as exc:
        issues.append(f"data island: {exc}")
        return issues

    frameworks = {f["id"]: f for f in island.get("frameworks", [])}
    custom = {f["id"]: f for f in island.get("customRenderers", [])}
    for expected in ("electron", "tauri", "native"):
        if expected not in frameworks:
            issues.append(f"data island is missing framework '{expected}'")

    # 3. Measured figures match docs/benchmarks/comparison.md exactly.
    measured = parse_comparison(comparison_text)
    for key in ("tauri", "native"):
        row = measured.get(key)
        fw = frameworks.get(key)
        if not row or not fw:
            continue
        for field, source_field in (("ramMiB", "ws"), ("bundleMiB", "exe"), ("ttwMs", "ttw")):
            if abs(float(fw[field]) - row[source_field]) > 1e-9:
                issues.append(
                    f"{key}.{field}={fw[field]} does not match comparison.md "
                    f"{source_field}={row[source_field]}"
                )
    for key in ("egui", "iced"):
        row = measured.get(key)
        fw = custom.get(key)
        if not row or not fw:
            continue
        for field, source_field in (("ramMiB", "ws"), ("bundleMiB", "exe"), ("ttwMs", "ttw")):
            if abs(float(fw[field]) - row[source_field]) > 1e-9:
                issues.append(
                    f"customRenderers[{key}].{field}={fw[field]} does not match "
                    f"comparison.md {source_field}={row[source_field]}"
                )

    # 4. Electron cells match the vendor-estimate row in the essay.
    essay = parse_essay_electron(essay_text)
    electron = frameworks.get("electron")
    if "electron" not in essay:
        issues.append("docs/audits/the-webview-tax.md no longer carries the Electron estimate row")
    elif electron:
        ram, bundle = essay["electron"]
        if float(electron["ramMiB"]) != ram or float(electron["bundleMiB"]) != bundle:
            issues.append(
                "Electron cells do not match the essay's vendor estimates "
                f"({electron['ramMiB']}/{electron['bundleMiB']} vs {ram:g}/{bundle:g})"
            )
        if electron.get("ttwMs") is not None:
            issues.append("Electron time-to-window must stay unmeasured (null) until B-357")
        if electron.get("evidence") != "vendor-estimate":
            issues.append("Electron row must be labelled vendor-estimate")

    # 5. The secondary Tauri estimate and the native sample remain cited on the page.
    if "tauri_estimate" in essay:
        ram, bundle = essay["tauri_estimate"]
        for needle in (f"\u2248{ram:g}", f"\u2248{bundle:g}"):
            if needle not in page_visible:
                issues.append(f"page no longer mentions the Tauri vendor estimate value {needle}")
    if "native_sample" in essay:
        ws, private, binary = essay["native_sample"]
        for needle in (f"{ws}", f"{private}", f"{binary}"):
            if needle not in page_visible:
                issues.append(f"page no longer cites the native measured sample value {needle}")
        if not re.search(r"\d+\.\d+ MiB working set", results_text):
            issues.append("docs/benchmarks/benchmark-results.md no longer documents the working-set sample")

    # 6. Static fallback cells equal what the page's own script computes.
    cells = extract_data_cells(page_text)
    outs = extract_data_out(page_text)
    sessions = DEFAULT_SESSIONS
    for fid, fw in frameworks.items():
        est = fw.get("evidence") == "vendor-estimate"
        expected = {
            f"ram-{fid}": per_session(float(fw["ramMiB"]), est),
            f"ramtotal-{fid}": fmt_mib(float(fw["ramMiB"]) * sessions),
            f"bundle-{fid}": per_session(float(fw["bundleMiB"]), est),
            f"bundletotal-{fid}": fmt_mib(float(fw["bundleMiB"]) * sessions),
        }
        if fw.get("ttwMs") is not None:
            expected[f"ttw-{fid}"] = f"{fw['ttwMs']:g} ms"
        for name, want in expected.items():
            got = cells.get(name)
            if not got or got[0] != want:
                issues.append(
                    f"static cell {name} shows {got[0] if got else 'MISSING'!r}, "
                    f"script computes {want!r} at {sessions} sessions"
                )
    native = frameworks.get("native", {})
    electron = frameworks.get("electron", {})
    tauri = frameworks.get("tauri", {})
    if native and electron and tauri:
        expected_outs = {
            "sessions": str(sessions),
            "save-ram-electron": fmt_mib((float(electron["ramMiB"]) - float(native["ramMiB"])) * sessions),
            "save-ram-electron-persession": f"{float(electron['ramMiB']) - float(native['ramMiB']):.2f} MiB",
            "save-ram-tauri": fmt_mib((float(tauri["ramMiB"]) - float(native["ramMiB"])) * sessions),
            "save-ram-tauri-persession": f"{float(tauri['ramMiB']) - float(native['ramMiB']):.2f} MiB",
            "save-bundle-electron": fmt_mib((float(electron["bundleMiB"]) - float(native["bundleMiB"])) * sessions),
            "save-bundle-electron-persession": f"{float(electron['bundleMiB']) - float(native['bundleMiB']):.2f} MiB",
            "vms-electron": f"{((float(electron['ramMiB']) - float(native['ramMiB'])) * sessions) / (16 * GiB):.1f}",
        }
        for name, want in expected_outs.items():
            got = outs.get(name)
            if not got:
                issues.append(f"static output {name} is missing")
                continue
            for value in got:
                if value != want:
                    issues.append(
                        f"static output {name} shows {value!r}, script computes {want!r}"
                    )

    # 7. Bar widths agree with chartMaxMiB.
    chart_max = float(island.get("chartMaxMiB", 0))
    widths = extract_bar_widths(page_text)
    for fid in list(frameworks) + list(custom):
        fw = frameworks.get(fid) or custom.get(fid)
        if not fw or fid not in widths:
            continue
        want = min(100.0, float(fw["ramMiB"]) / chart_max * 100.0)
        if abs(widths[fid] - want) > 0.05:
            issues.append(
                f"bar {fid} width {widths[fid]}% does not match ramMiB/chartMaxMiB ({want:.1f}%)"
            )

    # 8. No remote assets: the page must work offline.
    remote_patterns = [
        (r'src\s*=\s*["\']https?:', "remote src= attribute"),
        (r"@import", "CSS @import"),
        (r"url\(\s*[\"']?https?:", "remote url() in CSS"),
        (r"<link[^>]+href\s*=\s*[\"']https?:", "remote stylesheet/preload link"),
    ]
    for pattern, label in remote_patterns:
        if re.search(pattern, page_text, re.IGNORECASE):
            issues.append(f"page must stay offline: found {label}")

    return issues


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=".", help="repository root (default: .)")
    args = parser.parse_args(argv)
    root = Path(args.root).resolve()
    issues = check_page(
        root / PAGE_REL,
        root / COMPARISON_REL,
        root / ESSAY_REL,
        root / RESULTS_REL,
    )
    if issues:
        print(f"webview-tax page check: {len(issues)} issue(s)")
        for issue in issues:
            print(f"  - {issue}")
        return 1
    print("webview-tax page check: OK (figures match sources, static cells match script, no remote assets)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
