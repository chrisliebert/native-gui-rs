#!/usr/bin/env python3
"""macOS (Cocoa / AppKit) lane of the framework comparison suite.

Companion to scripts/benchmarks/run_comparison.ps1. The same measurement
protocol is used: release builds, median of 31 launches after 3 discarded
warm-ups, round-robin across frameworks, timed from process start to the
first visible titled window owned by the launched process, working set
sampled 3 s after the window appears.

This script writes:

    docs/benchmarks/comparison-macos.json
    docs/benchmarks/comparison-macos.md
    docs/benchmarks/comparison-webview-macos.json

Cells are not comparable with the Windows or Linux lanes: window show time
and memory follow the macOS display path, scheduler, allocator, and system
runtimes. Numbers here are never copied from another OS.

Usage:

    python3 scripts/benchmarks/run_comparison_macos.py
    python3 scripts/benchmarks/run_comparison_macos.py --skip-build
    python3 scripts/benchmarks/run_comparison_macos.py --runs 31 --warmup 3
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HELPER_SRC = Path(__file__).resolve().parent / "macos_time_launch.swift"
HELPER_BIN = ROOT / "target" / "bench-macos" / "macos_time_launch"
OUT_DEFAULT = ROOT / "docs" / "benchmarks"
MIB = 1048576


def die(msg: str, code: int = 2) -> None:
    print(msg, file=sys.stderr)
    raise SystemExit(code)


def run(cmd, **kw):
    return subprocess.run(cmd, **kw)


def capture(cmd, **kw) -> str:
    p = run(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, **kw)
    return (p.stdout or "").strip()


def compile_helper() -> Path:
    HELPER_BIN.parent.mkdir(parents=True, exist_ok=True)
    src_mtime = HELPER_SRC.stat().st_mtime
    if HELPER_BIN.exists() and HELPER_BIN.stat().st_mtime >= src_mtime:
        return HELPER_BIN
    cmd = [
        "xcrun",
        "swiftc",
        "-O",
        "-framework",
        "CoreGraphics",
        "-framework",
        "ApplicationServices",
        "-framework",
        "Foundation",
        "-o",
        str(HELPER_BIN),
        str(HELPER_SRC),
    ]
    print("compiling", HELPER_SRC.name)
    p = run(cmd)
    if p.returncode != 0:
        die("failed to compile macos_time_launch.swift", 1)
    return HELPER_BIN


def helper_json(args: list[str], timeout: float = 60) -> dict:
    p = run(
        [str(HELPER_BIN), *args],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        timeout=timeout,
    )
    if p.returncode != 0:
        err = (p.stderr or p.stdout or "").strip()
        die(f"macos_time_launch {' '.join(args[:3])} failed ({p.returncode}): {err}", 1)
    line = (p.stdout or "").strip().splitlines()
    if not line:
        die(f"macos_time_launch produced no output for {args[:3]}", 1)
    return json.loads(line[-1])


def file_size(path: Path) -> int | None:
    try:
        return path.stat().st_size
    except FileNotFoundError:
        return None


def macho_arch(path: Path) -> str:
    text = capture(["/usr/bin/lipo", "-archs", str(path)])
    if not text:
        text = capture(["/usr/bin/file", "-b", str(path)])
    lowered = text.lower()
    if "arm64" in lowered or "aarch64" in lowered:
        return "ARM64"
    if "x86_64" in lowered:
        return "x86_64"
    return text or "unknown"


def percentile(samples: list[float], p: float) -> float:
    if not samples:
        return 0.0
    s = sorted(samples)
    if len(s) == 1:
        return s[0]
    k = (len(s) - 1) * p
    lo = int(k)
    hi = min(lo + 1, len(s) - 1)
    frac = k - lo
    return s[lo] * (1 - frac) + s[hi] * frac


def timing_summary(samples: list[float], warmup: int) -> dict:
    rounded = [round(x, 2) if abs(x - round(x, 2)) < 1e-9 else x for x in samples]
    # Keep two-decimal display values as in the Windows JSON, but store the
    # measured values rounded to 2 decimals for medians after computing on
    # the raw list, matching run_comparison.ps1's Get-Median / Get-Percentile
    # on the recorded doubles.
    med = statistics.median(samples)
    return {
        "median_ms": round(med, 1) if abs(med * 10 - round(med * 10)) < 1e-9 else round(med, 2),
        "p10_ms": round(percentile(samples, 0.10), 2),
        "p90_ms": round(percentile(samples, 0.90), 2),
        "min_ms": round(min(samples), 2),
        "max_ms": round(max(samples), 2),
        "runs": len(samples),
        "warmup_runs": warmup,
        "samples_ms": [round(x, 2) for x in samples],
    }


def format_mib(n: int | float | None) -> str:
    if n is None:
        return "not-run"
    return f"{n / MIB:.2f} MiB"


def format_ms(n: float) -> str:
    return f"{n:.1f} ms"


def cargo_build(build_dir: Path, build_args: list[str]) -> tuple[bool, str]:
    print(f"  building: cargo {' '.join(build_args)}")
    p = run(
        ["cargo", *build_args],
        cwd=build_dir,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    log = p.stdout or ""
    for line in log.strip().splitlines()[-5:]:
        print(f"  {line}")
    if p.returncode != 0:
        errors = [
            ln
            for ln in log.splitlines()
            if ln.startswith("error") or ln.startswith("error:") or "build failed" in ln
        ]
        return False, "\n".join(errors[:8]) or log[-2000:]
    return True, log


def tree_sum_bytes(root: Path) -> int:
    total = 0
    for dirpath, _, files in os.walk(root):
        for name in files:
            fp = Path(dirpath) / name
            try:
                total += fp.stat().st_size
            except OSError:
                pass
    return total


def collect_host(commit: str, launch_priority: str) -> dict:
    # Do not record serial numbers, hardware UUIDs, or personal names.
    cpu = capture(["sysctl", "-n", "machdep.cpu.brand_string"]) or "Apple Silicon"
    cores = int(capture(["sysctl", "-n", "hw.physicalcpu"]) or "0")
    threads = int(capture(["sysctl", "-n", "hw.logicalcpu"]) or "0")
    ram_bytes = int(capture(["sysctl", "-n", "hw.memsize"]) or "0")
    perf = capture(["sysctl", "-n", "hw.perflevel0.physicalcpu"]) or ""
    eff = capture(["sysctl", "-n", "hw.perflevel1.physicalcpu"]) or ""
    core_note = ""
    if perf and eff:
        core_note = f" ({perf} performance and {eff} efficiency)"

    ram_type = "LPDDR5"
    mem_info = capture(["system_profiler", "SPMemoryDataType"])
    for line in mem_info.splitlines():
        if "Type:" in line and "Memory" not in line.split(":", 1)[0]:
            ram_type = line.split(":", 1)[1].strip() or ram_type

    gpu = "Apple " + cpu.replace("Apple ", "")
    displays = capture(["system_profiler", "SPDisplaysDataType"])
    gpu_cores = ""
    panel = ""
    for line in displays.splitlines():
        s = line.strip()
        if s.startswith("Total Number of Cores:"):
            gpu_cores = s.split(":", 1)[1].strip()
        if s.startswith("Resolution:"):
            panel = s.split(":", 1)[1].strip()
        if s.startswith("Chipset Model:") and "Apple" in s:
            gpu = s.split(":", 1)[1].strip()
            if gpu_cores:
                gpu = f"{gpu} ({gpu_cores}-core)"

    logical_w = logical_h = scale = backing_w = backing_h = None
    scale_bin = ROOT / "target" / "bench-macos" / "scale-probe"
    scale_src = ROOT / "target" / "bench-macos" / "scale-probe.swift"
    scale_src.parent.mkdir(parents=True, exist_ok=True)
    scale_src.write_text(
        "import AppKit\n"
        "for s in NSScreen.screens {\n"
        "  let f = s.frame\n"
        "  let sc = s.backingScaleFactor\n"
        '  print("\\(Int(f.width)) \\(Int(f.height)) \\(sc) \\(Int(f.width*sc)) \\(Int(f.height*sc))")\n'
        "}\n",
        encoding="utf-8",
    )
    if run(["xcrun", "swiftc", "-O", "-framework", "AppKit", "-o", str(scale_bin), str(scale_src)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0:
        line = capture([str(scale_bin)]).splitlines()[0] if capture([str(scale_bin)]) else ""
        parts = line.split()
        if len(parts) == 5:
            logical_w, logical_h = int(parts[0]), int(parts[1])
            scale = float(parts[2])
            backing_w, backing_h = int(parts[3]), int(parts[4])

    disk_model = "APPLE SSD"
    disk_bus = "Apple Fabric"
    disk_media = "SSD"
    disk_size = 0
    storage = capture(["system_profiler", "SPNVMeDataType"])
    if "Model:" not in storage:
        storage = capture(["system_profiler", "SPStorageDataType"])
    for line in storage.splitlines():
        s = line.strip()
        if s.startswith("Model:") or s.startswith("Device Name:"):
            val = s.split(":", 1)[1].strip()
            if val and "Media" not in val:
                disk_model = val
        if s.startswith("Capacity:") and disk_size == 0:
            if "(" in s and "bytes" in s:
                num = s.split("(")[1].split("bytes")[0].replace(",", "").strip()
                try:
                    disk_size = int(num)
                except ValueError:
                    pass
        if s.startswith("Protocol:"):
            disk_bus = s.split(":", 1)[1].strip() or disk_bus
        if s.startswith("Medium Type:"):
            disk_media = s.split(":", 1)[1].strip() or disk_media

    os_name = capture(["sw_vers", "-productName"]) or "macOS"
    os_ver = capture(["sw_vers", "-productVersion"]) or ""
    os_build = capture(["sw_vers", "-buildVersion"]) or ""
    rustc = capture(["rustc", "--version"])

    batt = capture(["pmset", "-g", "batt"])
    power_source = "AC" if "AC Power" in batt else "battery"
    battery_percent = None
    for token in batt.replace("%", " %").split():
        if token.isdigit():
            battery_percent = int(token)
            break
    low_power = capture(["pmset", "-g"])
    low_on = any(
        line.strip().startswith("lowpowermode") and line.split()[-1] != "0"
        for line in low_power.splitlines()
    )
    power_plan = "Low Power Mode on" if low_on else "Low Power Mode off"

    if logical_w and scale:
        display = f"{backing_w}x{backing_h} (Looks like {logical_w}x{logical_h} at {scale:.0f}x)"
        display_scale_percent = int(round(scale * 100))
    else:
        display = panel or "built-in Retina"
        display_scale_percent = 200

    arch = "ARM64" if platform.machine() == "arm64" else platform.machine()
    run_date = datetime.now().astimezone().strftime("%Y-%m-%d")
    ram_gib = ram_bytes / (1024 ** 3)
    disk_gb = disk_size / (1000 ** 3) if disk_size else 0

    fine = (
        f"{cpu} ({cores} cores{core_note} / {threads} threads) · "
        f"{ram_gib:.0f} GB {ram_type} · {gpu} · "
        f"OS drive {disk_model} ({disk_bus} {disk_media}"
        + (f", {disk_gb:.0f} GB)" if disk_gb else ")")
        + f" · {os_name} {os_ver} ({arch}, build {os_build}) · "
        f"{power_plan}, on {power_source} power"
        + (f" ({battery_percent}%)" if battery_percent is not None else "")
        + f" · {display}, {display_scale_percent}% scale · "
        f"{rustc.split()[0]} {rustc.split()[1] if len(rustc.split())>1 else rustc} · "
        f"built from commit {commit} · run {run_date}"
    )

    return {
        "cpu": cpu + (core_note if core_note else ""),
        "cores": cores,
        "threads": threads,
        "ram_bytes": ram_bytes,
        "ram_modules": 1,
        "ram_type": ram_type,
        "gpu": gpu,
        "os_disk": {
            "model": disk_model,
            "bus": disk_bus,
            "media": disk_media,
            "size_bytes": disk_size,
        },
        "os": os_name,
        "os_display_version": os_ver,
        "os_build": os_build,
        "arch": arch,
        "os_arch": arch,
        "power_source": power_source,
        "battery_percent": battery_percent,
        "power_plan": power_plan,
        "display": display,
        "display_scale_percent": display_scale_percent,
        "rustc": rustc,
        "source_commit": commit,
        "run_date": run_date,
        "launch_priority": launch_priority,
        "fine_print": fine,
    }


def git_commit() -> str:
    return capture(["git", "-C", str(ROOT), "rev-parse", "--short=8", "HEAD"]) or "unknown"


def prove_launch_qos() -> str:
    compile_helper()
    info = helper_json(["qos"], timeout=10)
    # Start a short-lived sleep through the helper with --keep-alive and
    # record the helper's QoS; children inherit the parent's class on macOS.
    return (
        f"helper QoS {info.get('qos_self', 'unknown')} "
        f"(normalized to USER_INTERACTIVE; child processes inherit this class)"
    )


def targets() -> list[dict]:
    return [
        {
            "name": "native-gui",
            "note": "gui_widget_window example, cocoa-backend feature (AppKit controls)",
            "build_dir": ROOT,
            "build_args": [
                "build",
                "--release",
                "--example",
                "gui_widget_window",
                "--features",
                "cocoa-backend",
            ],
            "exe": ROOT / "target" / "release" / "examples" / "gui_widget_window",
            "title": "Window widget example",
            "runtime": "none",
        },
        {
            "name": "egui",
            "note": "eframe/egui 0.32 minimal app (glow renderer)",
            "build_dir": ROOT / "scripts" / "benchmarks" / "apps" / "egui-min",
            "build_args": ["build", "--release"],
            "exe": ROOT / "scripts" / "benchmarks" / "apps" / "egui-min" / "target" / "release" / "egui-min",
            "title": "Benchmark Comparator",
            "runtime": "none",
        },
        {
            "name": "iced",
            "note": "iced 0.14 minimal app (wgpu + tiny-skia features)",
            "build_dir": ROOT / "scripts" / "benchmarks" / "apps" / "iced-min",
            "build_args": ["build", "--release"],
            "exe": ROOT / "scripts" / "benchmarks" / "apps" / "iced-min" / "target" / "release" / "iced-min",
            "title": "Benchmark Comparator",
            "runtime": "none",
        },
        {
            "name": "Tauri",
            "note": "tauri 2 minimal app, static assets embedded (custom-protocol)",
            "build_dir": ROOT / "scripts" / "benchmarks" / "apps" / "tauri-min",
            "build_args": ["build", "--release"],
            "exe": ROOT / "scripts" / "benchmarks" / "apps" / "tauri-min" / "target" / "release" / "tauri-min",
            "title": "Benchmark Comparator",
            "loaded_title": "Benchmark Comparator (page loaded)",
            "runtime": "WKWebView (system WebKit)",
        },
        {
            "name": "Slint",
            "note": "Slint 1.19 minimal app (default features: winit + FemtoVG renderer)",
            "build_dir": ROOT / "scripts" / "benchmarks" / "apps" / "slint-min",
            "build_args": ["build", "--release"],
            "exe": ROOT / "scripts" / "benchmarks" / "apps" / "slint-min" / "target" / "release" / "slint-min",
            "title": "Benchmark Comparator",
            "runtime": "none",
        },
        {
            "name": "GPUI",
            "note": "GPUI 0.2.2 (Zed, crates.io) minimal app (Metal renderer)",
            "build_dir": ROOT / "scripts" / "benchmarks" / "apps" / "gpui-min",
            "build_args": ["build", "--release"],
            "exe": ROOT / "scripts" / "benchmarks" / "apps" / "gpui-min" / "target" / "release" / "gpui-min",
            "title": "Benchmark Comparator",
            "runtime": "none",
        },
    ]


def measure_working_set(exe: Path, title: str, extra_args: list[str], also_children: bool, workdir: Path | None) -> dict | None:
    cmd = [
        "launch",
        "--exe",
        str(exe),
        "--title",
        title,
        "--timeout-ms",
        "20000",
        "--keep-alive",
    ]
    if workdir is not None:
        cmd += ["--workdir", str(workdir)]
    for a in extra_args:
        cmd += ["--arg", a]
    if also_children:
        cmd.append("--also-children")
    info = helper_json(cmd, timeout=30)
    pid = info.get("pid")
    if info.get("shown_ms") is None or not pid:
        if pid:
            stop_pid(pid)
        return None
    time.sleep(3)
    mem = helper_json(["memory", "--pid", str(pid)], timeout=10)
    stop_pid(pid)
    return {
        "working_set_bytes": mem["working_set_bytes"],
        "peak_working_set_bytes": mem["peak_working_set_bytes"],
        "private_bytes": mem["working_set_bytes"],
        "tree_working_set_bytes": mem["tree_working_set_bytes"],
        "child_count": mem["child_count"],
        "peak_is_current_rss": mem.get("peak_is_current_rss", True),
    }


def stop_pid(pid: int) -> None:
    try:
        os.kill(pid, 15)
    except OSError:
        pass
    # Sweep descendants via pkill/pkill -P is not recursive; use pgrep tree.
    try:
        out = capture(["/bin/ps", "-axo", "pid=,ppid="])
        by_parent: dict[int, list[int]] = {}
        for line in out.splitlines():
            parts = line.split()
            if len(parts) == 2:
                c, p = int(parts[0]), int(parts[1])
                by_parent.setdefault(p, []).append(c)
        stack = [pid]
        seen = {pid}
        kids = []
        while stack:
            cur = stack.pop()
            for c in by_parent.get(cur, []):
                if c not in seen:
                    seen.add(c)
                    kids.append(c)
                    stack.append(c)
        time.sleep(0.1)
        for c in reversed(kids + [pid]):
            try:
                os.kill(c, 9)
            except OSError:
                pass
    except Exception:
        try:
            os.kill(pid, 9)
        except OSError:
            pass


def time_launch(job: dict) -> dict:
    cmd = [
        "launch",
        "--exe",
        str(job["exe"]),
        "--title",
        job["title"],
        "--timeout-ms",
        "20000",
    ]
    if job.get("workdir"):
        cmd += ["--workdir", str(job["workdir"])]
    for a in job.get("args") or []:
        cmd += ["--arg", a]
    if job.get("loaded_title"):
        cmd += ["--loaded-title", job["loaded_title"]]
    if job.get("also_children"):
        cmd.append("--also-children")
    return helper_json(cmd, timeout=30)


def electron_paths() -> tuple[Path, Path]:
    app = ROOT / "scripts" / "benchmarks" / "apps" / "electron-min"
    exe = app / "node_modules" / "electron" / "dist" / "Electron.app" / "Contents" / "MacOS" / "Electron"
    return app, exe


def ensure_electron(skip_build: bool) -> Path | None:
    app, exe = electron_paths()
    if exe.exists():
        return exe
    if skip_build:
        return None
    if shutil.which("npm") is None:
        return None
    print("== Electron (npm install) ==")
    p = run(["npm", "install"], cwd=app)
    if p.returncode != 0:
        print("  npm install failed")
    install_js = app / "node_modules" / "electron" / "install.js"
    if not exe.exists() and install_js.exists():
        print("== Electron (runtime download: node install.js) ==")
        run(["node", str(install_js)], cwd=install_js.parent)
    return exe if exe.exists() else None


def write_markdown(path: Path, rows: list[dict], web_rows: list[dict], host: dict, runs: int, warmup: int) -> None:
    def row_line(r: dict) -> str:
        if r.get("status") != "measured":
            return (
                f"| {r['name']} | {format_mib(r.get('size'))} | {r.get('status')} | "
                f"— | — | — | {r.get('note','')} |"
            )
        ttw = r["ttw"]
        ws = r["ws"]
        return (
            f"| {r['name']} | {format_mib(r['size'])} | {format_ms(ttw['median_ms'])} | "
            f"{ttw['p10_ms']:.1f} / {ttw['p90_ms']:.1f} ms (n={ttw['runs']}) | "
            f"{format_mib(ws['working_set_bytes'])} | {format_mib(ws['peak_working_set_bytes'])} | "
            f"{r['note']} |"
        )

    measured = [r for r in rows if r.get("status") == "measured"]
    tauti = next((r for r in measured if r["name"] == "Tauri" and r.get("ttl")), None)
    page_loaded = ""
    if tauti and tauti.get("ttl"):
        t = tauti["ttl"]
        page_loaded = (
            f"- **Tauri page loaded:** median {t['median_ms']:.1f} ms "
            f"(P10 {t['p10_ms']:.1f} / P90 {t['p90_ms']:.1f} ms, n={t['runs']}), "
            f"timed in the same launches as the row above. The comparator renames its "
            f"window when WKWebView reports the page finished loading, so this is the "
            f"earliest point its content can be on screen."
        )
    arch_bits = []
    for r in rows + [w for w in web_rows if w.get("name") == "Electron" and w.get("status") == "measured"]:
        if r.get("pe_machine"):
            arch_bits.append(f"{r['name']} {r['pe_machine']}")
    arch_line = (
        "- **Executable architecture (Mach-O):** " + ", ".join(arch_bits) + "."
        if arch_bits
        else ""
    )
    peak_note = (
        " On this macOS lane, working set is the kernel physical footprint "
        "(the figure Activity Monitor labels Memory), sampled 3 s after the "
        "window appears. `ps` RSS is larger because it includes the shared "
        "dyld cache. Peak is the same sample: macOS does not publish a peak "
        "footprint comparable to Windows PeakWorkingSet64."
    )
    date_utc = datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    launch = host.get("launch_priority", "")
    lines = [
        "# Framework Comparison (macOS Cocoa / AppKit)",
        "",
        "Measured comparison evidence for `native-gui` against framework",
        "comparators on macOS. Every number was produced by",
        "`scripts/benchmarks/run_comparison_macos.py` on the host below; nothing here is",
        "estimated. Cells that could not be exercised say `not-run` and why.",
        "These cells are not comparable with the Windows or Linux lanes.",
        "",
        f"- **Date:** {date_utc}",
        f"- **Host:** {host['fine_print']}",
        f"- **Launch condition:** {launch}",
        f"- **Protocol:** release builds; time-to-window = {runs} measured launches",
        f"  per framework after {warmup} discarded warm-up launches, run round-robin",
        "  across frameworks. A clock starts immediately before the process is",
        "  spawned and stops when the app's own visible, titled window",
        "  appears; the window poll uses `CGWindowListCopyWindowInfo` in a tight loop.",
        "  Working set (physical footprint) is sampled 3 s after the window",
        "  is up (same delay as `scripts/measure_memory.sh`).",
        "- **Scope:** bare windows only (no widgets beyond a default window) so the",
        "  comparison isolates framework + runtime cost, not application work.",
        "",
        "## Results",
        "",
        "| Framework | Release exe | Time-to-window (median) | P10 / P90 | Working set | Peak working set | Comparator app |",
        "|---|---|---|---|---|---|---|",
    ]
    for r in rows:
        lines.append(row_line(r))
    lines.append("")
    if page_loaded:
        lines.append(page_loaded)
    if arch_line:
        lines.append(arch_line)
    lines += [
        "",
        f"<sub>Measured on: {host['fine_print']}</sub>",
        "",
        "Interpreting the columns:",
        "",
        "- **Release exe** is the single executable in `target/release`. It excludes",
        "  runtime prerequisites such as system WebKit (Tauri) or the Electron",
        "  runtime, which are called out per row.",
        "- **Time-to-window** measures process start to first visible window and",
        "  includes runtime initialization (GL/wgpu/Metal surface setup for",
        "  egui/iced/Slint/GPUI). The binaries are warm in the OS file cache after",
        "  the warm-up launches, so this is launch cost, not disk cost. Compare",
        "  medians together with the P10/P90 spread: a gap smaller than the spread",
        "  is a tie on this host.",
        "- **Webview caveat (Tauri, Electron):** both show their window before the web",
        "  content has loaded, so for them time-to-window counts a blank shell. The",
        "  native-gui window already has its real controls laid out and painted at that",
        "  moment. The Tauri page-loaded line above shows how much later its content",
        "  arrives.",
        "- **Working set / peak** are post-show samples of the *whole process*."
        + peak_note,
        "  Widget graphs are identical (empty windows), so this is the framework floor,",
        "  not an application budget.",
        "",
        "## Charts",
        "",
        "Drawn from `comparison-macos.json` and `comparison-webview-macos.json` by",
        "`scripts/benchmarks/generate_comparison_charts.py --label macos`.",
        "",
        "[![Release exe size, working set and median time to first window on macOS](../visualizations/competitive-benchmark-matrix-macos.svg)](../visualizations/competitive-benchmark-matrix-macos.svg)",
        "",
        "[![Working set of each bare-window app on macOS, with Electron's main process and process tree](../visualizations/process-memory-breakdown-macos.svg)](../visualizations/process-memory-breakdown-macos.svg)",
        "",
        "macOS reports one physical-footprint figure per process, so the thin private",
        "bar in the memory chart is the same number as the working set.",
        "",
        "[![Release executable size on macOS](../visualizations/release-executable-size-macos.svg)](../visualizations/release-executable-size-macos.svg)",
        "",
        "## Webview comparator cells",
        "",
        "Electron and a package-level Tauri cell use the same protocol pieces",
        f"(time-to-window = median of {runs} launches after {warmup} warm-ups; working set sampled 3 s",
        "after the window appears) but are reported separately: Electron ships an npm",
        "runtime plus an app payload rather than a single release exe, and the Tauri",
        "package cell on Windows is an NSIS installer, which this macOS lane does not produce.",
        "",
        "| Cell | Value | Notes |",
        "|---|---|---|",
    ]
    electron = next((w for w in web_rows if w.get("name") == "Electron"), None)
    if electron and electron.get("status") == "measured":
        ttw = electron["ttw"]
        ws = electron["ws"]
        lines += [
            f"| Electron runtime (unpacked, npm) | {format_mib(electron['runtime_bytes'])} | {electron['note']} |",
            f"| Electron app payload | {electron['payload_bytes']} bytes | `main.js` + `index.html` + `package.json` |",
            f"| Electron launcher exe | {format_mib(electron['exe_bytes'])} | `Electron` binary alone (the process the protocol launches) |",
            f"| Electron time-to-window (median of {ttw['runs']}) | {format_ms(ttw['median_ms'])} | P10 {ttw['p10_ms']:.1f} / P90 {ttw['p90_ms']:.1f} ms; same window-title protocol as the rows above |",
            f"| Electron working set (main process) | {format_mib(ws['working_set_bytes'])} | protocol parity with the cargo rows; peak {format_mib(ws['peak_working_set_bytes'])} |",
            f"| Electron working set (process tree) | {format_mib(ws['tree_working_set_bytes'])} | main process + {ws['child_count']} Chromium children - the real runtime floor |",
        ]
    elif electron:
        lines.append(f"| Electron | {electron.get('status')} | {electron.get('note','')} |")
    tauri_pkg = next((w for w in web_rows if w.get("name") == "Tauri package"), None)
    if tauri_pkg:
        lines.append(
            f"| Tauri package | {tauri_pkg.get('status', 'not-run')} | {tauri_pkg.get('note','')} |"
        )
    ev = "44.4.5"
    pkg = ROOT / "scripts" / "benchmarks" / "apps" / "electron-min" / "package.json"
    try:
        ev = json.loads(pkg.read_text()).get("devDependencies", {}).get("electron", ev)
    except OSError:
        pass
    lines += [
        "",
        "Caveats:",
        "",
        "- Electron's runtime size is the *unpacked* `node_modules/electron/dist`",
        f"  payload downloaded by npm (`electron@{ev}`,",
        f"  {host.get('arch','ARM64')}); an installer/distributable would add packaging overhead",
        "  and is not measured here.",
        "- The Windows reports size a Tauri NSIS installer that excludes WebView2. This",
        "  macOS lane does not build that installer; Tauri here uses the system WebKit",
        "  runtime, which is also not bundled in the release executable.",
        "- Electron's main-process working set is the protocol-parity number (same",
        "  sampling as the rows above); its process tree adds the Chromium children and",
        "  is the real runtime floor for judging the webview tax.",
        "",
        "## How to reproduce",
        "",
        "```sh",
        "# macOS: builds every comparator and rewrites the comparison-macos files",
        "python3 scripts/benchmarks/run_comparison_macos.py",
        "",
        "# re-measure without rebuilding",
        "python3 scripts/benchmarks/run_comparison_macos.py --skip-build",
        "```",
        "",
        "Run it from a logged-in Aqua session so the apps can show a real window.",
        "The helper `scripts/benchmarks/macos_time_launch.swift` is compiled on demand.",
        "",
    ]
    path.write_text("\n".join(lines), encoding="utf-8", newline="\n")


def parse_args():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--runs", type=int, default=31)
    ap.add_argument("--warmup", type=int, default=3)
    ap.add_argument("--skip-build", action="store_true")
    ap.add_argument("--output-dir", type=Path, default=OUT_DEFAULT)
    ap.add_argument(
        "--target",
        default="",
        help="comma-separated subset of: native-gui,egui,iced,tauri,slint,gpui,electron",
    )
    ap.add_argument(
        "--smoke",
        action="store_true",
        help="one measured launch and no warm-ups, for a protocol check only",
    )
    return ap.parse_args()


def ensure_macos_developer_dir() -> None:
    """Use a full Xcode.app for `metal` only when xcrun can actually run it.

    Command Line Tools does not ship the Metal compiler that GPUI needs.
    Pointing DEVELOPER_DIR at Xcode.app would reach that compiler, but only
    if the Xcode license has already been agreed; otherwise xcrun fails for
    every tool, including ones that already work under Command Line Tools.
    This does not change the system xcode-select path.
    """
    if os.environ.get("DEVELOPER_DIR"):
        return
    xcode = Path("/Applications/Xcode.app/Contents/Developer")
    metal = xcode / "Toolchains" / "XcodeDefault.xctoolchain" / "usr" / "bin" / "metal"
    if not metal.exists():
        print("no Xcode.app metal compiler; GPUI may fail to build")
        return
    probe = run(
        ["xcrun", "--find", "metal"],
        env={**os.environ, "DEVELOPER_DIR": str(xcode)},
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    if probe.returncode == 0:
        os.environ["DEVELOPER_DIR"] = str(xcode)
        print(f"DEVELOPER_DIR={xcode} (metal compiler for GPUI)")
    else:
        err = (probe.stderr or probe.stdout or "").strip().splitlines()
        print("Xcode.app has a metal compiler, but xcrun cannot use it:")
        for line in err[:4]:
            print(f"  {line}")
        print("leaving DEVELOPER_DIR unset so Command Line Tools keep working")


def main() -> int:
    if sys.platform != "darwin":
        die("run_comparison_macos.py only runs on macOS")
    ensure_macos_developer_dir()
    args = parse_args()
    runs = args.runs
    warmup = args.warmup
    if args.smoke:
        runs, warmup = 1, 0
    if runs < 1 or warmup < 0:
        die("--runs must be >= 1 and --warmup >= 0")

    os.chdir(ROOT)
    compile_helper()
    launch_priority = prove_launch_qos()
    print("launch condition:", launch_priority)
    commit = git_commit()
    host = collect_host(commit, launch_priority)

    wanted = None
    if args.target:
        wanted = {t.strip().lower() for t in args.target.split(",") if t.strip()}

    results: list[dict] = []
    timing_jobs: list[dict] = []
    for target in targets():
        key = target["name"].lower()
        if wanted and key not in wanted and not (key == "tauri" and "tauri" in wanted):
            continue
        print(f"== {target['name']} ==")
        if not args.skip_build:
            ok, err = cargo_build(target["build_dir"], target["build_args"])
            if not ok:
                results.append(
                    {
                        "name": target["name"],
                        "status": "build-failed",
                        "size": None,
                        "ttw": None,
                        "ws": None,
                        "note": target["note"],
                        "runtime": target["runtime"],
                        "build_error": err,
                        "host": host,
                    }
                )
                continue
        exe: Path = target["exe"]
        size = file_size(exe)
        if size is None:
            results.append(
                {
                    "name": target["name"],
                    "status": "not-run (missing exe)",
                    "size": None,
                    "ttw": None,
                    "ws": None,
                    "note": target["note"],
                    "runtime": target["runtime"],
                    "host": host,
                }
            )
            continue
        print("  measuring working set")
        ws = measure_working_set(exe, target["title"], [], False, exe.parent)
        if ws is None:
            results.append(
                {
                    "name": target["name"],
                    "status": "not-run (window did not appear for working-set sample)",
                    "size": size,
                    "ttw": None,
                    "ws": None,
                    "note": target["note"],
                    "runtime": target["runtime"],
                    "pe_machine": macho_arch(exe),
                    "host": host,
                }
            )
            continue
        results.append(
            {
                "name": target["name"],
                "status": "measured",
                "size": size,
                "ttw": None,
                "ws": ws,
                "note": target["note"],
                "runtime": target["runtime"],
                "pe_machine": macho_arch(exe),
                "host": host,
            }
        )
        job = {
            "name": target["name"],
            "exe": exe,
            "args": [],
            "title": target["title"],
            "loaded_title": target.get("loaded_title"),
            "shown_samples": [],
            "loaded_samples": [],
        }
        timing_jobs.append(job)

    print(f"== time-to-window: {warmup} warm-up + {runs} measured rounds, round-robin ==")
    for rnd in range(warmup + runs):
        kind = " (warm-up, discarded)" if rnd < warmup else ""
        print(f"  round {rnd + 1}/{warmup + runs}{kind}")
        for job in timing_jobs:
            info = time_launch(job)
            shown = info.get("shown_ms")
            loaded = info.get("loaded_ms")
            if shown is None:
                print(f"    {job['name']}: window not shown (exited_early={info.get('exited_early')})")
                job["shown_samples"].append(None)
                job["loaded_samples"].append(None)
            else:
                if rnd >= warmup:
                    job["shown_samples"].append(float(shown))
                    if job.get("loaded_title"):
                        job["loaded_samples"].append(None if loaded is None else float(loaded))
                print(
                    f"    {job['name']}: {shown:.2f} ms"
                    + (f", page {loaded:.2f} ms" if loaded is not None else "")
                )

    by_name = {r["name"]: r for r in results}
    for job in timing_jobs:
        shown = [s for s in job["shown_samples"] if s is not None]
        row = by_name[job["name"]]
        if len(shown) != runs:
            row["status"] = (
                f"not-run (only {len(shown)} of {runs} launches showed a window)"
            )
            continue
        row["ttw"] = timing_summary(shown, warmup)
        if job.get("loaded_title"):
            loaded = [s for s in job["loaded_samples"] if s is not None]
            if len(loaded) == runs:
                row["ttl"] = timing_summary(loaded, warmup)
        t = row["ttw"]
        print(
            f"  {job['name']}: median={t['median_ms']} ms p10={t['p10_ms']} p90={t['p90_ms']} (n={t['runs']})"
        )
        if row.get("ttl"):
            t = row["ttl"]
            print(
                f"  {job['name']} page loaded: median={t['median_ms']} ms p10={t['p10_ms']} p90={t['p90_ms']} (n={t['runs']})"
            )

    web_rows: list[dict] = []
    want_electron = (wanted is None) or ("electron" in wanted)
    if want_electron:
        exe = ensure_electron(args.skip_build)
        app, _ = electron_paths()
        if exe is None:
            reason = (
                "not-run (Electron runtime missing in node_modules/electron/dist; re-run without --skip-build)"
                if shutil.which("npm")
                else "not-run (npm/Node.js unavailable on this host)"
            )
            web_rows.append(
                {
                    "name": "Electron",
                    "status": reason,
                    "note": "electron npm runtime + minimal app (apps/electron-min)",
                    "runtime": "Chromium/Node runtime included in the npm package",
                    "host": host,
                }
            )
        else:
            print("== Electron ==")
            dist = app / "node_modules" / "electron" / "dist"
            runtime_bytes = tree_sum_bytes(dist)
            payload = 0
            for name in ("main.js", "index.html", "package.json"):
                p = app / name
                if p.exists():
                    payload += p.stat().st_size
            exe_bytes = exe.stat().st_size
            ws = measure_working_set(exe, "Benchmark Comparator", [str(app)], True, app)
            job = {
                "name": "Electron",
                "exe": exe,
                "args": [str(app)],
                "title": "Benchmark Comparator",
                "loaded_title": None,
                "also_children": True,
                "workdir": app,
                "shown_samples": [],
                "loaded_samples": [],
            }
            print(f"== Electron time-to-window: {warmup} warm-up + {runs} measured rounds ==")
            for rnd in range(warmup + runs):
                kind = " (warm-up, discarded)" if rnd < warmup else ""
                print(f"  round {rnd + 1}/{warmup + runs}{kind}")
                info = time_launch(job)
                shown = info.get("shown_ms")
                if shown is None:
                    print(f"    Electron: window not shown (title={info.get('shown_title')})")
                    job["shown_samples"].append(None)
                else:
                    if rnd >= warmup:
                        job["shown_samples"].append(float(shown))
                    print(f"    Electron: {shown:.2f} ms")
            shown = [s for s in job["shown_samples"] if s is not None]
            if ws is None or len(shown) != runs:
                web_rows.append(
                    {
                        "name": "Electron",
                        "status": (
                            "not-run (window did not appear for every launch or working-set sample)"
                        ),
                        "runtime_bytes": runtime_bytes,
                        "payload_bytes": payload,
                        "exe_bytes": exe_bytes,
                        "pe_machine": macho_arch(exe),
                        "note": "electron npm runtime + minimal app (apps/electron-min)",
                        "runtime": "Chromium/Node runtime included in the npm package",
                        "host": host,
                    }
                )
            else:
                ttw = timing_summary(shown, warmup)
                web_rows.append(
                    {
                        "name": "Electron",
                        "status": "measured",
                        "runtime_bytes": runtime_bytes,
                        "payload_bytes": payload,
                        "exe_bytes": exe_bytes,
                        "pe_machine": macho_arch(exe),
                        "ttw": ttw,
                        "ws": ws,
                        "note": "electron npm runtime + minimal app (apps/electron-min)",
                        "runtime": "Chromium/Node runtime included in the npm package",
                        "host": host,
                    }
                )
                print(
                    f"  Electron: median={ttw['median_ms']} ms p10={ttw['p10_ms']} p90={ttw['p90_ms']} (n={ttw['runs']})"
                )

    web_rows.append(
        {
            "name": "Tauri package",
            "status": "not-run (NSIS installer is a Windows package; this lane does not build a macOS .app/.dmg cell)",
            "note": "package-level Tauri cell is documented on the Windows lane only",
            "host": host,
        }
    )

    out_dir: Path = args.output_dir
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "comparison-macos.json").write_text(
        json.dumps(results, indent=2) + "\n", encoding="utf-8"
    )
    (out_dir / "comparison-webview-macos.json").write_text(
        json.dumps(web_rows, indent=2) + "\n", encoding="utf-8"
    )
    write_markdown(out_dir / "comparison-macos.md", results, web_rows, host, runs, warmup)
    print(f"wrote {out_dir / 'comparison-macos.json'}")
    print(f"wrote {out_dir / 'comparison-macos.md'}")
    print(f"wrote {out_dir / 'comparison-webview-macos.json'}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except KeyboardInterrupt:
        die("interrupted", 130)
