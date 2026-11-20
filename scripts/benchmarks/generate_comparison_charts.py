#!/usr/bin/env python3
"""Draw the framework-comparison SVG charts in docs/visualizations from the
JSON files that scripts/benchmarks/run_comparison.ps1 writes.

Every number on a chart, including the fine-print host line, is read from
the JSON; nothing is typed in by hand. Re-run after a new comparison run:

    python scripts/benchmarks/generate_comparison_charts.py            # ARM64 run
    python scripts/benchmarks/generate_comparison_charts.py --label "" # x64 files

Charts written (overwritten in place):
    release-executable-size.svg, process-memory-breakdown.svg,
    startup-samples.svg, competitive-benchmark-matrix.svg
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
from xml.sax.saxutils import escape

ROOT = Path(__file__).resolve().parents[2]
BENCH = ROOT / "docs" / "benchmarks"
OUT = ROOT / "docs" / "visualizations"
MIB = 1024 * 1024

FONT = "system-ui, -apple-system, Segoe UI, Roboto, Helvetica, Arial, sans-serif"
INK = "#0f172a"
MUTED = "#64748b"
GRID = "#e2e8f0"
NATIVE = "#2563eb"
OTHER = "#94a3b8"
WEBVIEW = "#f59e0b"
WIDTH = 840

# Display order and labels for the rows in comparison*.json.
ORDER = ["native-gui", "Tauri", "egui", "iced"]
LABELS = {"native-gui": "native-gui", "Tauri": "Tauri 2", "egui": "egui (glow)", "iced": "iced (wgpu)"}


def load(label: str) -> tuple[list[dict], list[dict], str]:
    suffix = f"-{label}" if label else ""
    rows_path = BENCH / f"comparison{suffix}.json"
    web_path = BENCH / f"comparison-webview{suffix}.json"
    rows = json.loads(rows_path.read_text(encoding="utf-8-sig"))
    web = json.loads(web_path.read_text(encoding="utf-8-sig")) if web_path.exists() else []
    if isinstance(rows, dict):
        rows = [rows]
    if isinstance(web, dict):
        web = [web]
    return rows, web, f"docs/benchmarks/{rows_path.name}"


def row(rows: list[dict], name: str) -> dict | None:
    return next((r for r in rows if r.get("name") == name), None)


def fine_print_lines(host: dict, runs: int | None, warmup: int | None) -> list[str]:
    """Readable host spec, split over two lines: hardware, then software."""
    cpu = host["cpu"].replace("(R)", "").replace("(TM)", "").replace("12th Gen ", "").replace(" - ", " ")
    cpu = " ".join(cpu.split())
    hw = [f"{cpu} ({host['cores']} cores / {host['threads']} threads)"]
    ram = f"{round(host['ram_bytes'] / 1024**3)} GB"
    if host.get("ram_type") and host.get("ram_mts"):
        ram += f" {host['ram_type']}-{host['ram_mts']}"
    hw.append(ram)
    if host.get("gpu"):
        hw.append(host["gpu"].replace("NVIDIA ", "").replace("(R)", "").replace("(TM)", ""))
    disk = host.get("os_disk")
    if disk:
        kind = "NVMe" if disk.get("bus") == "NVMe" else (disk.get("media") or disk.get("bus"))
        model = disk["model"].removeprefix("NVMe ")
        hw.append(f"OS drive {model} ({kind}, {disk['size_bytes'] / 1e9:,.0f} GB)")
    os_name = host["os"].removeprefix("Microsoft ")
    arch = host.get("os_arch")
    if arch and arch != "AMD64":
        os_name += f" {arch}"
    sw = [f"{os_name} {host['os_display_version']}, build {host['os_build']}"]
    if host.get("power_plan"):
        power = f"{host['power_plan']} power plan"
        if host.get("power_mode"):
            power += f", {host['power_mode']} mode"
        if host.get("power_source") == "AC":
            power += ", on AC power"
        elif host.get("power_source") == "battery":
            power += ", on battery"
        sw.append(power)
    if host.get("display"):
        disp = host["display"].split(" @ ")[0].replace("x", "\u00d7")
        if host.get("display_scale_percent"):
            disp += f" at {host['display_scale_percent']}% scale"
        sw.append(disp)
    rustc = (host.get("rustc") or "").split()
    if len(rustc) > 1:
        sw.append(f"Rust {rustc[1]}")
    sw.append(f"run {host['run_date']}")
    if runs:
        sw.append(f"{runs} launches each after {warmup} warm-ups")
    return wrap(["Measured on " + hw[0], *hw[1:], *sw])


def wrap(parts: list[str], limit: int = 128) -> list[str]:
    """Join spec parts with middots, breaking lines only between parts."""
    lines, cur = [], ""
    for part in parts:
        cand = f"{cur} \u00b7 {part}" if cur else part
        if cur and len(cand) > limit:
            lines.append(cur)
            cur = part
        else:
            cur = cand
    if cur:
        lines.append(cur)
    return lines


def text(x, y, s, size=13, weight=None, fill=INK, anchor=None, extra=""):
    attrs = f'x="{x:g}" y="{y:g}" font-size="{size}" fill="{fill}"'
    if weight:
        attrs += f' font-weight="{weight}"'
    if anchor:
        attrs += f' text-anchor="{anchor}"'
    return f"<text {attrs}{extra}>{escape(s)}</text>"


def svg(height: int, title: str, desc: str, body: list[str]) -> str:
    return "\n".join(
        [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{height}" viewBox="0 0 {WIDTH} {height}" role="img" aria-labelledby="title desc">',
            f'  <title id="title">{escape(title)}</title>',
            f'  <desc id="desc">{escape(desc)}</desc>',
            "  <!-- Generated by scripts/benchmarks/generate_comparison_charts.py; do not edit by hand. -->",
            f'  <rect width="{WIDTH}" height="{height}" rx="12" fill="#ffffff" stroke="{GRID}" stroke-width="1"/>',
            f'  <g font-family="{FONT}">',
            *("    " + b for b in body),
            "  </g>",
            "</svg>",
            "",
        ]
    )


def nice_max(v: float) -> tuple[float, float]:
    """Axis maximum and tick step covering v with 4-6 ticks."""
    if v <= 0:
        return 1.0, 0.25
    exp = 10 ** math.floor(math.log10(v))
    for m in (1, 2, 2.5, 5, 10):
        step = m * exp / 2
        top = math.ceil(v / step) * step
        if top / step <= 6:
            return top, step
    return math.ceil(v / exp) * exp, exp


def fmt_tick(v: float) -> str:
    return f"{v:g}" if v < 1000 else f"{v:,.0f}"


def bar_panel(y0, title, subtitle, items, unit, fmt, x0=170, x1=580, note_x=668):
    """items: (label, value, color, right_note, bold, overlay_value|None)."""
    top, step = nice_max(max(v for _, v, *_ in items))
    scale = (x1 - x0) / top
    rows_h = 22 * len(items)
    out = [
        f'<rect x="20" y="{y0}" width="800" height="{rows_h + 64}" rx="8" fill="#f8fafc" stroke="{GRID}" stroke-width="1"/>',
        text(34, y0 + 22, title, 13, "700", "#1e293b"),
        text(34, y0 + 40, subtitle, 12, None, MUTED),
    ]
    gy0, gy1 = y0 + 48, y0 + 48 + rows_h
    t = 0.0
    while t <= top + 1e-9:
        x = x0 + t * scale
        out.append(f'<line x1="{x:.1f}" y1="{gy0}" x2="{x:.1f}" y2="{gy1}" stroke="{GRID}" stroke-dasharray="2 2"/>')
        out.append(text(x, gy1 + 13, fmt_tick(t) + (f" {unit}" if t + step > top + 1e-9 else ""), 10, None, "#94a3b8", "middle"))
        t += step
    for i, (label, value, color, note, bold, overlay) in enumerate(items):
        y = gy0 + 4 + 22 * i
        lab_fill = "#1d4ed8" if bold else "#334155"
        out.append(text(34, y + 12, label, 13, "600" if bold else "500", lab_fill))
        w = max(value * scale, 1.5)
        out.append(f'<rect x="{x0}" y="{y}" width="{w:.2f}" height="16" rx="3" fill="{color}" data-value="{value:.4f}"/>')
        if overlay is not None:
            out.append(f'<rect x="{x0}" y="{y + 4}" width="{max(overlay * scale, 1.5):.2f}" height="8" rx="2" fill="#1e3a8a" data-value="{overlay:.4f}"/>')
        out.append(text(x1 + 12, y + 12, fmt(value), 12, "700" if bold else "600", lab_fill))
        if note:
            out.append(text(note_x, y + 12, note, 11, None, MUTED))
    return out, rows_h + 64


def footer(y, lines, source):
    out = []
    for i, line in enumerate(lines):
        out.append(text(24, y + 14 * i, line, 10.5, None, MUTED))
    out.append(text(24, y + 14 * len(lines) + 2, f"Source: {source} (scripts/benchmarks/run_comparison.ps1). One machine, one run.", 10.5, None, MUTED))
    return out, 14 * len(lines) + 10


def ratio(a: float, b: float) -> str:
    r = a / b
    return f"{r:.1f}\u00d7" if r < 10 else f"{r:.0f}\u00d7"


def build(label: str) -> dict[str, str]:
    rows, web, source = load(label)
    native = row(rows, "native-gui")
    host = native["host"]
    fp = fine_print_lines(host, native["ttw"]["runs"], native["ttw"].get("warmup_runs"))
    arch = host.get("os_arch") or host.get("arch")
    machine = "Windows 11 ARM64" if arch == "ARM64" else "Windows 11 x64"
    run_date = host["run_date"]
    present = [row(rows, n) for n in ORDER if row(rows, n)]
    electron = next((w for w in web if w.get("name") == "Electron" and w.get("ttw")), None)
    charts: dict[str, str] = {}
    fp_desc = " ".join(fp)

    # 1. Release executable size.
    base = native["size"] / MIB
    items = []
    for r in present:
        v = r["size"] / MIB
        note = "baseline" if r is native else f"{ratio(v, base)} larger" + (" (excl. WebView2)" if r["name"] == "Tauri" else "")
        items.append((LABELS[r["name"]], v, NATIVE if r is native else OTHER, note, r is native, None))
    body = [text(24, 34, "Bare-window release executable size", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | single release exe, not a full install", 13, None, MUTED)]
    panel, h = bar_panel(68, "RELEASE EXECUTABLE (lower is better)", "target/release exe only; runtime prerequisites such as WebView2 are not included", items, "MiB", lambda v: f"{v:.2f} MiB")
    body += panel
    f, fh = footer(68 + h + 22, fp, source)
    body += f
    desc = f"{machine}, {run_date}. " + "; ".join(f"{l}: {v:.2f} MiB" for l, v, *_ in items) + f". {fp_desc}"
    charts["release-executable-size.svg"] = svg(68 + h + 22 + fh + 8, "Bare-window release executable size", desc, body)

    # 2. Working set and private commit.
    items = []
    for r in present:
        ws = r["ws"]["working_set_bytes"] / MIB
        priv = r["ws"].get("private_bytes")
        priv = priv / MIB if priv else None
        note = f"private {priv:.2f} MiB" if priv is not None else ""
        if r["name"] == "Tauri":
            note = (note + "; " if note else "") + "no WebView2"
        items.append((LABELS[r["name"]], ws, NATIVE if r is native else OTHER, note, r is native, priv))
    if electron and electron.get("ws"):
        ews = electron["ws"]
        items.append(("Electron (main)", ews["working_set_bytes"] / MIB, WEBVIEW, "main process only", False, None))
        if ews.get("tree_working_set_bytes"):
            items.append(("Electron (tree)", ews["tree_working_set_bytes"] / MIB, WEBVIEW, f"main + {ews['child_count']} child processes", False, None))
    body = [text(24, 34, "Bare-window memory after the window appears", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | working set sampled 3 s after the window shows", 13, None, MUTED)]
    panel, h = bar_panel(68, "WORKING SET (lower is better)", "wide bar: whole-process working set; thin dark bar: private commit (memory committed for this process alone)", items, "MiB", lambda v: f"{v:.2f} MiB", x1=540, note_x=650)
    body += panel
    f, fh = footer(68 + h + 22, fp, source)
    body += f
    desc = f"{machine}, {run_date}. Working set 3 s after the window appears. " + "; ".join(
        f"{l}: {v:.2f} MiB" + (f" ({o:.2f} MiB private)" if o is not None else "") for l, v, _, _, _, o in items) + f". {fp_desc}"
    charts["process-memory-breakdown.svg"] = svg(68 + h + 22 + fh + 8, "Bare-window working set and private commit", desc, body)

    # 3. Startup samples (log scale, every timed launch drawn).
    series = []
    for r in present:
        series.append((LABELS[r["name"]] + (" window" if r["name"] == "Tauri" else ""), r["ttw"], NATIVE if r is native else OTHER, r is native))
        if r["name"] == "Tauri" and r.get("ttl"):
            series.append(("Tauri 2 page loaded", r["ttl"], WEBVIEW, False))
    if electron:
        series.append(("Electron window", electron["ttw"], WEBVIEW, False))
    lo = min(min(s["samples_ms"]) for _, s, _, _ in series)
    hi = max(max(s["samples_ms"]) for _, s, _, _ in series)
    steps = [m * 10 ** e for e in range(-1, 6) for m in (1, 2, 5)]
    lmin = max(v for v in steps if v <= lo)
    lmax = min(v for v in steps if v >= hi)
    x0, x1 = 190, 640
    def lx(v):
        return x0 + (math.log10(v) - math.log10(lmin)) / (math.log10(lmax) - math.log10(lmin)) * (x1 - x0)
    body = [text(24, 34, "Time to first window: every timed launch", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | {native['ttw']['runs']} launches per row after {native['ttw'].get('warmup_runs')} warm-ups, round-robin", 13, None, MUTED)]
    top = 72
    rows_h = 40 * len(series)
    body.append(f'<rect x="20" y="{top}" width="800" height="{rows_h + 70}" rx="8" fill="#f8fafc" stroke="{GRID}" stroke-width="1"/>')
    body.append(text(34, top + 22, "dots: single launches | bar: P10 to P90 | tick: median | log scale", 12, None, MUTED))
    body.append(text(660, top + 22, "median (P10\u2013P90)", 12, "600", "#334155"))
    gy0, gy1 = top + 34, top + 34 + rows_h
    for v in steps:
        if v < lmin - 1e-9 or v > lmax + 1e-9:
            continue
        m = round(v / 10 ** math.floor(math.log10(v)))
        if True:
            x = lx(v)
            body.append(f'<line x1="{x:.1f}" y1="{gy0}" x2="{x:.1f}" y2="{gy1}" stroke="{GRID}" stroke-dasharray="{"" if m == 1 else "2 2"}"/>')
            body.append(text(x, gy1 + 14, f"{v:,.0f}" + (" ms" if abs(v - lmax) < 1e-9 else ""), 10, None, "#94a3b8", "middle"))
    for i, (lab, s, color, bold) in enumerate(series):
        cy = gy0 + 20 + 40 * i
        body.append(text(34, cy + 4, lab, 13, "600" if bold else "500", "#1d4ed8" if bold else "#334155"))
        body.append(f'<rect x="{lx(s["p10_ms"]):.2f}" y="{cy - 7}" width="{max(lx(s["p90_ms"]) - lx(s["p10_ms"]), 1.5):.2f}" height="14" rx="3" fill="{color}" fill-opacity="0.25"/>')
        for k, v in enumerate(s["samples_ms"]):
            jitter = ((k * 7) % 5 - 2) * 2.2
            body.append(f'<circle cx="{lx(v):.2f}" cy="{cy + jitter:.1f}" r="2.6" fill="{color}" fill-opacity="0.75" data-ms="{v}"/>')
        mx = lx(s["median_ms"])
        body.append(f'<path d="M{mx:.2f} {cy - 11}V{cy + 11}" stroke="{INK}" stroke-width="2.5" data-median-ms="{s["median_ms"]}"/>')
        body.append(text(660, cy + 4, f"{s['median_ms']:,.1f} ms ({s['p10_ms']:,.1f}\u2013{s['p90_ms']:,.1f})", 12, "700" if bold else "600", "#1d4ed8" if bold else "#334155"))
    y = gy1 + 58
    body.append(text(24, y, "Tauri and Electron show an empty window before their web page has loaded; the native-gui window already holds its real controls.", 10.5, None, MUTED))
    f, fh = footer(y + 16, fp, source)
    body += f
    desc = f"{machine}, {run_date}. Time from process start to the first visible window. " + "; ".join(
        f"{lab}: median {s['median_ms']:.1f} ms, P10 {s['p10_ms']:.1f}, P90 {s['p90_ms']:.1f}, n={s['runs']}" for lab, s, _, _ in series) + f". {fp_desc}"
    charts["startup-samples.svg"] = svg(y + 16 + fh + 8, "Time to first window, every timed launch", desc, body)

    # 4. Matrix: three panels.
    body = [text(24, 34, "Bare-window comparison: size, memory, startup", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | single-window release builds | lower is better in every panel", 13, None, MUTED)]
    y = 68
    size_items = [(LABELS[r["name"]], r["size"] / MIB, NATIVE if r is native else OTHER,
                   "baseline" if r is native else f"{ratio(r['size'], native['size'])} larger", r is native, None) for r in present]
    p, h = bar_panel(y, "1. RELEASE EXECUTABLE", "single exe in target/release; excludes WebView2 and other system runtimes", size_items, "MiB", lambda v: f"{v:.2f} MiB")
    body += p
    y += h + 12
    nws = native["ws"]["working_set_bytes"]
    ws_items = [(LABELS[r["name"]], r["ws"]["working_set_bytes"] / MIB, NATIVE if r is native else OTHER,
                 "baseline" if r is native else (f"{ratio(r['ws']['working_set_bytes'], nws)} more" if r["ws"]["working_set_bytes"] >= nws else f"{ratio(nws, r['ws']['working_set_bytes'])} less"),
                 r is native, None) for r in present]
    p, h = bar_panel(y, "2. WORKING SET 3 s AFTER THE WINDOW SHOWS", "whole process; Tauri's WebView2 processes are not counted", ws_items, "MiB", lambda v: f"{v:.2f} MiB")
    body += p
    y += h + 12
    nt = native["ttw"]["median_ms"]
    t_items = []
    for r in present:
        m = r["ttw"]["median_ms"]
        note = "baseline" if r is native else (f"{ratio(m, nt)} slower" if m >= nt else f"{ratio(nt, m)} faster")
        if r["name"] == "Tauri":
            note += ", blank window"
        t_items.append((LABELS[r["name"]], m, NATIVE if r is native else OTHER, note, r is native, None))
    p, h = bar_panel(y, "3. TIME TO FIRST WINDOW (MEDIAN)", f"{native['ttw']['runs']} launches each; see startup-samples.svg for the spread", t_items, "ms", lambda v: f"{v:,.1f} ms")
    body += p
    y += h + 22
    f, fh = footer(y, fp, source)
    body += f
    desc = (f"{machine}, {run_date}. Release exe: " + "; ".join(f"{l} {v:.2f} MiB" for l, v, *_ in size_items)
            + ". Working set: " + "; ".join(f"{l} {v:.2f} MiB" for l, v, *_ in ws_items)
            + ". Time to first window, median: " + "; ".join(f"{l} {v:.1f} ms" for l, v, *_ in t_items) + f". {fp_desc}")
    charts["competitive-benchmark-matrix.svg"] = svg(y + fh + 8, "Bare-window comparison: size, memory, startup", desc, body)
    return charts


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--label", default="arm64", help="run label used by run_comparison.ps1 -Label ('' for the unlabelled x64 files)")
    ap.add_argument("--out", type=Path, default=OUT)
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for name, content in build(args.label).items():
        (args.out / name).write_text(content, encoding="utf-8", newline="\n")
        print(f"wrote {args.out / name}")


if __name__ == "__main__":
    main()
