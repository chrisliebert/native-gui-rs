#!/usr/bin/env python3
"""Per-stage startup profile for the macOS bare-window lane.

Breaks the time-to-first-window that run_comparison_macos.py reports into
stages, for native-gui's gui_widget_window example (cocoa-backend) and the
macos_floor.swift Cocoa floor app. Every timestamp is mach_absolute_time
(CLOCK_UPTIME_RAW), which is system-wide:

* macos_startup_driver.swift stamps the spawn and the CGWindowList poll that
  first sees the window, with the same launch protocol as macos_time_launch.
* macos_startup_probe.m is injected with DYLD_INSERT_LIBRARIES and stamps the
  AppKit milestones (swizzled methods, interposed CGS connection calls, a run
  loop observer ordered after Core Animation's commit observer).

Each round launches, in order: native-gui, Floor.app (the published floor:
ad-hoc signed bundle, inner exe launched like the cargo rows) and the raw
unbundled floor executable with the probe, then native-gui and Floor.app
without it, so the probe's own cost shows up as the gap between the probed
and plain totals. Library code is not touched.

  python3 scripts/benchmarks/macos_startup_profile.py [--runs 31] [--warmups 3]

Writes target/startup-profile/profile.json and prints Markdown tables.
"""
from __future__ import annotations

import argparse
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
OUT = ROOT / "target" / "startup-profile"
PROBE = OUT / "probe.dylib"
DRIVER = OUT / "driver"
FLOOR = OUT / "floor"
NG = ROOT / "target" / "release" / "examples" / "gui_widget_window"

