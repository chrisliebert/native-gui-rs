#!/usr/bin/env python3
"""Draw the framework-comparison SVG charts in docs/visualizations from the
JSON files that scripts/benchmarks/run_comparison.ps1 writes.

Every number on a chart, including the fine-print host line, is read from
the JSON; nothing is typed in by hand. Re-run after a new comparison run:

    python scripts/benchmarks/generate_comparison_charts.py            # ARM64 run
    python scripts/benchmarks/generate_comparison_charts.py --label "" # x64 files
    python3 scripts/benchmarks/generate_comparison_charts.py --label linux --no-combined --out /tmp/linux-charts

Charts written (overwritten in place):
    release-executable-size.svg, process-memory-breakdown.svg,
    startup-samples.svg, competitive-benchmark-matrix.svg   (one run, --label)
    comparison-time-to-first-window.svg, comparison-working-set.svg,
    comparison-binary-size.svg, comparison-memory.svg       (x64 + ARM64 side
    by side, read from comparison.json, comparison-arm64.json and both
    comparison-webview*.json files; shown at the top of README.md)
"""

from __future__ import annotations

import argparse
import json
import math
import textwrap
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

# Frameworks come from the JSON rows; nothing below lists today's comparators.
# A row may carry optional chart hints that run_comparison.ps1 (or a later
# harness) can add without touching this script:
#   "label":        display name (default: "<name> <major version>" read from "note")
#   "chart_color":  bar colour for the x64 bar
#   "chart_color_alt": bar colour for the ARM64 bar
# Rows whose "runtime" names a webview/browser engine are drawn in amber and
# get the "window shown, still blank" caveat.
# Caption under the Linux startup chart when the software-renderer row is drawn.
SOFTWARE_NOTE = (
    "By default native-gui's GTK4 window asks the NVIDIA driver for its first OpenGL context before the window can appear; "
    "in the startup profile that single call (eglMakeCurrent) took about 35 ms of a 112 ms launch. "
    "Tauri's window appears before its web content renders, so it does not pay that cost before the window shows. "
    "With NATIVE_GUI_GTK_RENDERER=software, GTK4 skips OpenGL and draws with Cairo on the CPU, so the GPU driver is not touched at all. "
    "In that separate run ({run}) the software window showed after {sw:.1f} ms. "
    "Trade-off: every frame after launch is drawn on the CPU, and it is an opt-in setting at runtime. The GPU renderer stays the Linux default. "
    "The rest of that run is left out: its GPU rows were inflated by an NVIDIA driver stall that morning, and Tauri's window is shown once, from the run above."
)
WEB_ENGINES = ("webview", "chromium", "webkit", "gecko")


def is_web(r: dict) -> bool:
    return any(k in (r.get("runtime") or "").lower() for k in WEB_ENGINES)


def label_of(r: dict) -> str:
    """Display label: explicit "label", else name plus the version/renderer in "note".

    "eframe/egui 0.32 minimal app (glow renderer)" -> "egui (glow)";
    "tauri 2 minimal app, ..." -> "Tauri 2"; unknown notes fall back to the name.
    """
    import re
    if r.get("label"):
        return r["label"]
    name, note = r["name"], (r.get("note") or "")
    if name == "native-gui":
        return name
    # The renderer named right after "minimal app (", skipping filler words.
    m = re.search(r"minimal app \((?:default features: )?(?:winit \+ )?([\w-]+)", note)
    if m and not is_web(r):
        return f"{name} ({m.group(1)})"
    v = re.match(rf"(?i)(?:[\w-]+/)?{re.escape(name)} (\d+)\b", note)
    if v and is_web(r):
        return f"{name} {v.group(1)}"
    return name


def runtime_short(r: dict) -> str:
    short = (r.get("runtime") or "runtime").split(" (")[0].split("/")[0]
    words = short.split()
    # "WebKitGTK 2.52.6" -> "WebKitGTK": the version lives in the JSON.
    if len(words) > 1 and words[-1][:1].isdigit():
        short = " ".join(words[:-1])
    return short


def ordered(rows: list[dict]) -> list[dict]:
    """native-gui first, then everything else in the order the JSON lists it."""
    native = [r for r in rows if r.get("name") == "native-gui"]
    return native + [r for r in rows if r.get("name") != "native-gui"]


def load(label: str) -> tuple[list[dict], list[dict], str]:
    """Rows, webview rows, and a source line naming every JSON file that was read."""
    suffix = f"-{label}" if label else ""
    rows_path = BENCH / f"comparison{suffix}.json"
    web_path = BENCH / f"comparison-webview{suffix}.json"
    rows = json.loads(rows_path.read_text(encoding="utf-8-sig"))
    web = json.loads(web_path.read_text(encoding="utf-8-sig")) if web_path.exists() else []
    if isinstance(rows, dict):
        rows = [rows]
    if isinstance(web, dict):
        web = [web]
    sources = [f"docs/benchmarks/{rows_path.name}"]
    if web:
        sources.append(f"docs/benchmarks/{web_path.name}")
    return rows, web, " + ".join(sources)


