#!/usr/bin/env python3
"""Build the data-grid comparison report from the JSON that
scripts/benchmarks/run_grid_comparison.ps1 writes (B-1643, B-1644).

Reads docs/benchmarks/grid-comparison.json (x64) and, when present,
grid-comparison-arm64.json, plus the screenshots in
docs/benchmarks/grid-screens/<x64|arm64>/. Writes:

    docs/benchmarks/data-grid-comparison.md
    docs/visualizations/grid-render-time.svg, grid-memory.svg,
    grid-scroll.svg, grid-latency.svg               (x64 + ARM64 bars)
    docs/benchmarks/grid-screens/side-by-side-<x64|arm64>.png

Every number, including the host fine print, comes from the JSON or the
screenshots; nothing is typed in by hand. "Rows visible" is counted from the
populated screenshot: lines of dark text in the first column, minus the
header line, counting only lines whose full height is on screen.

    python scripts/benchmarks/generate_grid_report.py
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path

import generate_comparison_charts as cc

ROOT = cc.ROOT
BENCH = cc.BENCH
VIS = cc.OUT
SCREENS = BENCH / "grid-screens"
ORDER_HINT = ["native-gui"]  # native-gui first, the rest in JSON order

APPROACH = {
    "native-gui": "DataGrid widget, owner-drawn Win32 control; paints only the rows on screen",
    "Tauri": "plain HTML `<table>`, every row in the DOM, no virtualization",
    "iced": "built-in `table` widget inside a `scrollable`; builds a widget for every cell",
    "Slint": "header row plus `ListView` of row components; ListView only instantiates visible rows",
    "GPUI": "header row plus `uniform_list`; only visible rows are built each frame",
}
DIR = {"native-gui": "native-gui-grid", "Tauri": "tauri-grid", "iced": "iced-grid", "Slint": "slint-grid", "GPUI": "gpui-grid"}


ARM64_NOTE: str | None = None


def load(label: str) -> dict | None:
    p = BENCH / f"grid-comparison{'-' + label if label else ''}.json"
    if not p.exists():
        return None
    d = json.loads(p.read_text(encoding="utf-8-sig"))
    for c in d["cells"]:
        c["rows"] = int(c["rows"])
    d["_file"] = p.name
    d["_label"] = label or "x64"
    return d


def names(*runs) -> list[str]:
    out = []
    for run in runs:
        if run:
            for f in run["frameworks"]:
                if f["name"] not in out:
                    out.append(f["name"])
    return [n for n in ORDER_HINT if n in out] + [n for n in out if n not in ORDER_HINT]


def cell(run, name, rows):
    if not run:
        return None
    return next((c for c in run["cells"] if c["framework"] == name and c["rows"] == rows), None)


def fw(run, name):
    return next((f for f in run["frameworks"] if f["name"] == name), None) if run else None


def text_lines(png: Path) -> int | None:
    lines = text_line_spans(png)
    return None if lines is None else len(lines)


def row_pitch(label: str, name: str, rows: int) -> int | None:
    """Median distance in pixels between the tops of neighbouring text lines."""
    lines = text_line_spans(SCREENS / label / f"{DIR.get(name, name)}-{rows}-populated.png")
    if not lines or len(lines) < 3:
        return None
    d = sorted(b[0] - a[0] for a, b in zip(lines[1:], lines[2:]))  # skip the header
    return d[len(d) // 2]


def text_line_spans(png: Path) -> list[tuple[int, int]] | None:
    """Lines of dark text in the first column (x 4..110 of the client)."""
    try:
        from PIL import Image
    except ImportError:
        return None
    if not png.exists():
        return None
    im = Image.open(png).convert("L")
    w, h = im.size
    px = im.load()
    x0, x1 = 4, min(110, w)
    ink = [any(px[x, y] < 160 for x in range(x0, x1)) for y in range(h)]
    runs, y = [], 0
    while y < h:
        if ink[y]:
            s = y
            while y < h and ink[y]:
                y += 1
            runs.append((s, y))
        y += 1
    # Merge runs split by a 1 px gap (glyphs like ':' or 'i').
    merged = []
    for s, e in runs:
        if merged and s - merged[-1][1] <= 1:
            merged[-1] = (merged[-1][0], e)
        else:
            merged.append((s, e))
    # Keep text-sized runs only; a line touching the bottom edge is clipped.
    return [(s, e) for s, e in merged if 5 <= e - s <= 48 and e < h - 1]


def rows_visible(label: str, name: str, rows: int) -> int | None:
    n = text_lines(SCREENS / label / f"{DIR.get(name, name)}-{rows}-populated.png")
    return None if n is None else max(n - 1, 0)


def fmt_sum(s, unit="", digits=1):
    if not s or s.get("median") is None:
        return "not-run"
    f = f"{{:,.{digits}f}}"
    return f"{f.format(s['median'])}{unit} ({f.format(s['p10'])}–{f.format(s['p90'])})"


def stalls(run, rows) -> dict[str, list[float]]:
    """Scroll runs that stopped early because the app froze, not because it
    reached the last row. A run stops after 1 s without a screen change. The
    pace comes from the same app at a smaller row count, where it did reach the
    end: an app that needs t seconds for n rows should need about t * rows / n
    seconds here. Runs that stopped before half of that are freezes.
    Returns name -> seconds of scrolling before each such stop."""
    cap = run["protocol"].get("scroll_cap_ms", 12000)
    out = {}
    for c in run["cells"]:
        if c["rows"] != rows or not c.get("scroll_runs"):
            continue
        early = [r["active_ms"] for r in c["scroll_runs"] if r["reached_end"] and r["active_ms"] < cap * 0.9]
        if not early:
            continue
        smaller = [s for s in run["cells"] if s["framework"] == c["framework"] and s["rows"] < rows and s.get("scroll_runs")
                   and all(r["reached_end"] for r in s["scroll_runs"])]
        if not smaller:
            continue
        s0 = max(smaller, key=lambda s: s["rows"])
        t = sorted(r["active_ms"] for r in s0["scroll_runs"])[len(s0["scroll_runs"]) // 2]
        expected = min(t * rows / s0["rows"], cap)
        frozen = [ms / 1000 for ms in early if ms < expected * 0.5]
        if frozen:
            out[c["framework"]] = frozen
    return out


def stall_text(name, rows, secs, total) -> str:
    lo, hi = min(secs), max(secs)
    span = f"{lo:.1f} s" if round(lo, 1) == round(hi, 1) else f"{lo:.1f}–{hi:.1f} s"
    return (f"{name} at {rows:,} rows stopped repainting for over 1 s after {span} of scrolling in "
            f"{len(secs)} of {total} runs, long before it could reach the last row; its FPS only counts the moments it moved")


def scrolled(c) -> str:
    runs = c.get("scroll_runs") or []
    if not runs:
        return "not-run"
    secs = sorted(r["active_ms"] / 1000 for r in runs)
    return f"{secs[len(secs) // 2]:.1f} s" if secs[0] == secs[-1] or round(secs[0], 1) == round(secs[-1], 1) else f"{secs[0]:.1f}–{secs[-1]:.1f} s"


def host_lines(run) -> list[str]:
    p = run["protocol"]
    return [
        cc.short_host(run["host"]),
        f"{p['launch_runs']} launches per app and row count after {p['warmup_runs']} warm-ups, round-robin; "
        f"{p['sessions']} interaction sessions after {p['warmup_sessions']} warm-up, {p['trials_per_session']} clicks and "
        f"{p['trials_per_session']} F2 presses per session; display {p['refresh_hz']:g} Hz. Release builds.",
    ]


def markdown(runs: list[dict]) -> str:
    rows_tiers = sorted({c["rows"] for r in runs for c in r["cells"]})
    all_names = names(*runs)
    out = [
        "# Data-grid comparison",
        "",
        "<!-- Generated by scripts/benchmarks/generate_grid_report.py from the JSON next to this file; do not edit by hand. -->",
        "",
        "Five apps show the same 8-column dataset (ID, Name, City, Department, Joined, Score, Active, Balance;",
        "built by `scripts/benchmarks/apps/grid_dataset.rs` and a JS copy for Tauri) in a 1000×640 window with",
        "24 px rows, 120 px columns and 12 px Segoe UI. Each app puts the row count and a digest of the data",
        "in its title once the grid is built, and the harness checks the digest.",
        "",
        "| Framework | How the grid is built |",
        "| --- | --- |",
    ]
    for n in all_names:
        out.append(f"| {n} | {APPROACH.get(n, (fw(runs[0], n) or {}).get('note', ''))} |")
    out += [
        "",
        "## How each number is measured",
        "",
        "All measurements come from outside the app, the same way for all five (`scripts/benchmarks/GridBench.cs`):",
        "",
        "- **Render**: process start until the grid is on screen. The harness reads the screen about every 1 ms and",
        "  waits until two bands of the window (the first rows and rows further down) both show dark text on a light",
        "  background, and checks the pixels belong to the app's window. Also recorded: time to the first visible window.",
        "- **Memory**: working set 3 s after the grid is on screen, for the app's own process and for its whole process",
        "  tree (Tauri's WebView2 processes are children of the app, so they are counted in the tree).",
        "- **Click**: an injected left click on a row; time until a strip across that row changes on screen.",
        "- **F2 edit**: click a row, then an injected F2; time until the strip changes (the editor opens). Escape closes it.",
        "- **Scroll**: a mouse-wheel notch every 8 ms over the grid. Every screen change of the grid area is a frame.",
        "  FPS is frames per second while it moved. A jank frame is a gap longer than 1.5 display refreshes.",
        "  How far one wheel notch scrolls is each framework's own default, so FPS is the fair comparison, not distance.",
        "- **Rows visible**: data rows whose text is on screen in the populated screenshot, counted from lines of text in the first column.",
        "",
        "Medians, with P10–P90 in brackets. Screen-reading limits the timing resolution to roughly 1–2 ms,",
        "and a frame counted by screen reading can't be faster than the display refresh.",
        "",
    ]
    for run in runs:
        lab = "x64 (CyberRTX)" if run["_label"] == "x64" else "ARM64 (YogaCL)"
        out += [f"## {lab}", "", f"<sub>{' · '.join(host_lines(run))} Data: [{run['_file']}]({run['_file']}).</sub>", ""]
        for rows in rows_tiers:
            out += [
                f"### {rows:,} rows",
                "",
                "| Framework | Render (ms) | First window (ms) | Memory, main (MiB) | Memory, tree (MiB) | Click (ms) | F2 edit (ms) | Scroll FPS | Jank frames | Scrolled for | Rows visible | Row height (px) | Misses |",
                "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
            ]
            for n in all_names:
                f = fw(run, n)
                c = cell(run, n, rows)
                if not f or f.get("status") != "measured" or not c:
                    why = (f or {}).get("status", "not in this run")
                    out.append(f"| {n} | {why} | | | | | | | | | | | |")
                    continue
                jank = f"{c['scroll_jank_frames']} of {c['scroll_frames']}" if c.get("scroll_frames") else "not-run"
                rv = rows_visible(run["_label"], n, rows)
                pitch = row_pitch(run["_label"], n, rows)
                digest = "" if c.get("dataset_digest_ok") else " (digest mismatch)"
                out.append(
                    f"| {n}{digest} | {fmt_sum(c.get('ready_ms'))} | {fmt_sum(c.get('window_ms'))} | {fmt_sum(c.get('memory_main_mib'))} | "
                    f"{fmt_sum(c.get('memory_tree_mib'))} | {fmt_sum(c.get('click_ms'))} | {fmt_sum(c.get('edit_ms'))} | "
                    f"{fmt_sum(c.get('scroll_fps'))} | {jank} | {scrolled(c)} | {rv if rv is not None else 'not-run'} | {pitch if pitch is not None else 'not-run'} | {c.get('misses', 0)} |"
                )
            out.append("")
            for n, secs in stalls(run, rows).items():
                out += [f"**{stall_text(n, rows, secs, len(cell(run, n, rows)['scroll_runs']))}.**", ""]
        fails = [f for f in run["frameworks"] if f.get("status") != "measured"]
        for f in fails:
            out += [f"**{f['name']} not run on {lab}: {f['status']}.**", ""]
            if f.get("build_error"):
                out += ["```", f["build_error"].strip(), "```", ""]
        sizes = [f"{f['name']} {f['exe_bytes'] / cc.MIB:,.2f} MiB" for f in run["frameworks"] if f.get("exe_bytes")]
        if sizes:
            out += ["Release exe size of the grid apps: " + ", ".join(sizes) + ".", ""]
    if ARM64_NOTE:
        out += ["## ARM64 (YogaCL)", "", f"{ARM64_NOTE[0].upper()}{ARM64_NOTE[1:]}", ""]
    out += [
        "## Limits",
        "",
        "- Tauri's table is plain HTML with no virtualization. A web app could add a virtual-scrolling library;",
        "  that would cut its render time and memory at 5,000 rows, but it is extra code the other apps don't need.",
        "- native-gui selects a single cell (its DataGrid is cell-based); the others highlight a whole row.",
        "- The iced table header scrolls with the rows; the other headers stay put.",
        "- GPUI's core crate has no text input, so its F2 editor is a small hand-written one.",
        "- One wheel notch moves native-gui by one row; other frameworks move further per notch. At 500 rows every",
        "  app reaches the last row before the 12 s cap, so \"Scrolled for\" there is the time to reach the end.",
        "- A scroll run stops after the screen hasn't changed for 1 s: either the last row is on screen or the app froze.",
        "  A stop well before the time the same app needed per row at 500 rows is reported as a freeze.",
        "- Every app asks for 24 px rows. \"Row height\" is what the screenshot shows: the distance between lines of",
        "  text. Tauri's table uses collapsed borders, so its rows came out 1 px shorter and more of them fit; that is",
        "  a mismatch in the Tauri app, not something the web engine needs. iced adds its own cell padding.",
        "- Click and F2 trials aim at fixed points in the window. Where rows are tall enough that a point lands on the",
        "  row selected by the previous trial, nothing changes on screen; that trial counts as a miss and is left out.",
        "- Windows \"Text size\" (Settings > Accessibility) above 100% enlarges WebView2 text on top of the display",
        "  scale, so on such a machine the Tauri rows grow and fewer fit. The native apps ignore that setting here.",
        "",
        "Re-run with `powershell -File scripts/benchmarks/run_grid_comparison.ps1` (add `-Label arm64` on ARM64),",
        "then `python scripts/benchmarks/generate_grid_report.py`.",
        "",
    ]
    return "\n".join(out)


def charts(x, a) -> dict[str, str]:
    runs = [r for r in (x, a) if r]
    hosts = [("x64" if r["_label"] == "x64" else "ARM64", cc.short_host(r["host"])) for r in runs]
    sources = " + ".join(f"docs/benchmarks/{r['_file']}" for r in runs)
    p = runs[0]["protocol"]
    foot = (f"Measured by scripts/benchmarks/run_grid_comparison.ps1: {p['launch_runs']} launches after {p['warmup_runs']} warm-ups, "
            f"round-robin; {p['sessions']} sessions × {p['trials_per_session']} trials. Release builds.")
    tiers = sorted({c["rows"] for r in runs for c in r["cells"]})
    order = names(x, a)
    missing = [f"ARM64 (YogaCL): {ARM64_NOTE}"] if ARM64_NOTE else []
    for r in runs:
        lab = "x64" if r["_label"] == "x64" else "ARM64"
        for f in r["frameworks"]:
            if f.get("status") != "measured":
                missing.append(f"{f['name']} on {lab}: {f['status']} (details in docs/benchmarks/data-grid-comparison.md).")

    def kind(n):
        return "native" if n == "native-gui" else ("web" if n == "Tauri" else "other")

    def colors(n):
        return {"native": (cc.X64_NATIVE, cc.ARM_NATIVE), "other": (cc.X64_OTHER, cc.ARM_OTHER), "web": (cc.X64_WEB, cc.ARM_WEB)}[kind(n)]

    def med(run, n, rows, key):
        c = cell(run, n, rows)
        f = fw(run, n)
        if not c or not f or f.get("status") != "measured" or not c.get(key):
            return None
        return c[key]["median"]

    def groups_for(key, sub=lambda n: ""):
        g = []
        for rows in tiers:
            for n in order:
                vx, va = med(x, n, rows, key), med(a, n, rows, key)
                if vx is None and va is None and not any(fw(r, n) for r in runs):
                    continue
                g.append((f"{n}\n{rows:,} rows{sub(n)}", vx, va, kind(n), colors(n)))
        return g

    ms = lambda v: f"{cc.half_up(v, 1):,.1f} ms"
    mib = lambda v: f"{cc.half_up(v, 1):,.1f} MiB"
    fps = lambda v: f"{cc.half_up(v, 1):,.1f} fps"
    out = {}
    specs = [
        ("grid-render-time.svg", "Grid render time", "process start until the populated grid is on screen · median · lower is better",
         groups_for("ready_ms"), "ms", ms, ["Read from the screen every ~1 ms; ready once text shows in two bands of the grid."]),
        ("grid-memory.svg", "Grid memory", "working set of the whole process tree, 3 s after the grid shows · median · lower is better",
         groups_for("memory_tree_mib", lambda n: " · incl. WebView2" if n == "Tauri" else ""), "MiB", mib,
         ["The app plus every child process it started (WebView2 for Tauri)."]),
        ("grid-scroll.svg", "Scroll frame rate", "screen changes per second while wheel-scrolling · median · higher is better",
         groups_for("scroll_fps"), "fps", fps, ["Capped by the display refresh. Jank counts are in docs/benchmarks/data-grid-comparison.md."]),
        ("grid-latency.svg", "F2 to editor on screen", "injected F2 until the cell editor shows · median · lower is better",
         groups_for("edit_ms"), "ms", ms, ["Click-to-select latency is in docs/benchmarks/data-grid-comparison.md."]),
    ]
    for r in runs:
        lab = "x64" if r["_label"] == "x64" else "ARM64"
        for rows in tiers:
            for n, secs in stalls(r, rows).items():
                specs[2][6].append(f"{lab}: " + stall_text(n, rows, secs, len(cell(r, n, rows)["scroll_runs"])) + ".")
    for name, title, subtitle, groups, unit, fmt, notes in specs:
        if not any(v is not None for g in groups for v in (g[1], g[2])):
            continue
        body, h = cc.grouped_chart(title, subtitle, groups, unit, fmt, notes + missing, sources, hosts, footer_line=foot)
        desc = "; ".join(f"{g[0].replace(chr(10), ', ')}: x64 {fmt(g[1]) if g[1] is not None else 'not measured'}, "
                         f"ARM64 {fmt(g[2]) if g[2] is not None else 'not measured'}" for g in groups)
        out[name] = cc.combined_svg(h, title, desc, body).replace("generate_comparison_charts.py", "generate_grid_report.py")
    return out


def side_by_side(run, rows=500) -> Path | None:
    """Put the populated screenshots next to each other with a label above each.
    The screenshots themselves are pasted unchanged."""
    try:
        from PIL import Image, ImageDraw, ImageFont
    except ImportError:
        return None
    lab = run["_label"]
    shots = []
    for n in names(run):
        p = SCREENS / lab / f"{DIR.get(n, n)}-{rows}-populated.png"
        if p.exists():
            shots.append((n, Image.open(p).convert("RGB")))
    if not shots:
        return None
    cols = 3 if len(shots) > 3 else len(shots)
    cw = max(im.width for _, im in shots)
    ch = max(im.height for _, im in shots)
    pad, top = 16, 44
    nrows = (len(shots) + cols - 1) // cols
    W = cols * cw + (cols + 1) * pad
    H = nrows * (ch + top) + (nrows + 1) * pad
    canvas = Image.new("RGB", (W, H), (241, 245, 249))
    d = ImageDraw.Draw(canvas)
    try:
        font = ImageFont.truetype("DejaVuSans-Bold.ttf", 24)
    except OSError:
        font = ImageFont.load_default()
    for i, (n, im) in enumerate(shots):
        cx = pad + (i % cols) * (cw + pad)
        cy = pad + (i // cols) * (ch + top + pad)
        rv = rows_visible(lab, n, rows)
        d.text((cx, cy + 8), f"{n}  ·  {rows} rows" + (f"  ·  {rv} rows visible" if rv is not None else ""),
               fill=(29, 78, 216) if n == "native-gui" else (30, 41, 59), font=font)
        canvas.paste(im, (cx, cy + top))
    out = SCREENS / f"side-by-side-{lab}.png"
    canvas.save(out, optimize=True)
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--no-images", action="store_true")
    ap.add_argument("--arm64-note", default=None, help="leave ARM64 out and print this reason instead")
    args = ap.parse_args()
    global ARM64_NOTE
    ARM64_NOTE = args.arm64_note
    x, a = load(""), (None if args.arm64_note else load("arm64"))
    runs = [r for r in (x, a) if r]
    if not runs:
        raise SystemExit("no grid-comparison*.json found in docs/benchmarks")
    md = BENCH / "data-grid-comparison.md"
    md.write_text(markdown(runs), encoding="utf-8", newline="\n")
    print(f"wrote {md}")
    for name, svg in charts(x, a).items():
        (VIS / name).write_text(svg, encoding="utf-8", newline="\n")
        print(f"wrote {VIS / name}")
    if not args.no_images:
        for r in runs:
            p = side_by_side(r)
            if p:
                print(f"wrote {p}")


if __name__ == "__main__":
    main()