FLOOR_APP = OUT / "Floor.app"
APPS = {
    "native-gui": (NG, "Window widget example"),
    # The published floor (128.4 ms) is the ad-hoc signed bundle's inner exe.
    "floor": (FLOOR_APP / "Contents" / "MacOS" / "floor", "Benchmark Comparator"),
    "floor-raw": (FLOOR, "Benchmark Comparator"),
}
INFO_PLIST = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>floor</string>
<key>CFBundleIdentifier</key><string>rs.native-gui.bench.floor</string>
<key>CFBundleName</key><string>Floor</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
"""

STAGES = [
    ("Process spawn (parent posix_spawn)", "spawn_begin", "spawn_end"),
    ("Exec + dynamic linker (to first initializer)", "spawn_end", "probe_constructor"),
    ("Remaining initializers + runtime init to main", "probe_constructor", "main"),
    ("App code before toolkit", "main", "NSApplication.sharedApplication.begin"),
    ("Toolkit init: NSApplication.sharedApplication (excl. connection)", None, None),
    ("Display connection (CGSMainConnectionID)", "cgs_main_connection.begin", "cgs_main_connection.end"),
    ("Toolkit init: setActivationPolicy + finishLaunching", "NSApplication.sharedApplication.end", "finishLaunching.end"),
    ("Backend setup after finishLaunching", "finishLaunching.end", "NSWindow.init.begin"),
    ("Window creation (NSWindow init)", "NSWindow.init.begin", "NSWindow.init.end"),
    ("Widget construction + layout", "NSWindow.init.end", "order_front_begin"),
    ("Order front + activate", "order_front_begin", "activate_end"),
    ("First paint + CA commit", "activate_end", "first_commit_done"),
    ("Compositing + CGWindowList detection", "first_commit_done", "hit"),
]


def sh(cmd: list[str], **kw) -> None:
    r = subprocess.run(cmd, **kw)
    if r.returncode != 0:
        sys.exit(f"failed: {' '.join(map(str, cmd))}")


def build() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    sh(["clang", "-O2", "-dynamiclib", "-framework", "CoreFoundation", "-framework",
        "CoreGraphics", "-lobjc", "-o", str(PROBE), str(HERE / "macos_startup_probe.m")])
    sh(["xcrun", "swiftc", "-O", "-o", str(DRIVER), str(HERE / "macos_startup_driver.swift")])
    sh(["xcrun", "swiftc", "-O", "-framework", "AppKit", "-o", str(FLOOR), str(HERE / "macos_floor.swift")])
    macos = FLOOR_APP / "Contents" / "MacOS"
    macos.mkdir(parents=True, exist_ok=True)
    (FLOOR_APP / "Contents" / "Info.plist").write_text(INFO_PLIST)
    sh(["cp", str(FLOOR), str(macos / "floor")])
    sh(["codesign", "--force", "--deep", "-s", "-", str(FLOOR_APP)], stderr=subprocess.DEVNULL)
    sh(["cargo", "build", "--release", "--example", "gui_widget_window", "--features",
        "cocoa-backend"], cwd=ROOT, stdout=subprocess.DEVNULL)


def launch(app: str, probe: bool) -> dict:
    exe, title = APPS[app]
    log = OUT / f"{app}.probe.log"
    flog = OUT / f"{app}.floor.log"
    for p in (log, flog):
        p.unlink(missing_ok=True)
    cmd = [str(DRIVER), "--exe", str(exe), "--title", title]
    if probe:
        cmd += ["--env", f"DYLD_INSERT_LIBRARIES={PROBE}", "--env", f"NGRS_PROBE_LOG={log}"]
        if app.startswith("floor"):
            cmd += ["--env", f"FLOOR_LOG={flog}"]
    out = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    time.sleep(0.25)  # let WindowServer finish tearing down the last window
    d = json.loads(out.stdout.strip().splitlines()[-1])
    tick_ns = d["numer"] / d["denom"]
    ev: dict[str, tuple[int, int, int]] = {}
    seq: list[tuple[str, int, int, int]] = []
    waits_raw: list[tuple[int, int, str]] = []
    if probe and log.exists():
        for line in log.read_text().splitlines():
            if line.startswith("wait "):
                w = line.split(" ", 3)
                if len(w) == 4:
                    waits_raw.append((int(w[1]), int(w[2]), w[3]))
                continue
            parts = line.split()
            if len(parts) != 5:
                continue
            label, t, cpu, wait = parts[0], int(parts[1]), int(parts[2]), int(parts[4])
            seq.append((label, t, cpu, wait))
            ev.setdefault(label, (t, cpu, wait))
    if probe and flog.exists():
        for line in flog.read_text().splitlines():
            if line.startswith("main abs="):
                ev["main"] = (int(line.split()[1].split("=")[1]), -1, -1)
    if probe and "main" not in ev:
        # Rust's runtime installs its signal handlers right before user main.
        cands = [ev[k] for k in ("first_signal", "first_sigaction") if k in ev]
        if cands:
            ev["main"] = min(cands)
    for a, b in (("order_front_begin", ("makeKeyAndOrderFront.begin", "orderFront.begin")),
                 ("activate_end", ("activateIgnoringOtherApps.end", "activate.end"))):
        c = [ev[k] for k in b if k in ev]
        if c:
            ev[a] = min(c)
    if "activate_end" in ev:
        after = [(t, c, w) for (l, t, c, w) in seq
                 if l in ("runloop.exit_after_ca", "runloop.beforeWaiting_after_ca")
                 and t >= ev["activate_end"][0]]
        if after:
            ev["first_commit_done"] = after[0]
        sleeps = [t for (l, t, _, _) in seq if l == "main_sleep_after_show"]
        d["sleep_before_commit"] = bool(sleeps and after and sleeps[0] < after[0][0])
    for k in ("spawn_begin", "spawn_end", "hit", "last_miss_begin", "hit_begin"):
        ev[k] = (d[k], -1, -1)
    ms = lambda a, b: (ev[b][0] - ev[a][0]) * tick_ns / 1e6
    cpu = lambda a, b: ((ev[b][1] - ev[a][1]) / 1e6) if ev[a][1] >= 0 and ev[b][1] >= 0 else None
    wait = lambda a, b: ((ev[b][2] - ev[a][2]) * tick_ns / 1e6) if ev[a][2] >= 0 and ev[b][2] >= 0 else None
    res = {"total": ms("spawn_begin", "hit"),
           "poll_gap": ms("last_miss_begin", "hit"),
           "sleep_before_commit": d.get("sleep_before_commit")}
    if probe:
        stages, cpus, waits = {}, {}, {}
        for name, a, b in STAGES:
            if a is None:
                if all(k in ev for k in ("NSApplication.sharedApplication.begin",
                                         "NSApplication.sharedApplication.end",
                                         "cgs_main_connection.begin", "cgs_main_connection.end")):
                    stages[name] = (ms("NSApplication.sharedApplication.begin", "NSApplication.sharedApplication.end")
                                    - ms("cgs_main_connection.begin", "cgs_main_connection.end"))
                    c1 = cpu("NSApplication.sharedApplication.begin", "NSApplication.sharedApplication.end")
                    c2 = cpu("cgs_main_connection.begin", "cgs_main_connection.end")
                    cpus[name] = (c1 - c2) if c1 is not None and c2 is not None else None
                    w1 = wait("NSApplication.sharedApplication.begin", "NSApplication.sharedApplication.end")
                    w2 = wait("cgs_main_connection.begin", "cgs_main_connection.end")
                    waits[name] = (w1 - w2) if w1 is not None and w2 is not None else None
                continue
            if a in ev and b in ev:
                stages[name] = ms(a, b)
                cpus[name] = cpu(a, b)
                waits[name] = wait(a, b)
        res["stages"], res["cpu"], res["wait"] = stages, cpus, waits
        res["events"] = {k: v[0] for k, v in ev.items()}
        res["long_waits"] = [
            {"at_ms": (b - ev["spawn_begin"][0]) * tick_ns / 1e6,
             "ms": t * tick_ns / 1e6, "stack": st} for b, t, st in waits_raw]
    return res


def med(xs):
    xs = [x for x in xs if x is not None]
    return statistics.median(xs) if xs else None


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=31)
    ap.add_argument("--warmups", type=int, default=3)
    ap.add_argument("--no-build", action="store_true")
    a = ap.parse_args()
    if not a.no_build:
        build()
    order = [("native-gui", True), ("floor", True), ("floor-raw", True),
             ("native-gui", False), ("floor", False)]
    for _ in range(a.warmups):
        for app, probe in order:
            launch(app, probe)
    runs: dict[str, list[dict]] = {f"{app}{'' if p else '-plain'}": [] for app, p in order}
    for i in range(a.runs):
        for app, probe in order:
            runs[f"{app}{'' if probe else '-plain'}"].append(launch(app, probe))
        print(f"round {i + 1}/{a.runs}", file=sys.stderr)
    (OUT / "profile.json").write_text(json.dumps(runs, indent=1))

    print("| Variant | Median total (ms) | min | max | median poll gap (ms) |")
    print("|---|---:|---:|---:|---:|")
    for k, rs in runs.items():
        t = [r["total"] for r in rs]
        print(f"| {k} | {med(t):.1f} | {min(t):.1f} | {max(t):.1f} | {med([r['poll_gap'] for r in rs]):.2f} |")
    print()
    for k in ("native-gui", "floor", "floor-raw"):
        print(f"\n### {k}\n")
        print("| Stage | median ms | % of median total | main-thread CPU ms | main-thread IPC wait ms |")
        print("|---|---:|---:|---:|---:|")
        total = med([r["total"] for r in runs[k]])
        acc = 0.0
        for name, _, _ in STAGES:
            m = med([r["stages"].get(name) for r in runs[k]])
            c = med([r["cpu"].get(name) for r in runs[k]])
            w = med([r["wait"].get(name) for r in runs[k]])
            if m is None:
                print(f"| {name} | - | - | - | - |")
                continue
            acc += m
            print(f"| {name} | {m:.2f} | {100 * m / total:.1f}% | "
                  f"{'-' if c is None else f'{c:.2f}'} | {'-' if w is None else f'{w:.2f}'} |")
        print(f"| Sum of stage medians | {acc:.1f} | | | |")
        print(f"| Median total (spawn to window detected) | {total:.1f} | 100% | | |")
    for k in ("native-gui", "floor"):
        print(f"\n### {k}: main-thread waits over 1 ms, by issuing call stack\n")
        print("| runs | median ms per run | stack (innermost first) |")
        print("|---:|---:|---|")
        agg: dict[str, list[float]] = {}
        for r in runs[k]:
            per: dict[str, float] = {}
            for w in r["long_waits"]:
                key = " < ".join(f.split(":", 1)[-1] for f in w["stack"].split("|")[:4])
                per[key] = per.get(key, 0.0) + w["ms"]
            for key, v in per.items():
                agg.setdefault(key, []).append(v)
        for key, v in sorted(agg.items(), key=lambda x: -sum(x[1]))[:8]:
            print(f"| {len(v)} | {statistics.median(v):.2f} | `{key}` |")
    slept = sum(1 for r in runs["native-gui"] if r.get("sleep_before_commit"))
    print(f"\nnative-gui runs where the 16 ms loop sleep came before the first commit: {slept}/{a.runs}")


if __name__ == "__main__":
    main()