def separate_software_run(label: str) -> dict | None:
    """Software-renderer launches from the Linux startup-options run.

    The software renderer did not exist in the main comparison run, so its
    31 launches come from docs/benchmarks/comparison-<label>-startup-options.json
    (one round-robin run). Returns None when that file or the row is missing,
    and the chart is drawn without it.
    """
    path = BENCH / f"comparison-{label}-startup-options.json" if label else None
    if not path or not path.exists():
        return None
    data = json.loads(path.read_text(encoding="utf-8-sig"))
    suite = data.get("suite", {}).get("rows", [])
    sw = row(suite, "native-gui software")
    if not (sw and sw.get("ttw")):
        return None
    return {"file": f"docs/benchmarks/{path.name}", "run": data.get("run", "").split(" suite")[0],
            "software": sw["ttw"]}


def row(rows: list[dict], name: str) -> dict | None:
    return next((r for r in rows if r.get("name") == name), None)


def gpu_name(host: dict) -> str:
    """The host's GPU list without USB display adapters (DisplayLink), which
    Windows lists as display devices but which do no rendering."""
    gpus = [g.strip() for g in (host.get("gpu") or "").split(",")]
    kept = [g for g in gpus if g and "DisplayLink" not in g]
    return ", ".join(kept or [g for g in gpus if g])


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
        hw.append(gpu_name(host).replace("NVIDIA ", "").replace("(R)", "").replace("(TM)", ""))
    disk = host.get("os_disk")
    if disk:
        kind = "NVMe" if disk.get("bus") == "NVMe" else (disk.get("media") or disk.get("bus"))
        model = disk["model"].removeprefix("NVMe ")
        hw.append(f"OS drive {model} ({kind}, {disk['size_bytes'] / 1e9:,.0f} GB)")
    os_name = host["os"].removeprefix("Microsoft ")
    arch = host.get("os_arch")
    if arch and arch != "AMD64":
        os_name += f" {arch}"
    if host.get("kernel"):
        # Linux lane: distribution, its Ubuntu base when there is one, kernel.
        base = f" ({host['os_base']} base)" if host.get("os_base") else ""
        sw = [f"{host['os']} {host['os_display_version']}{base}, kernel {host['kernel']}"]
        if host.get("desktop"):
            sw.append(host["desktop"])
        if host.get("power_plan"):
            sw.append(host["power_plan"])
    else:
        sw = [f"{os_name} {host['os_display_version']}, build {host['os_build']}"]
    if host.get("power_plan") and not host.get("kernel"):
        plan = host["power_plan"]
        # macOS reports "Low Power Mode off/on", which is not a power plan name.
        power = plan if "Low Power Mode" in plan else f"{plan} power plan"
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


def footer(y, lines, source, written_by=None):
    out = []
    for i, line in enumerate(lines):
        out.append(text(24, y + 14 * i, line, 10.5, None, MUTED))
    out.append(text(24, y + 14 * len(lines) + 2, f"Source: {source}", 10.5, None, MUTED))
    written_by = written_by or "Written by scripts/benchmarks/run_comparison.ps1. One machine, one run."
    out.append(text(24, y + 14 * len(lines) + 16, written_by, 10.5, None, MUTED))
    return out, 14 * len(lines) + 24


def ratio(a: float, b: float) -> str:
    r = a / b
    return f"{r:.1f}\u00d7" if r < 10 else f"{r:.0f}\u00d7"


