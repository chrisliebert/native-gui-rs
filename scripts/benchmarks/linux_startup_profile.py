#!/usr/bin/env python3
"""Break down where a Linux bare-window launch spends its time.

Times the native-gui `gui_widget_window` example (GTK4 backend) and the
plain C GTK4 floor app (`linux_floor.c`) with the same helper as
run_comparison_linux.py, then repeats the launches with an LD_PRELOAD shim
(`linux_startup_profile_shim.c`) that stamps CLOCK_MONOTONIC_RAW at:

  - the shim's constructor (exec and dynamic loading are done),
  - main(),
  - spans around calls that cross a library boundary: the app into GTK/GIO,
    GDK into libX11, fontconfig/Pango, D-Bus connections, dlopen, and the
    EGL/GLX/Vulkan entry points libepoxy resolves at run time,
  - the call that shows the window, and the first buffer swap.

The helper reports the spawn and detection stamps on the same clock, so each
launch becomes one timeline from spawn to the moment the harness sees the
window. Stages are reported as medians with their share of the total.

Variants rerun both apps with GTK environment switches (renderer,
accessibility) and two host switches (GIO's VFS module, the glvnd EGL vendor
list) to measure what each piece costs. Nothing in the library is
changed. LD_DEBUG=statistics runs count the shared objects and relocations
the dynamic loader handles.

Usage:

    cargo build --release --example gui_widget_window --features gtk-backend
    python3 scripts/benchmarks/linux_startup_profile.py --out target/bench-linux/profile

Run from an X11 session at normal priority. CPU-side detail (which shared
objects burn the cycles) comes from `perf record -g` around the same
launches; see the notes this script prints at the end.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BIN = ROOT / "target" / "bench-linux"

APPS = {
    "native-gui": {
        "exe": ROOT / "target" / "release" / "examples" / "gui_widget_window",
        "title": "Window widget example",
    },
    "gtk4-floor": {
        "exe": BIN / "linux_floor",
        "title": "Floor",
    },
    # GTK3 + WebKitGTK; built by run_comparison_linux.py. Only profiled when
    # asked for with --apps.
    "tauri": {
        "exe": ROOT / "scripts" / "benchmarks" / "apps" / "tauri-min" / "target" / "release" / "tauri-min",
        "title": "Benchmark Comparator",
        "optional": True,
    },
}

MESA = {
    "__EGL_VENDOR_LIBRARY_FILENAMES": "/usr/share/glvnd/egl_vendor.d/50_mesa.json",
    "__GLX_VENDOR_LIBRARY_NAME": "mesa",
    "VK_DRIVER_FILES": "/usr/share/vulkan/icd.d/lvp_icd.json",
}

VARIANTS = {
    "default": {},
    # native-gui's GTK backend switches (they do nothing for the other apps).
    "NATIVE_GUI_GTK_RENDERER=software": {"NATIVE_GUI_GTK_RENDERER": "software"},
    "NATIVE_GUI_GTK_KEEP_ENV=1": {"NATIVE_GUI_GTK_KEEP_ENV": "1"},
    "software + GIO_USE_VFS=local": {"NATIVE_GUI_GTK_RENDERER": "software", "GIO_USE_VFS": "local"},
    "software + GTK_A11Y=none": {"NATIVE_GUI_GTK_RENDERER": "software", "GTK_A11Y": "none"},
    "GSK_RENDERER=cairo": {"GSK_RENDERER": "cairo"},
    "GSK_RENDERER=gl": {"GSK_RENDERER": "gl"},
    "GSK_RENDERER=vulkan": {"GSK_RENDERER": "vulkan"},
    "GTK_A11Y=none": {"GTK_A11Y": "none"},
    "GDK_DEBUG=gl-disable": {"GDK_DEBUG": "gl-disable"},
    "GDK_DEBUG=gl-glx": {"GDK_DEBUG": "gl-glx"},
    "gl-disable + GIO_USE_VFS=local": {"GDK_DEBUG": "gl-disable", "GIO_USE_VFS": "local"},
    "cairo + GTK_A11Y=none": {"GSK_RENDERER": "cairo", "GTK_A11Y": "none"},
    # Host-side switches, not GTK settings: skip GIO's GVfs D-Bus module, and
    # let glvnd load only the NVIDIA EGL vendor instead of probing Mesa too.
    "GIO_USE_VFS=local": {"GIO_USE_VFS": "local"},
    "NVIDIA EGL vendor only": {"__EGL_VENDOR_LIBRARY_FILENAMES": "/usr/share/glvnd/egl_vendor.d/10_nvidia.json"},
    # NVIDIA driver off for user space (the kernel module stays loaded): glvnd
    # loads Mesa for EGL and GLX and the Vulkan loader only sees lavapipe. On
    # this X11 setup Mesa has no hardware driver for the NVIDIA GPU, so EGL
    # falls back to llvmpipe (software GL on the CPU).
    "Mesa llvmpipe ngl": dict(MESA),
    "Mesa llvmpipe ngl + LIBGL_ALWAYS_SOFTWARE=1": {**MESA, "LIBGL_ALWAYS_SOFTWARE": "1"},
    "Mesa llvmpipe gl": {**MESA, "GSK_RENDERER": "gl"},
    "Mesa lavapipe vulkan": {**MESA, "GSK_RENDERER": "vulkan"},
    "Mesa cairo": {**MESA, "GSK_RENDERER": "cairo"},
    # Mesa's GL on top of NVIDIA's Vulkan driver (zink): the NVIDIA GL/EGL
    # libraries stay out, the NVIDIA Vulkan driver does the GPU work.
    "Mesa zink on NVIDIA Vulkan ngl": {
        "__EGL_VENDOR_LIBRARY_FILENAMES": MESA["__EGL_VENDOR_LIBRARY_FILENAMES"],
        "__GLX_VENDOR_LIBRARY_NAME": "mesa",
        "MESA_LOADER_DRIVER_OVERRIDE": "zink",
    },
    "NVIDIA EGL vendor only + GIO_USE_VFS=local + cairo": {
        "__EGL_VENDOR_LIBRARY_FILENAMES": "/usr/share/glvnd/egl_vendor.d/10_nvidia.json",
        "GIO_USE_VFS": "local",
        "GSK_RENDERER": "cairo",
    },
}

SHOW_NAMES = ("gtk_window_present", "window_set_visible", "window_show", "window_show_all")
SWAP_NAMES = (
    "eglSwapBuffers",
    "eglSwapBuffersWithDamageEXT",
    "eglSwapBuffersWithDamageKHR",
    "glXSwapBuffers",
    "vkQueuePresentKHR",
)


def sh(cmd: list[str], **kw) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, **kw)


def build() -> None:
    BIN.mkdir(parents=True, exist_ok=True)
    jobs = [
        (BIN / "linux_time_launch", ["cc", "-O2", "-o", str(BIN / "linux_time_launch"), str(HERE / "linux_time_launch.c"), "-lX11", "-lXRes"]),
        (BIN / "linux_startup_profile_shim.so", ["cc", "-O2", "-shared", "-fPIC", "-o", str(BIN / "linux_startup_profile_shim.so"), str(HERE / "linux_startup_profile_shim.c"), "-ldl"]),
    ]
    cflags = sh(["pkg-config", "--cflags", "--libs", "gtk4"], capture_output=True, text=True).stdout.split()
    jobs.append((BIN / "linux_floor", ["cc", "-O2", "-o", str(BIN / "linux_floor"), str(HERE / "linux_floor.c"), *cflags]))
    for out, cmd in jobs:
        src = Path([c for c in cmd if c.endswith(".c")][0])
        if out.exists() and out.stat().st_mtime >= src.stat().st_mtime:
            continue
        if sh(cmd).returncode != 0:
            raise SystemExit(f"build failed: {' '.join(cmd)}")
    for name, app in APPS.items():
        if not app["exe"].exists():
            raise SystemExit(f"{name}: {app['exe']} is missing; build it first")


def launch(app: dict, env: dict[str, str], shim: Path | None) -> tuple[dict, list[tuple]]:
    trace = BIN / "profile-trace.txt"
    if trace.exists():
        trace.unlink()
    cmd = [str(BIN / "linux_time_launch"), "launch", "--exe", str(app["exe"]), "--title", app["title"], "--timeout-ms", "20000", "--workdir", str(app["exe"].parent)]
    for k, v in env.items():
        cmd += ["--env", f"{k}={v}"]
    if shim is not None:
        # Keep the app alive briefly after detection so the trace also
        # shows when the first frame is swapped, then stop it.
        cmd += ["--env", f"LD_PRELOAD={shim}", "--env", f"NGPROF_OUT={trace}", "--keep-alive"]
    p = sh(cmd, capture_output=True, text=True, timeout=60)
    info = json.loads(p.stdout.strip().splitlines()[-1])
    if shim is not None and info.get("pid"):
        time.sleep(0.4)
        for sig in (15, 9):
            try:
                os.killpg(info["pid"], sig)
            except OSError:
                pass
            time.sleep(0.1)
    events = []
    if shim is not None and trace.exists():
        for line in trace.read_text().splitlines():
            parts = line.split(" ", 4)
            if len(parts) == 5:
                events.append((int(parts[0]), int(parts[1]), int(parts[2]), parts[3], parts[4]))
    time.sleep(0.15)
    return info, events


def timeline(info: dict, events: list[tuple]) -> dict | None:
    t0 = info.get("start_raw_ns")
    t_end = info.get("shown_raw_ns")
    if not t0 or not t_end or info.get("shown_ms") is None:
        return None
    ms = lambda ns: (ns - t0) / 1e6
    first = lambda names, key: min((key(e) for e in events if e[3] in names), default=None)
    ctor = first(("shim_ctor",), lambda e: e[0])
    main = first(("main",), lambda e: e[0])
    show_s = first(SHOW_NAMES, lambda e: e[0])
    show_e = None
    if show_s is not None:
        show_e = min(e[1] for e in events if e[3] in SHOW_NAMES and e[0] == show_s)
    swap = first(SWAP_NAMES, lambda e: e[1])
    xmap = first(("XMapWindow", "XMapRaised"), lambda e: e[0])
    total = ms(t_end)
    marks = {
        "spawn": 0.0,
        "shim_ctor": None if ctor is None else ms(ctor),
        "main": None if main is None else ms(main),
        "show_call": None if show_s is None else ms(show_s),
        "show_return": None if show_e is None else ms(show_e),
        "XMapWindow": None if xmap is None else ms(xmap),
        "first_swap_done": None if swap is None else ms(swap),
        "harness_detect": total,
    }
    # Spans: per name, total time of outermost occurrences before detection.
    spans: dict[str, float] = {}
    counts: dict[str, int] = {}
    where: dict[str, list[float]] = {}
    for e in events:
        if e[3] in ("shim_ctor", "main") or e[0] > t_end:
            continue
        nested = any(o is not e and o[3] == e[3] and o[0] <= e[0] and o[1] >= e[1] and o[2] < e[2] for o in events)
        if nested:
            continue
        key = e[3] if e[3] != "dlopen" else f"dlopen {e[4]}"
        spans[key] = spans.get(key, 0.0) + (min(e[1], t_end) - e[0]) / 1e6
        counts[key] = counts.get(key, 0) + 1
        where.setdefault(key, []).append(ms(e[0]))
    return {"total_ms": total, "marks": marks, "spans": spans, "counts": counts, "first_ms": {k: min(v) for k, v in where.items()}}


STAGES = [
    ("spawn", "shim_ctor", "exec + dynamic loader (map and relocate every shared library)"),
    ("shim_ctor", "main", "library constructors before main()"),
    ("main", "show_call", "main() until the window is shown: GTK/GDK init, display connection, app setup, widget construction"),
    ("show_call", "show_return", "the show call: realize (GL context, surface, CSS, layout) and map"),
    ("show_return", "harness_detect", "after the show call returns until the harness sees the mapped, titled window"),
]


def summarize(runs: list[dict]) -> dict:
    med = lambda xs: statistics.median(xs) if xs else None
    total = med([r["total_ms"] for r in runs])
    stages = []
    for a, b, desc in STAGES:
        vals = [r["marks"][b] - r["marks"][a] for r in runs if r["marks"].get(a) is not None and r["marks"].get(b) is not None]
        v = med(vals)
        stages.append({"from": a, "to": b, "what": desc, "median_ms": v, "share": (v / total) if (v is not None and total) else None, "n": len(vals)})
    marks = {}
    for k in runs[0]["marks"]:
        vals = [r["marks"][k] for r in runs if r["marks"].get(k) is not None]
        marks[k] = med(vals)
    names = sorted({k for r in runs for k in r["spans"]})
    spans = []
    for n in names:
        vals = [r["spans"].get(n, 0.0) for r in runs]
        cnt = med([r["counts"].get(n, 0) for r in runs])
        first = med([r["first_ms"][n] for r in runs if n in r["first_ms"]])
        spans.append({"name": n, "median_ms": med(vals), "calls": cnt, "first_at_ms": first})
    spans.sort(key=lambda s: -(s["median_ms"] or 0))
    return {"runs": len(runs), "total_ms": total, "stages": stages, "marks": marks, "spans": spans}


def pct(samples: list[float], p: float) -> float:
    s = sorted(samples)
    k = (len(s) - 1) * p
    lo = int(k)
    hi = min(lo + 1, len(s) - 1)
    return s[lo] + (s[hi] - s[lo]) * (k - lo)


def ld_statistics(app: dict, n: int = 5) -> dict:
    out = BIN / "ldstats"
    out.mkdir(exist_ok=True)
    for f in out.glob("*"):
        f.unlink()
    for _ in range(n):
        launch(app, {"LD_DEBUG": "statistics", "LD_DEBUG_OUTPUT": str(out / "s")}, None)
    # The loader counts TSC cycles; on Intel the TSC runs at the base clock.
    tsc_khz = int((Path("/sys/devices/system/cpu/cpu0/cpufreq/base_frequency").read_text().strip() or "0"))
    totals, relocs, pcts = [], [], []
    for f in out.glob("s.*"):
        t = f.read_text(errors="replace")
        m = re.search(r"total startup time in dynamic loader:\s*(\d+) cycles", t)
        if m:
            totals.append(int(m.group(1)))
        m = re.search(r"number of relocations:\s*(\d+)", t)
        if m:
            relocs.append(int(m.group(1)))
        m = re.search(r"time needed for relocation:.*\(([\d.]+)%\)", t)
        if m:
            pcts.append(float(m.group(1)))
    ldd = sh(["ldd", str(app["exe"])], capture_output=True, text=True).stdout
    cyc = statistics.median(totals) if totals else None
    return {
        "shared_objects_linked": sum(1 for line in ldd.splitlines() if "=>" in line),
        "loader_cycles": cyc,
        "loader_ms_at_tsc": (cyc / tsc_khz) if (cyc and tsc_khz) else None,
        "relocations": max(relocs) if relocs else None,
        "relocation_share_of_loader_time_pct": statistics.median(pcts) if pcts else None,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--runs", type=int, default=15)
    ap.add_argument("--warmup", type=int, default=3)
    ap.add_argument("--variants", default=",".join(VARIANTS))
    ap.add_argument("--out", type=Path, default=ROOT / "target" / "bench-linux" / "profile")
    ap.add_argument("--apps", default="native-gui,gtk4-floor",
                    help="comma-separated subset of: " + ", ".join(APPS))
    ap.add_argument("--no-trace", action="store_true",
                    help="plain timed launches only (no shim runs, no breakdown)")
    args = ap.parse_args()
    if not os.environ.get("DISPLAY"):
        raise SystemExit("DISPLAY is unset; run from an X11 session")
    os.environ["GDK_BACKEND"] = "x11"
    os.environ.pop("WAYLAND_DISPLAY", None)
    picked = [a.strip() for a in args.apps.split(",") if a.strip()]
    for name in list(APPS):
        if name not in picked:
            del APPS[name]
    build()
    shim = BIN / "linux_startup_profile_shim.so"
    wanted = [v.strip() for v in args.variants.split(",") if v.strip()]
    result: dict = {"runs": args.runs, "warmup": args.warmup, "variants": {}, "variant_env": {}, "profile": {}}
    for variant in wanted:
        env = VARIANTS[variant]
        result["variant_env"][variant] = env
        plain: dict[str, list[float]] = {a: [] for a in APPS}
        traced: dict[str, list[dict]] = {a: [] for a in APPS}
        print(f"== {variant}")
        for rnd in range(args.warmup + args.runs):
            for name, app in APPS.items():
                info, _ = launch(app, env, None)
                if rnd >= args.warmup and info.get("shown_ms") is not None:
                    plain[name].append(info["shown_ms"])
                if not args.no_trace and (variant == "default" or rnd >= args.warmup):
                    info, events = launch(app, env, shim)
                    tl = timeline(info, events)
                    if tl and rnd >= args.warmup:
                        traced[name].append(tl)
        vrow = {}
        for name in APPS:
            s = plain[name]
            vrow[name] = {
                "median_ms": statistics.median(s) if s else None,
                "p10_ms": pct(s, 0.1) if s else None,
                "p90_ms": pct(s, 0.9) if s else None,
                "n": len(s),
                "traced_median_ms": statistics.median([t["total_ms"] for t in traced[name]]) if traced[name] else None,
            }
            if s:
                print(f"  {name}: {vrow[name]['median_ms']:.2f} ms (P10 {vrow[name]['p10_ms']:.2f} / P90 {vrow[name]['p90_ms']:.2f}, n={len(s)}); with shim {vrow[name]['traced_median_ms']}")
            else:
                print(f"  {name}: window never shown")
            result["profile"].setdefault(variant, {})[name] = summarize(traced[name]) if traced[name] else None
        result["variants"][variant] = vrow
    result["ld_statistics"] = {name: ld_statistics(app) for name, app in APPS.items()}
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / "linux-startup-profile.json").write_text(json.dumps(result, indent=2) + "\n")
    print(f"wrote {args.out / 'linux-startup-profile.json'}")
    print("CPU detail: sudo perf record -g -F 20000 -o perf.data -- "
          f"{BIN / 'linux_time_launch'} launch --exe <app> --title <title>, then "
          "perf report --sort dso --comm <app> --stdio")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