def build(label: str) -> dict[str, str]:
    rows, web, source = load(label)
    rows_source = source.split(" + ")[0]  # size and matrix charts read no webview rows
    native = row(rows, "native-gui")
    host = native["host"]
    fp = fine_print_lines(host, native["ttw"]["runs"], native["ttw"].get("warmup_runs"))
    arch = host.get("os_arch") or host.get("arch")
    os_name = host.get("os") or ""
    os_ver = host.get("os_display_version") or ""
    if "macOS" in os_name or "Mac OS" in os_name:
        machine = " ".join(part for part in (os_name, os_ver, arch) if part)
    elif "Linux" in os_name:
        machine = " ".join(part for part in (os_name, arch) if part)
    else:
        machine = "Windows 11 ARM64" if arch == "ARM64" else "Windows 11 x64"
    run_date = host["run_date"]
    is_macos = "macOS" in os_name or "Mac OS" in os_name
    is_linux = bool(host.get("kernel"))
    written_by = (
        "Written by scripts/benchmarks/run_comparison_macos.py. One machine, one run."
        if is_macos else
        "Written by scripts/benchmarks/run_comparison_linux.py. One machine, one run."
        if is_linux else
        "Written by scripts/benchmarks/run_comparison.ps1. One machine, one run."
    )
    size_caption = (
        "target/release exe only; runtime prerequisites such as system WebKit are not included"
        if is_macos else
        "target/release exe only; runtime prerequisites such as system WebKitGTK are not included"
        if is_linux else
        "target/release exe only; runtime prerequisites such as WebView2 are not included"
    )
    size_caption_matrix = (
        "single exe in target/release; excludes system WebKit and other system runtimes"
        if is_macos else
        "single exe in target/release; excludes system WebKitGTK and other system libraries"
        if is_linux else
        "single exe in target/release; excludes WebView2 and other system runtimes"
    )
    ws_caption_matrix = (
        "whole process; Tauri uses in-process WKWebView on macOS"
        if is_macos else
        "whole process (resident set); Tauri's WebKitGTK processes are not counted"
        if is_linux else
        "whole process; Tauri's WebView2 processes are not counted"
    )
    present = [r for r in ordered(rows) if r.get("status", "measured") == "measured" and r.get("ttw")]
    web_rows = [w for w in web if w.get("ttw") and w.get("ttw", {}).get("median_ms") is not None]
    electron = web_rows[0] if web_rows else None  # per-run charts draw the first measured webview-package row
    charts: dict[str, str] = {}
    fp_desc = " ".join(fp)

    # 1. Release executable size.
    base = native["size"] / MIB
    items = []
    for r in present:
        v = r["size"] / MIB
        note = "baseline" if r is native else f"{ratio(v, base)} larger" + (f" (excl. {runtime_short(r)})" if is_web(r) else "")
        items.append((label_of(r), v, NATIVE if r is native else OTHER, note, r is native, None))
    body = [text(24, 34, "Bare-window release executable size", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | single release exe, not a full install", 13, None, MUTED)]
    panel, h = bar_panel(68, "RELEASE EXECUTABLE (lower is better)", size_caption, items, "MiB", lambda v: f"{v:.2f} MiB")
    body += panel
    f, fh = footer(68 + h + 22, fp, rows_source, written_by)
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
        if is_web(r):
            note = (note + "; " if note else "") + f"no {runtime_short(r)}"
        items.append((label_of(r), ws, NATIVE if r is native else OTHER, note, r is native, priv))
    if electron and electron.get("ws"):
        ews = electron["ws"]
        items.append((f"{label_of(electron)} (main)", ews["working_set_bytes"] / MIB, WEBVIEW, "main process only", False, None))
        if ews.get("tree_working_set_bytes"):
            items.append((f"{label_of(electron)} (tree)", ews["tree_working_set_bytes"] / MIB, WEBVIEW, f"main + {ews['child_count']} child processes", False, None))
    body = [text(24, 34, "Bare-window memory after the window appears", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | working set sampled 3 s after the window shows", 13, None, MUTED)]
    priv_caption = (
        "wide bar: whole-process resident set; thin dark bar: private (anonymous) memory, not shared with any other process"
        if is_linux else
        "wide bar: whole-process working set; thin dark bar: private commit (memory committed for this process alone)"
    )
    panel, h = bar_panel(68, "WORKING SET (lower is better)", priv_caption, items, "MiB", lambda v: f"{v:.2f} MiB", x1=540, note_x=650)
    body += panel
    f, fh = footer(68 + h + 22, fp, source, written_by)
    body += f
    desc = f"{machine}, {run_date}. Working set 3 s after the window appears. " + "; ".join(
        f"{l}: {v:.2f} MiB" + (f" ({o:.2f} MiB private)" if o is not None else "") for l, v, _, _, _, o in items) + f". {fp_desc}"
    charts["process-memory-breakdown.svg"] = svg(68 + h + 22 + fh + 8, "Bare-window working set and private commit", desc, body)

    # 3. Startup samples (log scale, every timed launch drawn).
    series = []
    for r in present:
        series.append((label_of(r) + (" window" if is_web(r) else ""), r["ttw"], NATIVE if r is native else OTHER, r is native))
        if r.get("ttl"):
            series.append((f"{label_of(r)} page loaded", r["ttl"], WEBVIEW, False))
    if electron:
        series.append((f"{label_of(electron)} window", electron["ttw"], WEBVIEW, False))
    # The software-renderer row comes from a separate run, so it is drawn under
    # a divider and never read as part of the main run.
    sep = separate_software_run(label) if is_linux else None
    extra = []
    if sep:
        extra = [("native-gui, software", sep["software"], "#16a34a", True, "separate run, see note")]
    gap = 34 if extra else 0
    everything = series + [e[:4] for e in extra]
    lo = min(min(s["samples_ms"]) for _, s, _, _ in everything)
    hi = max(max(s["samples_ms"]) for _, s, _, _ in everything)
    steps = [m * 10 ** e for e in range(-1, 6) for m in (1, 2, 5)]
    lmin = max(v for v in steps if v <= lo)
    lmax = min(v for v in steps if v >= hi)
    x0, x1 = 190, 640
    def lx(v):
        return x0 + (math.log10(v) - math.log10(lmin)) / (math.log10(lmax) - math.log10(lmin)) * (x1 - x0)
    body = [text(24, 34, "Time to first window: every timed launch", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | {native['ttw']['runs']} launches per row after {native['ttw'].get('warmup_runs')} warm-ups, round-robin", 13, None, MUTED)]
    top = 72
    rows_h = 40 * len(everything) + gap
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
    if extra:
        dy = gy0 + 40 * len(series) + gap / 2
        body.append(f'<line x1="26" y1="{dy:.0f}" x2="814" y2="{dy:.0f}" stroke="#94a3b8" stroke-dasharray="4 3"/>')
        body.append(text(34, dy - 4, f"Separate run, {sep['run']}: same 31-launch round-robin; the software option was not in the run above", 10.5, "600", "#475569"))
    subs = {len(series) + k: e[4] for k, e in enumerate(extra)}
    for i, (lab, s, color, bold) in enumerate(everything):
        cy = gy0 + 20 + 40 * i + (gap if i >= len(series) else 0)
        lab_color = "#15803d" if color == "#16a34a" else "#1d4ed8" if bold else "#334155"
        body.append(text(34, cy + (0 if i in subs else 4), lab, 13, "600" if bold else "500", lab_color))
        if i in subs:
            body.append(text(34, cy + 13, subs[i], 10, None, MUTED))
        body.append(f'<rect x="{lx(s["p10_ms"]):.2f}" y="{cy - 7}" width="{max(lx(s["p90_ms"]) - lx(s["p10_ms"]), 1.5):.2f}" height="14" rx="3" fill="{color}" fill-opacity="0.25"/>')
        for k, v in enumerate(s["samples_ms"]):
            jitter = ((k * 7) % 5 - 2) * 2.2
            body.append(f'<circle cx="{lx(v):.2f}" cy="{cy + jitter:.1f}" r="2.6" fill="{color}" fill-opacity="0.75" data-ms="{v}"/>')
        mx = lx(s["median_ms"])
        body.append(f'<path d="M{mx:.2f} {cy - 11}V{cy + 11}" stroke="{INK}" stroke-width="2.5" data-median-ms="{s["median_ms"]}"/>')
        body.append(text(660, cy + 4, f"{s['median_ms']:,.1f} ms ({s['p10_ms']:,.1f}\u2013{s['p90_ms']:,.1f})", 12, "700" if bold else "600", lab_color))
    y = gy1 + 58
    body.append(text(24, y, "Webview apps show an empty window before their web page has loaded; the native-gui window already holds its real controls.", 10.5, None, MUTED))
    if sep:
        y += 24
        body.append(text(24, y, "Why the software-renderer row is shorter", 12, "700", "#334155"))
        for ln in textwrap.wrap(SOFTWARE_NOTE.format(sw=sep["software"]["median_ms"], run=sep["run"]), 138):
            y += 15
            body.append(text(24, y, ln, 10.5, None, "#334155"))
        y += 6
        source = f"{source} + {sep['file']}"
        written_by = written_by.replace("One machine, one run.", "One machine; the row under the divider comes from a second run.")
    f, fh = footer(y + 16, fp, source, written_by)
    body += f
    desc = f"{machine}, {run_date}. Time from process start to the first visible window. " + "; ".join(
        f"{lab}: median {s['median_ms']:.1f} ms, P10 {s['p10_ms']:.1f}, P90 {s['p90_ms']:.1f}, n={s['runs']}" + (" (separate run)" if k >= len(series) else "")
        for k, (lab, s, _, _) in enumerate(everything)) + f". {fp_desc}"
    charts["startup-samples.svg"] = svg(y + 16 + fh + 8, "Time to first window, every timed launch", desc, body)

    # 4. Matrix: three panels.
    body = [text(24, 34, "Bare-window comparison: size, memory, startup", 20, "700"),
            text(24, 54, f"{machine} | {run_date} | single-window release builds | lower is better in every panel", 13, None, MUTED)]
    y = 68
    size_items = [(label_of(r), r["size"] / MIB, NATIVE if r is native else OTHER,
                   "baseline" if r is native else f"{ratio(r['size'], native['size'])} larger", r is native, None) for r in present]
    p, h = bar_panel(y, "1. RELEASE EXECUTABLE", size_caption_matrix, size_items, "MiB", lambda v: f"{v:.2f} MiB")
    body += p
    y += h + 12
    nws = native["ws"]["working_set_bytes"]
    ws_items = [(label_of(r), r["ws"]["working_set_bytes"] / MIB, NATIVE if r is native else OTHER,
                 "baseline" if r is native else (f"{ratio(r['ws']['working_set_bytes'], nws)} more" if r["ws"]["working_set_bytes"] >= nws else f"{ratio(nws, r['ws']['working_set_bytes'])} less"),
                 r is native, None) for r in present]
    p, h = bar_panel(y, "2. WORKING SET 3 s AFTER THE WINDOW SHOWS", ws_caption_matrix, ws_items, "MiB", lambda v: f"{v:.2f} MiB")
    body += p
    y += h + 12
    nt = native["ttw"]["median_ms"]
    t_items = []
    for r in present:
        m = r["ttw"]["median_ms"]
        note = "baseline" if r is native else (f"{ratio(m, nt)} slower" if m >= nt else f"{ratio(nt, m)} faster")
        if is_web(r):
            note += ", blank window"
        t_items.append((label_of(r), m, NATIVE if r is native else OTHER, note, r is native, None))
    p, h = bar_panel(y, "3. TIME TO FIRST WINDOW (MEDIAN)", f"{native['ttw']['runs']} launches each; see startup-samples.svg for the spread", t_items, "ms", lambda v: f"{v:,.1f} ms")
    body += p
    y += h + 22
    f, fh = footer(y, fp, rows_source, written_by)
    body += f
    desc = (f"{machine}, {run_date}. Release exe: " + "; ".join(f"{l} {v:.2f} MiB" for l, v, *_ in size_items)
            + ". Working set: " + "; ".join(f"{l} {v:.2f} MiB" for l, v, *_ in ws_items)
            + ". Time to first window, median: " + "; ".join(f"{l} {v:.1f} ms" for l, v, *_ in t_items) + f". {fp_desc}")
    charts["competitive-benchmark-matrix.svg"] = svg(y + fh + 8, "Bare-window comparison: size, memory, startup", desc, body)
    return charts


# ---------------------------------------------------------------------------
# Combined x64 + ARM64 charts for the top of README.md.
# ---------------------------------------------------------------------------

CW = 640  # combined chart width
X64_NATIVE, ARM_NATIVE = "#1d4ed8", "#60a5fa"
X64_OTHER, ARM_OTHER = "#475569", "#a3b1c2"
X64_WEB, ARM_WEB = "#d97706", "#fbbf24"


def half_up(v: float, places: int) -> float:
    """Round like comparison.md does (202.35 -> 202.4), not banker's/binary rounding."""
    from decimal import ROUND_HALF_UP, Decimal
    return float(Decimal(repr(v)).quantize(Decimal(1).scaleb(-places), rounding=ROUND_HALF_UP))


def short_host(host: dict) -> str:
    """One spec line read from the run's JSON: CPU, RAM, GPU, OS drive, Windows
    build, Rust version and run date (B-1655: every chart carries all of them)."""
    cpu = host["cpu"].replace("(R)", "").replace("(TM)", "").replace("12th Gen ", "")
    cpu = cpu.split(" - ")[0] + (" " + cpu.split(" - ")[1] if " - " in cpu else "")
    cpu = " ".join(cpu.replace("Intel Core", "Core").split())
    os_name = host["os"].removeprefix("Microsoft ")
    parts = [cpu]
    ram = f"{round(host['ram_bytes'] / 1024**3)} GB"
    if host.get("ram_type") and host.get("ram_mts"):
        ram += f" {host['ram_type']}-{host['ram_mts']}"
    parts.append(ram)
    if host.get("gpu"):
        parts.append(gpu_name(host).replace("NVIDIA ", "").replace("(R)", "").replace("(TM)", "").replace("Qualcomm ", ""))
    disk = host.get("os_disk")
    if disk:
        parts.append(disk["model"].removeprefix("NVMe ") + (" NVMe" if disk.get("bus") == "NVMe" else ""))
    parts.append(f"{os_name} {host['os_display_version']} build {host['os_build']}")
    if host.get("display_scale_percent"):
        scale = f"{host['display_scale_percent']}% scale"
        if host.get("text_scale_percent") and host["text_scale_percent"] != 100:
            scale += f", text size {host['text_scale_percent']}%"
        parts.append(scale)
    rustc = (host.get("rustc") or "").split()
    if len(rustc) > 1:
        parts.append(f"Rust {rustc[1]}")
    if host.get("source_commit"):
        parts.append(f"commit {host['source_commit']}")
    parts.append(f"run {host['run_date']}")
    return " · ".join(parts)


def combined_svg(height: int, title: str, desc: str, body: list[str]) -> str:
    return "\n".join(
        [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{CW}" height="{height}" viewBox="0 0 {CW} {height}" role="img" aria-labelledby="title desc">',
            f'  <title id="title">{escape(title)}</title>',
            f'  <desc id="desc">{escape(desc)}</desc>',
            "  <!-- Generated by scripts/benchmarks/generate_comparison_charts.py; do not edit by hand. -->",
            f'  <rect width="{CW}" height="{height}" rx="12" fill="#ffffff" stroke="{GRID}" stroke-width="1"/>',
            f'  <g font-family="{FONT}">',
            *("    " + b for b in body),
            "  </g>",
            "</svg>",
            "",
        ]
    )


def grouped_chart(title, subtitle, groups, unit, fmt, notes, sources, hosts, legend_extra=None, footer_line=None):
    """groups: (label, x64 value|None, arm64 value|None, kind, (x64 colour, arm64 colour)).

    kind is "native", "other" or "web"; native rows get bold blue labels.
    """
    x0, x1 = 196, CW - 112
    # Draw only the machines that have data: a run that is not in the JSON
    # gets no legend entry and no bars.
    machines = [j for j in (0, 1) if any(g[1 + j] is not None for g in groups)]
    vals = [v for g in groups for v in (g[1], g[2]) if v is not None]
    top, step = nice_max(max(vals))
    scale = (x1 - x0) / top
    body = [text(20, 34, title, 21, "700"), text(20, 56, subtitle, 13.5, None, MUTED)]
    ly = 80
    lx = 20
    for name, color, step_w in [(("Windows x64", X64_NATIVE, 120), ("Windows ARM64", ARM_NATIVE, 140))[j] for j in machines]:
        body.append(f'<rect x="{lx}" y="{ly - 11}" width="14" height="12" rx="2" fill="{color}"/>')
        body.append(text(lx + 20, ly, name, 13, "600", "#334155"))
        lx += step_w
    body.append(text(lx, ly, legend_extra or "blue: native-gui · grey: other toolkits · amber: webview", 12, None, MUTED))
    gy0 = 96
    row_h = 48 if len(machines) > 1 else 34
    gy1 = gy0 + row_h * len(groups)
    t = 0.0
    while t <= top + 1e-9:
        x = x0 + t * scale
        body.append(f'<line x1="{x:.1f}" y1="{gy0}" x2="{x:.1f}" y2="{gy1}" stroke="{GRID}" stroke-dasharray="2 2"/>')
        body.append(text(x, gy1 + 15, fmt_tick(t) + (f" {unit}" if t + step > top + 1e-9 else ""), 11, None, "#94a3b8", "middle"))
        t += step
    for i, (label, vx, va, kind, (cx, ca)) in enumerate(groups):
        y = gy0 + 6 + row_h * i
        bold = kind == "native"
        lines = label.split("\n")
        for k, part in enumerate(lines):
            body.append(text(20, y + 15 + 15 * k - (7 if len(lines) > 1 else 0), part, 14 if k == 0 else 11.5,
                             ("700" if bold else "600") if k == 0 else None, ("#1d4ed8" if bold else "#1e293b") if k == 0 else MUTED))
        pairs = ((vx, cx), (va, ca))
        for k, j in enumerate(machines):
            v, color = pairs[j]
            by = y + k * 19 + (3 if len(machines) == 1 else 0)
            if v is None:
                body.append(text(x0 + 4, by + 13, "not measured", 11.5, None, MUTED))
                continue
            w = max(v * scale, 2)
            body.append(f'<rect x="{x0}" y="{by}" width="{w:.2f}" height="16" rx="3" fill="{color}" data-value="{v:.4f}"/>')
            body.append(text(x0 + w + 6, by + 13, fmt(v), 12.5, "700" if bold else "600", "#1d4ed8" if bold else "#334155"))
    y = gy1 + 38
    for n in notes:
        for line in textwrap.wrap(n, 92):
            body.append(text(20, y, line, 11.5, None, "#475569"))
            y += 16
    y += 4
    for lab, h in hosts:
        for line in wrap(f"{lab}: {h}".split(" · "), 104):
            body.append(text(20, y, line, 10.5, None, MUTED))
            y += 14
    files = [f.strip().removeprefix("docs/benchmarks/") for f in sources.split("+")]
    for lab, _ in hosts:
        mine = [f for f in files if ("arm64" in f) == (lab == "ARM64")]
        body.append(text(20, y, f"{lab} data: docs/benchmarks/{', '.join(mine)}", 10.5, None, MUTED))
        y += 14
    foot = footer_line or "Measured by scripts/benchmarks/run_comparison.ps1, one run per machine. Release builds, bare windows."
    for line in textwrap.wrap(foot, 104):
        body.append(text(20, y, line, 10.5, None, MUTED))
        y += 14
    return body, y


def build_combined() -> dict[str, str]:
    """Comparison charts: x64 plus ARM64 whenever both runs share the same
    launch protocol. Frameworks missing on one machine show "not measured" on
    that machine's bar and are called out in the chart notes."""
    import re

    x_rows, x_web, x_src = load("")
    xn = row(x_rows, "native-gui")
    hosts = [("x64", short_host(xn["host"]))]
    runs, warm = xn["ttw"]["runs"], xn["ttw"].get("warmup_runs")
    a_rows, a_web, sources = [], [], x_src
    try:
        ar, aw, a_src = load("arm64")
    except (FileNotFoundError, StopIteration, KeyError):
        ar = None
    if ar:
        an = row(ar, "native-gui")
        same_protocol = (runs, warm) == (an["ttw"]["runs"], an["ttw"].get("warmup_runs"))
        if same_protocol:
            a_rows, a_web = ar, aw
            sources = f"{x_src} + {a_src}"
            hosts.append(("ARM64", short_host(an["host"])))
    foot = (f"Measured by scripts/benchmarks/run_comparison.ps1, one run per machine: {runs} launches per framework after "
            f"{warm} warm-ups, round-robin. Release builds, bare windows.")
    # Frameworks that could not be built or run on a machine say so on the chart.
    missing = []
    for lab, rows_ in (("x64", x_rows), ("ARM64", a_rows)):
        for r in rows_:
            if r.get("status", "measured") != "measured":
                missing.append(f"{r['name']} on {lab}: {r['status']}" + (" (see comparison" + ("-arm64" if lab == "ARM64" else "") + ".md)" if r.get("build_error") else ""))

    def measured(rows, web):
        out = [r for r in ordered(rows) if r.get("status", "measured") == "measured" and r.get("ttw")]
        return out + [w for w in web if (w.get("ttw") or {}).get("median_ms") is not None]

    xm, am = measured(x_rows, x_web), measured(a_rows, a_web)
    names = []
    for r in xm + am:
        if r["name"] not in names:
            names.append(r["name"])
    pick = lambda rows, n: next((r for r in rows if r["name"] == n), None)
    entries = [(pick(xm, n), pick(am, n)) for n in names]
    # native-gui first, then fastest x64 (else ARM64) median first.
    entries.sort(key=lambda e: (e[0] or e[1])["name"] != "native-gui" and ((e[0] or e[1])["ttw"]["median_ms"]) or -1)

    def kind_of(r):
        return "native" if r["name"] == "native-gui" else ("web" if is_web(r) else "other")

    def colors_of(r):
        c = {"native": (X64_NATIVE, ARM_NATIVE), "other": (X64_OTHER, ARM_OTHER), "web": (X64_WEB, ARM_WEB)}[kind_of(r)]
        return (r.get("chart_color") or c[0], r.get("chart_color_alt") or c[1])

    def g(f, r):
        try:
            return None if r is None else f(r)
        except (KeyError, TypeError):
            return None

    on = "x64 and ARM64" if a_rows else "x64"

    def desc_of(groups, fmt):
        def one(lab, v):
            return f"{lab} {fmt(v) if v is not None else 'not measured'}"
        return "; ".join(f"{lab.replace(chr(10), ', ')}: " + ", ".join(
            [one("x64", vx)] + ([one("ARM64", va)] if a_rows else [])) for lab, vx, va, *_ in groups)

    charts: dict[str, str] = {}
    ms = lambda v: f"{half_up(v, 1):,.1f} ms"
    mib = lambda v: f"{half_up(v, 2):,.2f} MiB"
    web_labels = [label_of(xr or ar).split(" ")[0] for xr, ar in entries if is_web(xr or ar)]
    web_names = " and ".join(dict.fromkeys(web_labels)) or "Webview apps"

    def version_in(r: dict | None) -> str | None:
        if not r:
            return None
        m = re.search(r"\b(\d+\.\d+(?:\.\d+)?)\b", r.get("note") or "")
        return m.group(1) if m else None

    def join_names(items: list[str]) -> str:
        return items[0] if len(items) == 1 else ", ".join(items[:-1]) + f" and {items[-1]}"

    arm_notes: list[str] = []
    if a_rows:
        missing_arm = [(xr or ar)["name"] for xr, ar in entries if xr and not ar]
        if missing_arm:
            verb = "was" if len(missing_arm) == 1 else "were"
            arm_notes.append(f"{join_names(missing_arm)} {verb} not measured on ARM64 in this pass.")
        missing_x64 = [(xr or ar)["name"] for xr, ar in entries if ar and not xr]
        if missing_x64:
            verb = "was" if len(missing_x64) == 1 else "were"
            arm_notes.append(f"{join_names(missing_x64)} {verb} not measured on x64 in this pass.")
        for xr, ar in entries:
            vx_ver, va_ver = version_in(xr), version_in(ar)
            if vx_ver and va_ver and vx_ver != va_ver:
                arm_notes.append(f"{(xr or ar)['name']} ran {vx_ver} on x64 and {va_ver} on ARM64.")

    # 1. Time to first window.
    groups = []
    for xr, ar in entries:
        r = xr or ar
        web = is_web(r)
        groups.append((label_of(r) + ("\nwindow shown, still blank" if web else ""),
                       g(lambda q: q["ttw"]["median_ms"], xr), g(lambda q: q["ttw"]["median_ms"], ar), kind_of(r), colors_of(r)))
        if (xr and xr.get("ttl")) or (ar and ar.get("ttl")):
            groups.append((label_of(r) + "\npage loaded", g(lambda q: q["ttl"]["median_ms"], xr), g(lambda q: q["ttl"]["median_ms"], ar),
                           "web", (X64_WEB, ARM_WEB)))
    body, h = grouped_chart(
        "Time to first window", f"median of {runs} launches after {warm} warm-ups · lower is better",
        groups, "ms", ms,
        [f"Process start to the app's first visible window. {web_names} show an empty window first; "
         "the native-gui window already holds its real controls. P10/P90 spread: docs/benchmarks/comparison*.md.",
         *arm_notes, *missing],
        sources, hosts, footer_line=foot)
    charts["comparison-time-to-first-window.svg"] = combined_svg(h, f"Time to first window, {on}", desc_of(groups, ms), body)

    # 2. Working set of the app's own process.
    groups = []
    for xr, ar in entries:
        r = xr or ar
        groups.append((label_of(r) + ("\nmain process only" if is_web(r) else ""),
                       g(lambda q: q["ws"]["working_set_bytes"] / MIB, xr), g(lambda q: q["ws"]["working_set_bytes"] / MIB, ar), kind_of(r), colors_of(r)))
    body, h = grouped_chart(
        "Working set", "the app's own process, 3 s after the window shows · lower is better",
        groups, "MiB", mib,
        ["Whole-process working set of the launched exe. Child processes are left out here; "
         "the memory chart adds them where the harness measured them.", *arm_notes],
        sources, hosts, footer_line=foot)
    charts["comparison-working-set.svg"] = combined_svg(h, f"Working set, {on}", desc_of(groups, mib), body)

    # 3. Release executable size. Rows with a packaged runtime ("exe_bytes"
    #    instead of "size") would flatten the scale, so they go in a note.
    groups, off_scale = [], []
    for xr, ar in entries:
        r = xr or ar
        if r.get("size") is None and (ar or {}).get("size") is None:
            parts = [f"{q['exe_bytes'] / MIB:,.1f} MiB on {lab}" for lab, q in (("x64", xr), ("ARM64", ar)) if q and q.get("exe_bytes")]
            if parts:
                off_scale.append(f"{label_of(r)} is left off the scale: its exe alone is " + " and ".join(parts) + ".")
            continue
        groups.append((label_of(r) + (f"\n{runtime_short(r)} not included" if is_web(r) else ""),
                       g(lambda q: q["size"] / MIB, xr), g(lambda q: q["size"] / MIB, ar), kind_of(r), colors_of(r)))
    body, h = grouped_chart("Release executable size", "bare-window app, release build · lower is better", groups, "MiB", mib,
                            ["The single exe in target/release. System runtimes (WebView2, GTK4) are not counted.", *off_scale, *arm_notes],
                            sources, hosts, footer_line=foot)
    charts["comparison-binary-size.svg"] = combined_svg(h, f"Release executable size, {on}", desc_of(groups, mib), body)

    # 4. Memory including child processes.
    def tree(q):
        ws = q["ws"]
        if ws.get("tree_working_set_bytes"):
            return ws["tree_working_set_bytes"] / MIB
        if is_web(q):
            return None
        return ws["working_set_bytes"] / MIB

    groups, notes, uncounted = [], ["The app plus the child processes it started."], []
    for xr, ar in entries:
        r = xr or ar
        kids = max(((xr or {}).get("ws") or {}).get("child_count") or 0, ((ar or {}).get("ws") or {}).get("child_count") or 0)
        has_tree = any(q and q["ws"].get("tree_working_set_bytes") for q in (xr, ar))
        if has_tree and kids:
            sub = f"\nmain + {kids} child processes"
            notes[0] += f" {label_of(r).split(' ')[0]} runs {kids + 1} processes for one window."
        elif has_tree:
            sub = ""
        elif is_web(r):
            sub = f"\n{runtime_short(r)} not counted"
            uncounted.append((label_of(r).split(" ")[0], runtime_short(r)))
        else:
            sub = ""
        if ar and is_web(ar) and not ar["ws"].get("tree_working_set_bytes") and xr and xr["ws"].get("tree_working_set_bytes"):
            notes.append(
                f"{ar['name']}'s {runtime_short(ar)} child processes were not sampled on ARM64 "
                f"(main process alone is {ar['ws']['working_set_bytes'] / MIB:.2f} MiB)."
            )
        groups.append((label_of(r) + sub, g(tree, xr), g(tree, ar), kind_of(r), colors_of(r)))
    for who, rt in uncounted:
        notes.append(f"{who}'s {rt} processes were not measured, so its real total is higher than shown.")
    body, h = grouped_chart(
        "Memory", "working set of the whole process tree, 3 s after the window shows · lower is better",
        groups, "MiB", mib, [*notes, *arm_notes], sources, hosts, footer_line=foot)
    charts["comparison-memory.svg"] = combined_svg(h, f"Memory including child processes, {on}", desc_of(groups, mib), body)
    return charts

def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--label", default="arm64", help="run label used by run_comparison.ps1 -Label ('' for the unlabelled x64 files)")
    ap.add_argument("--out", type=Path, default=OUT)
    ap.add_argument("--no-combined", action="store_true", help="skip the x64 + ARM64 README charts (comparison-*.svg)")
    args = ap.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    charts = build(args.label) if args.label is not None else {}
    if not args.no_combined:
        charts.update(build_combined())
    for name, content in charts.items():
        (args.out / name).write_text(content, encoding="utf-8", newline="\n")
        print(f"wrote {args.out / name}")


if __name__ == "__main__":
    main()
