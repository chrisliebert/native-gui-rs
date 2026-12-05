#!/usr/bin/env python3
"""Linux (GTK4 / X11) lane of the framework comparison suite.

Companion to scripts/benchmarks/run_comparison.ps1 and
scripts/benchmarks/run_comparison_macos.py. The same measurement protocol is
used: release builds, median of 31 launches after 3 discarded warm-ups,
round-robin across frameworks, timed from process start to the first
viewable titled window owned by the launched process, working set sampled
3 s after the window appears.

This script writes:

    target/bench-results/comparison-linux.json
    target/bench-results/comparison-linux.md
    target/bench-results/comparison-webview-linux.json

Cells are not comparable with the Windows or macOS lanes: window show time
and memory follow the Linux display path (X server, window manager,
compositor), scheduler, allocator, and system runtimes. Numbers here are
never copied from another OS.

Every app runs on X11 (GDK_BACKEND=x11, WINIT_UNIX_BACKEND=x11) so one
window observer covers all of them. The helper
scripts/benchmarks/linux_time_launch.c is compiled on demand (needs a C
compiler plus the libx11 and libxres development headers).

Usage:

    python3 scripts/benchmarks/run_comparison_linux.py
    python3 scripts/benchmarks/run_comparison_linux.py --skip-build
    python3 scripts/benchmarks/run_comparison_linux.py --runs 31 --warmup 3
"""

from __future__ import annotations

import argparse
import json
import math
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HELPER_SRC = Path(__file__).resolve().parent / "linux_time_launch.c"
HELPER_BIN = ROOT / "target" / "bench-linux" / "linux_time_launch"
OUT_DEFAULT = ROOT / "target" / "bench-results"
MIB = 1048576


def die(msg: str, code: int = 2) -> None:
    print(msg, file=sys.stderr)
    raise SystemExit(code)


def run(cmd, **kw):
    return subprocess.run(cmd, **kw)


def capture(cmd, **kw) -> str:
    try:
        p = run(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, **kw)
    except FileNotFoundError:
        # A host without the tool (no lspci on a PCI-less Arm laptop) has
        # nothing to report; callers fall back to another source.
        return ""
    return (p.stdout or "").strip()


def compile_helper() -> Path:
    HELPER_BIN.parent.mkdir(parents=True, exist_ok=True)
    src_mtime = HELPER_SRC.stat().st_mtime
    if HELPER_BIN.exists() and HELPER_BIN.stat().st_mtime >= src_mtime:
        return HELPER_BIN
    cc = os.environ.get("CC") or shutil.which("cc") or shutil.which("gcc") or "cc"
    cmd = [cc, "-O2", "-o", str(HELPER_BIN), str(HELPER_SRC), "-lX11", "-lXRes"]
    print("compiling", HELPER_SRC.name)
    p = run(cmd)
    if p.returncode != 0:
        die("failed to compile linux_time_launch.c (needs libx11-dev and libxres-dev)", 1)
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
        die(f"linux_time_launch {' '.join(args[:3])} failed ({p.returncode}): {err}", 1)
    line = (p.stdout or "").strip().splitlines()
    if not line:
        die(f"linux_time_launch produced no output for {args[:3]}", 1)
    return json.loads(line[-1])


def file_size(path: Path) -> int | None:
    try:
        return path.stat().st_size
    except FileNotFoundError:
        return None


def elf_arch(path: Path) -> str:
    try:
        with open(path, "rb") as f:
            head = f.read(20)
    except OSError:
        return "unknown"
    if head[:4] != b"\x7fELF" or len(head) < 20:
        return "unknown"
    machine = int.from_bytes(head[18:20], "little")
    return {0x3E: "x86_64", 0xB7: "ARM64"}.get(machine, f"ELF machine {machine:#x}")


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


def read_text(path: str) -> str:
    try:
        return Path(path).read_text(encoding="utf-8", errors="replace").strip()
    except OSError:
        return ""


def ghz(khz: int) -> str:
    return f"{khz / 1e6:.1f} GHz"


def _read_int(path: Path) -> int:
    val = read_text(str(path))
    try:
        return int(val)
    except ValueError:
        return 0


def cpu_power_state(sys_cpu: Path = Path("/sys/devices/system/cpu")) -> dict:
    """Governor, EPP, turbo, frequency limits and idle states, per core type.

    Cores are grouped by cpuinfo_max_freq (on hybrid Intel parts that splits
    performance and efficiency cores). Read cpuidle independently so ARM
    hosts without sysfs cpufreq still report idle states cleanly.
    """
    cores = []
    all_idle = []
    for d in sorted(sys_cpu.glob("cpu[0-9]*"), key=lambda p: int(p.name[3:])):
        idle = []
        cpuidle_dir = d / "cpuidle"
        if cpuidle_dir.is_dir():
            for st in sorted(cpuidle_dir.glob("state[0-9]*"), key=lambda p: int(p.name[5:])):
                name = read_text(str(st / "name"))
                if name:
                    idle.append(
                        {
                            "name": name,
                            "disabled": read_text(str(st / "disable")) == "1",
                        }
                    )
        if idle:
            all_idle.append(idle)
        f = d / "cpufreq"
        if not f.is_dir():
            continue
        cores.append(
            {
                "cpu": d.name,
                "governor": read_text(str(f / "scaling_governor")),
                "epp": read_text(str(f / "energy_performance_preference")),
                "min_khz": _read_int(f / "scaling_min_freq"),
                "max_khz": _read_int(f / "scaling_max_freq"),
                "cpuinfo_max_khz": _read_int(f / "cpuinfo_max_freq"),
                "base_khz": _read_int(f / "base_frequency"),
                "idle": idle,
            }
        )
    no_turbo = read_text(str(sys_cpu / "intel_pstate" / "no_turbo"))
    boost = read_text(str(sys_cpu / "cpufreq" / "boost"))
    turbo = None
    if no_turbo in ("0", "1"):
        turbo = no_turbo == "0"
    elif boost in ("0", "1"):
        turbo = boost == "1"
    groups: dict[int, list[dict]] = {}
    for c in cores:
        groups.setdefault(c["cpuinfo_max_khz"], []).append(c)
    group_info = []
    for top, members in sorted(groups.items(), reverse=True):
        mins = sorted({c["min_khz"] for c in members})
        maxs = sorted({c["max_khz"] for c in members})
        group_info.append(
            {
                "cpuinfo_max_khz": top,
                "count": len(members),
                "scaling_min_khz": mins,
                "scaling_max_khz": maxs,
                "base_khz": members[0]["base_khz"],
            }
        )
    governors = sorted({c["governor"] for c in cores if c["governor"]})
    epps = sorted({c["epp"] for c in cores if c["epp"]})
    idle_names = [i["name"] for i in all_idle[0]] if all_idle else []
    disabled = sorted(
        {i["name"] for cpu_idle in all_idle for i in cpu_idle if i["disabled"]},
        key=lambda n: idle_names.index(n) if n in idle_names else 99,
    )
    locked = bool(group_info) and all(
        len(g["scaling_min_khz"]) == 1
        and g["scaling_min_khz"] == g["scaling_max_khz"]
        and g["scaling_max_khz"][0] > 0
        for g in group_info
    )
    parts = [f"CPU governor {'/'.join(governors)}"] if governors else ["cpufreq unavailable"]
    if epps:
        parts.append(f"EPP {'/'.join(epps)}")
    if turbo is not None:
        parts.append("turbo on" if turbo else "turbo off")
    if group_info:
        if locked:
            parts.append(
                "locked at "
                + " / ".join(ghz(g["scaling_max_khz"][0]).replace(" GHz", "") for g in group_info)
                + " GHz ("
                + " / ".join(str(g["count"]) for g in group_info)
                + " threads)"
            )
        else:
            parts.append(
                "frequency range "
                + " / ".join(
                    f"{ghz(min(g['scaling_min_khz']))}–{ghz(max(g['scaling_max_khz']))} ({g['count']} threads)"
                    for g in group_info
                )
            )
    if disabled:
        parts.append(f"idle states {'/'.join(disabled)} off")
    elif idle_names:
        parts.append("all idle states enabled")
    return {
        "governors": governors,
        "epp": epps,
        "turbo": turbo,
        "frequency_locked": locked,
        "core_groups": group_info,
        "idle_states": idle_names,
        "idle_states_disabled": disabled,
        "summary": ", ".join(parts),
    }


class FreqSampler:
    """Samples every core's scaling_cur_freq while the timed launches run."""

    def __init__(self, interval: float = 0.25) -> None:
        import threading

        self.interval = interval
        self.samples: dict[str, list[int]] = {}
        self.top: dict[str, int] = {}
        for d in Path("/sys/devices/system/cpu").glob("cpu[0-9]*"):
            if (d / "cpufreq").is_dir():
                self.samples[d.name] = []
                self.top[d.name] = int(read_text(str(d / "cpufreq" / "cpuinfo_max_freq")) or 0)
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, daemon=True)

    def _run(self) -> None:
        while not self._stop.is_set():
            for cpu in self.samples:
                v = read_text(f"/sys/devices/system/cpu/{cpu}/cpufreq/scaling_cur_freq")
                if v.isdigit():
                    self.samples[cpu].append(int(v))
            self._stop.wait(self.interval)

    def start(self) -> None:
        self._thread.start()

    def stop(self) -> dict:
        self._stop.set()
        self._thread.join()
        groups: dict[int, list[int]] = {}
        for cpu, vals in self.samples.items():
            groups.setdefault(self.top[cpu], []).extend(vals)
        out = []
        for top, vals in sorted(groups.items(), reverse=True):
            if not vals:
                continue
            out.append(
                {
                    "cpuinfo_max_khz": top,
                    "samples": len(vals),
                    "min_khz": min(vals),
                    "median_khz": int(statistics.median(vals)),
                    "max_khz": max(vals),
                }
            )
        return {"interval_s": self.interval, "groups": out}


def os_release() -> dict:
    info = {}
    for line in read_text("/etc/os-release").splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            info[k] = v.strip().strip('"')
    return info


_SW_RENDERER_PREFIXES = ("llvmpipe", "softpipe", "swrast")
_SYSFS_GPU_DRIVERS = (
    "adreno",
    "panfrost",
    "panthor",
    "lima",
    "etnaviv",
    "v3d",
    "vc4",
    "amdgpu",
    "radeon",
    "i915",
    "xe",
    "nouveau",
    "nvidia",
    "pvrsrvkm",
    "mali",
    "asahi",
)


def _is_software_renderer(name: str) -> bool:
    return name.strip().lower().startswith(_SW_RENDERER_PREFIXES)


def detect_cpu(
    cpuinfo_text: str,
    lscpu_text: str,
    soc_machine: str,
    soc_id: str,
    dt_model: str = "",
    threads: int | None = None,
    sys_cpu: Path = Path("/sys/devices/system/cpu"),
) -> tuple[str, int, int]:
    """Return (cpu_name, physical_cores, logical_threads) across x86 and ARM."""
    cpu = "unknown CPU"
    for line in cpuinfo_text.splitlines():
        if line.startswith("model name"):
            cpu = line.split(":", 1)[1].strip()
            break
    if cpu == "unknown CPU":
        # Arm /proc/cpuinfo has no "model name" line; lscpu reads the core
        # name from the CPU ID registers or firmware, and the SoC driver
        # exposes the marketing name under /sys/devices/soc0.
        lscpu = {}
        for line in lscpu_text.splitlines():
            if ":" in line:
                k, v = line.split(":", 1)
                lscpu.setdefault(k.strip(), v.strip())
        core_name = lscpu.get("Model name", "")
        soc = soc_machine or dt_model or soc_id
        if soc and core_name and core_name not in soc and soc not in core_name:
            cpu = f"{soc} ({core_name})"
        else:
            cpu = soc or core_name or cpu

    if threads is None:
        threads = os.cpu_count() or 0
    cores_set = set()
    phys = core = None
    for line in cpuinfo_text.splitlines() + [""]:
        if line.startswith("physical id"):
            phys = line.split(":", 1)[1].strip()
        elif line.startswith("core id"):
            core = line.split(":", 1)[1].strip()
        elif not line.strip():
            if core is not None:
                cores_set.add((phys, core))
            phys = core = None
    if cores_set:
        cores = len(cores_set)
    else:
        # Arm /proc/cpuinfo lacks physical id / core id; sysfs core_cpus_list
        # or thread_siblings_list uniquely identifies each physical core even
        # when per-cluster core_id values repeat (e.g. Oryon clusters 0..2).
        topo_cores = set()
        for d in sorted(sys_cpu.glob("cpu[0-9]*"), key=lambda p: int(p.name[3:])):
            topo = d / "topology"
            if not topo.is_dir():
                continue
            siblings = read_text(str(topo / "core_cpus_list")) or read_text(str(topo / "thread_siblings_list"))
            if siblings:
                topo_cores.add(siblings)
        cores = len(topo_cores) or threads
    return cpu, cores, threads


def parse_gl_renderer(text: str, keys: tuple[str, ...]) -> tuple[str, str]:
    """Extract (hardware_renderer, software_renderer) from eglinfo/glxinfo output."""
    hw = sw = ""
    for line in text.splitlines():
        s = line.strip()
        for key in keys:
            if s.startswith(key):
                val = s.split(":", 1)[1].strip()
                if not val:
                    continue
                if _is_software_renderer(val):
                    sw = sw or val
                else:
                    hw = hw or val
                break
    return hw, sw


def parse_vulkan_gpu(text: str) -> tuple[str, str]:
    """Extract (hardware_gpu, software_gpu) from `vulkaninfo --summary` output."""
    devices: list[dict[str, str]] = []
    cur: dict[str, str] | None = None
    for line in text.splitlines():
        s = line.strip()
        if re.match(r"^GPU\d+:\s*$", s):
            cur = {}
            devices.append(cur)
        elif cur is not None and "=" in s:
            k, _, v = s.partition("=")
            cur[k.strip()] = v.strip()
    hw = sw = ""
    for dev in devices:
        name = dev.get("deviceName", "")
        if not name:
            continue
        drv = dev.get("driverInfo", "") or dev.get("driverName", "")
        label = f"{name} ({drv})" if drv and drv not in name else name
        dtype = dev.get("deviceType", "")
        if dtype == "PHYSICAL_DEVICE_TYPE_CPU" or _is_software_renderer(name):
            sw = sw or label
        else:
            hw = hw or label
    return hw, sw


def detect_gpu_from_sysfs(sys_class: Path = Path("/sys/class")) -> str:
    """Fall back to DRM/devfreq uevent metadata on PCI-less SoCs without GL/Vulkan CLI tools."""
    candidates = sorted((sys_class / "devfreq").glob("*/device/uevent")) + sorted(
        (sys_class / "drm").glob("card*/device/uevent")
    )
    for uevent in candidates:
        kv = {}
        for line in read_text(str(uevent)).splitlines():
            if "=" in line:
                k, _, v = line.partition("=")
                kv[k.strip()] = v.strip()
        drv = kv.get("DRIVER", "")
        if drv.lower() in _SYSFS_GPU_DRIVERS:
            compat = kv.get("OF_COMPATIBLE_0", "")
            return f"{compat} ({drv})" if compat else drv
    return ""


def detect_gpu(sys_class: Path = Path("/sys/class")) -> str:
    """Detect GPU model and driver across nvidia-smi, lspci, EGL/GLX, Vulkan, and sysfs."""
    smi = (
        capture(["nvidia-smi", "--query-gpu=name,driver_version", "--format=csv,noheader"])
        if shutil.which("nvidia-smi")
        else ""
    )
    if smi:
        name, _, drv = smi.splitlines()[0].partition(",")
        return f"{name.strip()} (driver {drv.strip()})" if drv.strip() else name.strip()
    for line in capture(["lspci"]).splitlines():
        if "VGA" in line or "3D controller" in line:
            return line.split(":", 2)[-1].strip()
    # No PCI display device on many Arm laptops, so lspci finds nothing.
    # Ask EGL/GLX/Vulkan for the active GPU and prefer hardware over llvmpipe.
    sw_fallback = ""
    for cmd, keys in (
        (
            ["eglinfo", "-B"],
            (
                "OpenGL ES profile renderer:",
                "OpenGL core profile renderer:",
                "OpenGL compatibility profile renderer:",
            ),
        ),
        (["glxinfo", "-B"], ("OpenGL renderer string:",)),
    ):
        if shutil.which(cmd[0]):
            hw, sw = parse_gl_renderer(capture(cmd), keys)
            if hw:
                return hw
            sw_fallback = sw_fallback or sw
    if shutil.which("vulkaninfo"):
        hw, sw = parse_vulkan_gpu(capture(["vulkaninfo", "--summary"]))
        if hw:
            return hw
        sw_fallback = sw_fallback or sw
    sysfs_gpu = detect_gpu_from_sysfs(sys_class)
    if sysfs_gpu:
        return sysfs_gpu
    return sw_fallback or "unknown GPU"


def detect_power_source(power_dir: Path = Path("/sys/class/power_supply")) -> str | None:
    """Return 'AC', 'battery', or None (desktop / unknown), ignoring device-scoped peripherals."""
    ac: bool | None = None
    entries = sorted(power_dir.glob("*")) if power_dir.is_dir() else []
    for p in entries:
        if read_text(str(p / "scope")) == "Device":
            continue
        # x86 laptops expose a "Mains" supply. Qualcomm laptops expose the
        # USB-C port (type "USB") with `online`; any non-battery system supply
        # that reports online counts as external power.
        ptype = read_text(str(p / "type"))
        online = read_text(str(p / "online"))
        if ptype != "Battery" and online in ("0", "1"):
            ac = bool(ac) or online == "1"
    if ac is None or ac is False:
        # Fall back to the battery state when no supply reported online.
        for p in entries:
            if read_text(str(p / "scope")) == "Device":
                continue
            if read_text(str(p / "type")) == "Battery":
                status = read_text(str(p / "status"))
                if status in ("Charging", "Full", "Not charging"):
                    ac = True
                elif status == "Discharging" and ac is None:
                    ac = False
    return None if ac is None else ("AC" if ac else "battery")


def collect_host(commit: str, launch_priority: str) -> dict:
    # Do not record serial numbers, hardware UUIDs, or personal names.
    cpuinfo_text = read_text("/proc/cpuinfo")
    lscpu_env = {**os.environ, "LC_ALL": "C"}
    lscpu_text = "" if "model name" in cpuinfo_text else capture(["lscpu"], env=lscpu_env)
    cpu, cores, threads = detect_cpu(
        cpuinfo_text,
        lscpu_text,
        read_text("/sys/devices/soc0/machine"),
        read_text("/sys/devices/soc0/soc_id"),
        read_text("/proc/device-tree/model").rstrip("\x00"),
    )
    ram_bytes = 0
    for line in read_text("/proc/meminfo").splitlines():
        if line.startswith("MemTotal:"):
            ram_bytes = int(line.split()[1]) * 1024
    gpu = detect_gpu()
    # OS drive: the block device under /
    disk_model, disk_bus, disk_media, disk_size = "unknown", "unknown", "SSD", 0
    src = capture(["findmnt", "-n", "-o", "SOURCE", "/"])
    pk = capture(["lsblk", "-n", "-d", "-o", "PKNAME", src]) if src else ""
    dev = pk.splitlines()[0].strip() if pk else ""
    if dev:
        disk_model = read_text(f"/sys/block/{dev}/device/model") or disk_model
        disk_bus = "NVMe" if dev.startswith("nvme") else "SATA"
        disk_media = "HDD" if read_text(f"/sys/block/{dev}/queue/rotational") == "1" else "SSD"
        try:
            disk_size = int(read_text(f"/sys/block/{dev}/size") or "0") * 512
        except ValueError:
            disk_size = 0
    rel = os_release()
    os_name = rel.get("NAME", "Linux")
    os_ver = rel.get("VERSION", "")
    base = {"noble": "24.04", "jammy": "22.04", "resolute": "26.04"}.get(
        rel.get("UBUNTU_CODENAME", ""), rel.get("UBUNTU_CODENAME", "")
    )
    kernel = platform.release()
    rustc = capture(["rustc", "--version"])
    cpu_power = cpu_power_state()
    power_plan = cpu_power["summary"]
    power_source = detect_power_source()

    display = ""
    for line in capture(["xrandr", "--current"]).splitlines():
        if "*" in line:
            parts = line.split()
            rate = next((x for x in parts[1:] if "*" in x), "").replace("*", "").replace("+", "")
            try:
                rate = f"{float(rate):.0f}"
            except ValueError:
                pass
            display = f"{parts[0]} @ {rate} Hz"
            break
    dpi = capture(["xrdb", "-query"])
    scale_pct = 100
    for line in dpi.splitlines():
        if line.startswith("Xft.dpi:"):
            try:
                scale_pct = int(round(float(line.split(":", 1)[1]) / 96 * 100))
            except ValueError:
                pass
    desktop = os.environ.get("XDG_CURRENT_DESKTOP", "") or "unknown desktop"
    session = os.environ.get("XDG_SESSION_TYPE", "x11")
    wm = ""
    for name in ("xfwm4", "mutter", "kwin_x11", "openbox", "marco", "muffin", "i3"):
        if run(["pgrep", "-x", name], stdout=subprocess.DEVNULL).returncode == 0:
            wm = name
            break
    compositor = ""
    if wm == "xfwm4":
        val = capture(["xfconf-query", "-c", "xfwm4", "-p", "/general/use_compositing"])
        compositor = "compositing on" if val == "true" else ("compositing off" if val == "false" else "")
    arch = "x86_64" if platform.machine() in ("x86_64", "AMD64") else platform.machine()
    run_date = datetime.now().astimezone().strftime("%Y-%m-%d")
    # MemTotal excludes firmware-reserved memory; report the installed size.
    ram_gib = math.ceil(ram_bytes / (1024 ** 3) / 4) * 4
    disk_gb = disk_size / (1000 ** 3) if disk_size else 0
    desktop_note = f"{desktop} on {session.upper() if session == 'x11' else session}" + (
        f" ({wm}" + (f", {compositor}" if compositor else "") + ")" if wm else ""
    )
    rust_ver = rustc.split()[1] if len(rustc.split()) > 1 else rustc
    fine = (
        f"{cpu} ({cores} cores / {threads} threads) · "
        f"{ram_gib:.0f} GB RAM · {gpu} · "
        f"OS drive {disk_model} ({disk_bus} {disk_media}"
        + (f", {disk_gb:,.0f} GB)" if disk_gb else ")")
        + f" · {os_name} {os_ver}"
        + (f" (Ubuntu {base} base)" if base else "")
        + f", kernel {kernel} ({arch}) · {desktop_note} · {power_plan} · "
        f"{display}, {scale_pct}% scale · Rust {rust_ver} · "
        f"built from commit {commit} · run {run_date}"
    )
    return {
        "cpu": cpu,
        "cores": cores,
        "threads": threads,
        "ram_bytes": ram_gib * 1024 ** 3,
        "mem_total_bytes": ram_bytes,
        "gpu": gpu,
        "os_disk": {
            "model": disk_model,
            "bus": disk_bus,
            "media": disk_media,
            "size_bytes": disk_size,
        },
        "os": os_name,
        "os_display_version": os_ver,
        "os_base": f"Ubuntu {base}" if base else None,
        "kernel": kernel,
        "arch": arch,
        "os_arch": arch,
        "desktop": desktop_note,
        "power_source": power_source,
        "power_plan": power_plan,
        "cpu_power": cpu_power,
        "display": display,
        "display_scale_percent": scale_pct,
        "rustc": rustc,
        "source_commit": commit,
        "run_date": run_date,
        "launch_priority": launch_priority,
        "fine_print": fine,
    }


def visible_windows() -> list[str]:
    """Other apps' top-level windows that are on screen (not minimized).

    A visible window that keeps repainting (a browser, an Electron app)
    competes with the timed apps for the GPU and the compositor; on the
    NVIDIA host one such window roughly doubled every time-to-window cell,
    so the run records what was on screen when it started.
    """
    out = []
    root = capture(["xprop", "-root", "_NET_CLIENT_LIST"])
    for wid in re.findall(r"0x[0-9a-f]+", root):
        props = capture(["xprop", "-id", wid, "_NET_WM_STATE", "_NET_WM_WINDOW_TYPE", "WM_CLASS"])
        if "_NET_WM_STATE_HIDDEN" in props:
            continue
        if re.search(r"_NET_WM_WINDOW_TYPE_(DOCK|DESKTOP)", props):
            continue
        m = re.search(r'WM_CLASS\(STRING\) = "[^"]*", "([^"]*)"', props)
        out.append(m.group(1) if m else wid)
    return out


def git_commit() -> str:
    return capture(["git", "-C", str(ROOT), "rev-parse", "--short=8", "HEAD"]) or "unknown"


def prove_launch_priority() -> str:
    """Check the launch condition every app inherits from the helper.

    The helper resets itself to SCHED_OTHER, nice 0, and I/O best-effort
    level 4 before each spawn. Raising priority back from a positive nice
    value needs privileges, so refuse to run when the parent is reniced.
    """
    compile_helper()
    info = helper_json(["priority"], timeout=10)
    if info.get("policy") != "SCHED_OTHER" or info.get("nice") != 0:
        die(
            f"launch condition is {info}; run the suite from a normal-priority shell "
            "(nice 0, SCHED_OTHER)"
        )
    return (
        f"{info['policy']}, nice {info['nice']}, I/O class {info['io_class']} "
        f"level {info['io_level']} (helper normalizes before each spawn; apps inherit it)"
    )


def memory_sample(pid: int) -> dict:
    def status(p: int) -> dict:
        vals = {}
        for line in read_text(f"/proc/{p}/status").splitlines():
            k, _, v = line.partition(":")
            parts = v.split()
            if parts and parts[0].isdigit():
                vals[k] = int(parts[0]) * 1024
        return vals

    st = status(pid)
    kids = descendants(pid)
    tree = st.get("VmRSS", 0)
    for k in kids:
        tree += status(k).get("VmRSS", 0)
    return {
        "working_set_bytes": st.get("VmRSS", 0),
        "peak_working_set_bytes": st.get("VmHWM", 0),
        "private_bytes": st.get("RssAnon", 0),
        "tree_working_set_bytes": tree,
        "child_count": len(kids),
    }


def descendants(pid: int) -> list[int]:
    by_parent: dict[int, list[int]] = {}
    for d in Path("/proc").iterdir():
        if not d.name.isdigit():
            continue
        stat = read_text(str(d / "stat"))
        if ")" not in stat:
            continue
        rest = stat.rsplit(")", 1)[1].split()
        if len(rest) > 1:
            by_parent.setdefault(int(rest[1]), []).append(int(d.name))
    out, stack = [], [pid]
    while stack:
        cur = stack.pop()
        for c in by_parent.get(cur, []):
            if c not in out:
                out.append(c)
                stack.append(c)
    return out


def targets() -> list[dict]:
    return [
        {
            "name": "native-gui",
            "note": "gui_widget_window example, gtk-backend feature (GTK4 controls)",
            "build_dir": ROOT,
            "build_args": [
                "build",
                "--release",
                "--example",
                "gui_widget_window",
                "--features",
                "gtk-backend",
            ],
            "exe": ROOT / "target" / "release" / "examples" / "gui_widget_window",
            "title": "Window widget example",
            "runtime": "none",
        },
        {
            # The same binary with the GTK backend's opt-in software renderer
            # (GTK's cairo renderer; GDK OpenGL and Vulkan off). Timed in the
            # same round-robin as every other row.
            "name": "native-gui software",
            "label": "native-gui (software)",
            "note": "gui_widget_window example with NATIVE_GUI_GTK_RENDERER=software (GTK cairo renderer, GDK OpenGL/Vulkan off)",
            "build_dir": ROOT,
            "build_args": [
                "build",
                "--release",
                "--example",
                "gui_widget_window",
                "--features",
                "gtk-backend",
            ],
            "exe": ROOT / "target" / "release" / "examples" / "gui_widget_window",
            "title": "Window widget example",
            "runtime": "none",
            "env": {"NATIVE_GUI_GTK_RENDERER": "software"},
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
            "note": "iced 0.14 minimal app (wgpu + tiny-skia features, plus the default x11/wayland window features)",
            "build_dir": ROOT / "scripts" / "benchmarks" / "apps" / "iced-min",
            # The manifest turns iced's default features off; on Linux the
            # windowing backends are default features, so add them back.
            "build_args": ["build", "--release", "--features", "iced/x11,iced/wayland"],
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
            "runtime": webkitgtk_runtime(),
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
            "note": "GPUI 0.2.2 (Zed, crates.io) minimal app (Blade / Vulkan renderer)",
            "build_dir": ROOT / "scripts" / "benchmarks" / "apps" / "gpui-min",
            "build_args": ["build", "--release"],
            "exe": ROOT / "scripts" / "benchmarks" / "apps" / "gpui-min" / "target" / "release" / "gpui-min",
            "title": "Benchmark Comparator",
            "runtime": "none",
        },
    ]


def measure_working_set(exe: Path, title: str, extra_args: list[str], also_children: bool, workdir: Path | None, env: dict[str, str] | None = None) -> dict | None:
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
    for k, v in (env or {}).items():
        cmd += ["--env", f"{k}={v}"]
    info = helper_json(cmd, timeout=30)
    pid = info.get("pid")
    if info.get("shown_ms") is None or not pid:
        if pid:
            stop_pid(pid)
        return None
    time.sleep(3)
    mem = memory_sample(pid)
    stop_pid(pid)
    return mem


def stop_pid(pid: int) -> None:
    kids = descendants(pid)
    for sig in (15, 9):
        for c in [pid, *kids]:
            try:
                os.kill(c, sig)
            except OSError:
                pass
        try:
            os.killpg(pid, sig)
        except OSError:
            pass
        deadline = time.time() + 1.5
        while sig == 15 and time.time() < deadline:
            if not Path(f"/proc/{pid}").exists() or "State:\tZ" in read_text(f"/proc/{pid}/status"):
                break
            time.sleep(0.02)
    time.sleep(0.2)


def webkitgtk_runtime() -> str:
    ver = capture(["pkg-config", "--modversion", "webkit2gtk-4.1"])
    return f"WebKitGTK {ver} (system library)" if ver else "WebKitGTK (system library)"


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
    for k, v in (job.get("env") or {}).items():
        cmd += ["--env", f"{k}={v}"]
    return helper_json(cmd, timeout=30)


def electron_paths() -> tuple[Path, Path]:
    app = ROOT / "scripts" / "benchmarks" / "apps" / "electron-min"
    exe = app / "node_modules" / "electron" / "dist" / "electron"
    return app, exe


def electron_args(exe: Path, app: Path) -> list[str]:
    sandbox = exe.parent / "chrome-sandbox"
    try:
        st = sandbox.stat()
        suid_root = st.st_uid == 0 and bool(st.st_mode & 0o4000)
    except OSError:
        suid_root = False
    userns_blocked = read_text("/proc/sys/kernel/apparmor_restrict_unprivileged_userns") == "1"
    if not suid_root and userns_blocked:
        return ["--no-sandbox", str(app)]
    return [str(app)]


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


def freq_line(host: dict) -> str:
    run = host.get("cpu_freq_during_run") or {}
    groups = run.get("groups") or []
    if not groups:
        return "not sampled"
    parts = []
    for g in groups:
        parts.append(
            f"cores with a {ghz(g['cpuinfo_max_khz'])} top clock read "
            f"{ghz(g['min_khz'])}–{ghz(g['max_khz'])} (median {ghz(g['median_khz'])})"
        )
    return (
        "; ".join(parts)
        + f" across {sum(g['samples'] for g in groups)} `scaling_cur_freq` reads, "
        f"every {run.get('interval_s', 0.25)} s on every core during the timed launches"
    )


def write_markdown(path: Path, rows: list[dict], web_rows: list[dict], host: dict, runs: int, warmup: int) -> None:
    def row_line(r: dict) -> str:
        if r.get("status") != "measured":
            return (
                f"| {r['name']} | {format_mib(r.get('size'))} | {r.get('status')} | "
                f"— | — | — | — | {r.get('note','')} |"
            )
        ttw = r["ttw"]
        ws = r["ws"]
        return (
            f"| {r['name']} | {format_mib(r['size'])} | {format_ms(ttw['median_ms'])} | "
            f"{ttw['p10_ms']:.1f} / {ttw['p90_ms']:.1f} ms (n={ttw['runs']}) | "
            f"{format_mib(ws['working_set_bytes'])} | {format_mib(ws['peak_working_set_bytes'])} | "
            f"{format_mib(ws['private_bytes'])} | {r['note']} |"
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
            f"window when WebKitGTK reports the page finished loading, so this is the "
            f"earliest point its content can be on screen."
        )
    arch_bits = []
    for r in rows + [w for w in web_rows if w.get("name") == "Electron" and w.get("status") == "measured"]:
        if r.get("pe_machine"):
            arch_bits.append(f"{r['name']} {r['pe_machine']}")
    arch_line = (
        "- **Executable architecture (ELF):** " + ", ".join(arch_bits) + "."
        if arch_bits
        else ""
    )
    peak_note = (
        " On this Linux lane, working set is the process resident set "
        "(`VmRSS` in `/proc/<pid>/status`, the closest match to a Windows "
        "working set: it counts shared library pages the process has mapped), "
        "sampled 3 s after the window appears. Peak is `VmHWM`, the high-water "
        "resident set up to that sample. Private (anonymous) is `RssAnon`: heap "
        "and other memory no other process can share. The gap between the two is "
        "mostly mapped shared libraries, including the GPU driver's GL or Vulkan "
        "libraries for every app that opens a GPU surface."
    )
    date_utc = datetime.now(timezone.utc).strftime("%Y-%m-%d %H:%M UTC")
    launch = host.get("launch_priority", "")
    lines = [
        "# Framework Comparison (Linux GTK4 / X11)",
        "",
        "Measured comparison evidence for `native-gui` against framework",
        "comparators on Linux. Every number was produced by",
        "`scripts/benchmarks/run_comparison_linux.py` on the host below; nothing here is",
        "estimated. Cells that could not be exercised say `not-run` and why.",
        "These cells are not comparable with the Windows or macOS lanes.",
        "",
        f"- **Date:** {date_utc}",
        f"- **Host:** {host['fine_print']}",
        f"- **Launch condition:** {launch}",
        f"- **CPU power:** {host.get('power_plan', '')}",
        f"- **Measured core clock:** {freq_line(host)}",
        "- **Other windows on screen at start:** "
        + (", ".join(host.get("visible_windows_at_start") or []) or "none (everything else minimized or closed)"),
        f"- **Protocol:** release builds; time-to-window = {runs} measured launches",
        f"  per framework after {warmup} discarded warm-up launches, run round-robin",
        "  across frameworks. A clock starts immediately before the process is",
        "  spawned and stops when the app's own titled top-level window is",
        "  viewable (mapped by the window manager). The helper",
        "  (`scripts/benchmarks/linux_time_launch.c`) waits on X events for new",
        "  top-level windows and rechecks at least every 1 ms; the owner comes from",
        "  `_NET_WM_PID` or the X-Resource extension. Every app runs on X11",
        "  (`GDK_BACKEND=x11`, `WINIT_UNIX_BACKEND=x11`).",
        "  Working set (resident set) is sampled 3 s after the window",
        "  is up (same delay as `scripts/measure_memory.sh`).",
        "- **Scope:** bare windows only (no widgets beyond a default window) so the",
        "  comparison isolates framework + runtime cost, not application work.",
        "",
        "## Results",
        "",
        "| Framework | Release exe | Time-to-window (median) | P10 / P90 | Working set | Peak working set | Private (anonymous) | Comparator app |",
        "|---|---|---|---|---|---|---|---|",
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
        "  includes runtime initialization (GL/Vulkan surface setup for",
        "  egui/iced/Slint/GPUI). The binaries are warm in the OS file cache after",
        "  the warm-up launches, so this is launch cost, not disk cost. Compare",
        "  medians together with the P10/P90 spread: a gap smaller than the spread",
        "  is a tie on this host.",
        "- **Webview caveat (Tauri, Electron):** both show their window before the web",
        "  content has loaded, so for them time-to-window counts a blank shell. The",
        "  native-gui window already has its real controls laid out and painted at that",
        "  moment. The Tauri page-loaded line above shows how much later its content",
        "  arrives.",
        "- **Working set / peak / private** are post-show samples of the *whole process*."
        + peak_note,
        "  Widget graphs are identical (empty windows), so this is the framework floor,",
        "  not an application budget.",
        "",
        "## Webview comparator cells",
        "",
        "Electron and a package-level Tauri cell use the same protocol pieces",
        f"(time-to-window = median of {runs} launches after {warmup} warm-ups; working set sampled 3 s",
        "after the window appears) but are reported separately: Electron ships an npm",
        "runtime plus an app payload rather than a single release exe, and the Tauri",
        "package cell on Windows is an NSIS installer, which this Linux lane does not produce.",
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
            f"| Electron launcher exe | {format_mib(electron['exe_bytes'])} | `electron` binary alone (the process the protocol launches) |",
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
        f"  {host.get('arch','x86_64')}); an installer/distributable would add packaging overhead",
        "  and is not measured here.",
        "- The Windows reports size a Tauri NSIS installer that excludes WebView2. This",
        "  Linux lane does not build a .deb or AppImage; Tauri here uses the system",
        "  WebKitGTK library, which is also not bundled in the release executable.",
        "- Electron's main-process working set is the protocol-parity number (same",
        "  sampling as the rows above); its process tree adds the Chromium children and",
        "  is the real runtime floor for judging the webview tax.",
        "",
        "## How to reproduce",
        "",
        "```sh",
        "# Linux: builds every comparator and rewrites the comparison-linux files",
        "python3 scripts/benchmarks/run_comparison_linux.py",
        "",
        "# re-measure without rebuilding",
        "python3 scripts/benchmarks/run_comparison_linux.py --skip-build",
        "",
        "# startup breakdown for native-gui and the GTK4 floor app",
        "python3 scripts/benchmarks/linux_startup_profile.py --out target/bench-linux/profile",
        "```",
        "",
        "Run it from a logged-in X11 desktop session (or XWayland) at normal priority,",
        "with other app windows minimized or closed: a window that keeps repainting",
        "competes for the GPU and the compositor. The report records the CPU governor,",
        "EPP, turbo and idle-state settings and samples every core's clock during the",
        "timed launches; it does not change them.",
        "The helper `scripts/benchmarks/linux_time_launch.c` is compiled on demand",
        "(`apt install build-essential libx11-dev libxres-dev`). Tauri needs",
        "`libwebkit2gtk-4.1-dev`; GPUI needs the xkbcommon, X11-xcb, fontconfig,",
        "and Vulkan headers. Electron runs with `--no-sandbox` when its",
        "`chrome-sandbox` helper is not setuid root and the kernel blocks",
        "unprivileged user namespaces.",
        "",
    ]
    path.write_text("\n".join(lines), encoding="utf-8", newline="\n")


def run_self_tests() -> int:
    """Exercise host-detection helpers with synthetic x86 and ARM fixtures."""
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)

        # 1. ARM CPU + repeating per-cluster core_id with unique core_cpus_list
        arm_sys_cpu = root / "arm_cpu"
        for idx in range(12):
            topo = arm_sys_cpu / f"cpu{idx}" / "topology"
            topo.mkdir(parents=True)
            (topo / "core_id").write_text(str(idx % 4), encoding="utf-8")
            (topo / "core_cpus_list").write_text(str(idx), encoding="utf-8")
            idle0 = arm_sys_cpu / f"cpu{idx}" / "cpuidle" / "state0"
            idle1 = arm_sys_cpu / f"cpu{idx}" / "cpuidle" / "state1"
            idle0.mkdir(parents=True)
            idle1.mkdir(parents=True)
            (idle0 / "name").write_text("WFI", encoding="utf-8")
            (idle0 / "disable").write_text("0", encoding="utf-8")
            (idle1 / "name").write_text("cpu-sleep-0", encoding="utf-8")
            (idle1 / "disable").write_text("0", encoding="utf-8")

        arm_cpuinfo = "\n".join(f"processor\t: {i}\nCPU part\t: 0x001\n" for i in range(12))
        arm_lscpu = "Architecture: aarch64\nVendor ID: Qualcomm\nModel name: Oryon\n"
        cpu, cores, threads = detect_cpu(
            arm_cpuinfo, arm_lscpu, "X1E80100", "555", "Lenovo Yoga Slim 7x", threads=12, sys_cpu=arm_sys_cpu
        )
        assert cpu == "X1E80100 (Oryon)", cpu
        assert (cores, threads) == (12, 12), (cores, threads)

        # ARM SMT: 4 threads sharing 2 core_cpus_list entries
        arm_smt = root / "arm_smt"
        for idx, sib in enumerate(("0,1", "0,1", "2,3", "2,3")):
            topo = arm_smt / f"cpu{idx}" / "topology"
            topo.mkdir(parents=True)
            (topo / "thread_siblings_list").write_text(sib, encoding="utf-8")
        _, smt_cores, smt_threads = detect_cpu("", "", "Neoverse-N2", "", threads=4, sys_cpu=arm_smt)
        assert (smt_cores, smt_threads) == (2, 4), (smt_cores, smt_threads)

        # x86 /proc/cpuinfo with physical id + core id
        x86_cpuinfo = (
            "processor\t: 0\nmodel name\t: Test x86\nphysical id\t: 0\ncore id\t: 0\n\n"
            "processor\t: 1\nmodel name\t: Test x86\nphysical id\t: 0\ncore id\t: 0\n\n"
            "processor\t: 2\nmodel name\t: Test x86\nphysical id\t: 0\ncore id\t: 1\n\n"
            "processor\t: 3\nmodel name\t: Test x86\nphysical id\t: 0\ncore id\t: 1\n\n"
        )
        x_cpu, x_cores, x_threads = detect_cpu(x86_cpuinfo, "", "", "", threads=4, sys_cpu=root / "none")
        assert x_cpu == "Test x86" and (x_cores, x_threads) == (2, 4), (x_cpu, x_cores, x_threads)

        # 2. cpu_power_state without cpufreq (ARM YogaCL case)
        arm_pwr = cpu_power_state(arm_sys_cpu)
        assert arm_pwr["frequency_locked"] is False, arm_pwr
        assert arm_pwr["governors"] == [], arm_pwr
        assert arm_pwr["idle_states"] == ["WFI", "cpu-sleep-0"], arm_pwr
        assert arm_pwr["summary"] == "cpufreq unavailable, all idle states enabled", arm_pwr

        # cpu_power_state with cpufreq + disabled idle state
        x86_sys_cpu = root / "x86_cpu"
        for idx in range(2):
            freq = x86_sys_cpu / f"cpu{idx}" / "cpufreq"
            freq.mkdir(parents=True)
            (freq / "scaling_governor").write_text("performance", encoding="utf-8")
            (freq / "energy_performance_preference").write_text("performance", encoding="utf-8")
            (freq / "scaling_min_freq").write_text("4000000", encoding="utf-8")
            (freq / "scaling_max_freq").write_text("4000000", encoding="utf-8")
            (freq / "cpuinfo_max_freq").write_text("4000000", encoding="utf-8")
            (freq / "base_frequency").write_text("3000000", encoding="utf-8")
            st0 = x86_sys_cpu / f"cpu{idx}" / "cpuidle" / "state0"
            st1 = x86_sys_cpu / f"cpu{idx}" / "cpuidle" / "state1"
            st0.mkdir(parents=True)
            st1.mkdir(parents=True)
            (st0 / "name").write_text("POLL", encoding="utf-8")
            (st0 / "disable").write_text("0", encoding="utf-8")
            (st1 / "name").write_text("C6", encoding="utf-8")
            (st1 / "disable").write_text("1", encoding="utf-8")
        pstate = x86_sys_cpu / "intel_pstate"
        pstate.mkdir()
        (pstate / "no_turbo").write_text("0", encoding="utf-8")
        x86_pwr = cpu_power_state(x86_sys_cpu)
        assert x86_pwr["frequency_locked"] is True, x86_pwr
        assert x86_pwr["summary"] == (
            "CPU governor performance, EPP performance, turbo on, "
            "locked at 4.0 GHz (2 threads), idle states C6 off"
        ), x86_pwr

        # 3. GPU parsing (EGL/GLX software vs hardware, Vulkan summary, sysfs)
        hw, sw = parse_gl_renderer(
            "OpenGL ES profile renderer: llvmpipe (LLVM 21.1)\n"
            "OpenGL ES profile renderer: Adreno X1-85\n",
            ("OpenGL ES profile renderer:",),
        )
        assert (hw, sw) == ("Adreno X1-85", "llvmpipe (LLVM 21.1)"), (hw, sw)

        vhw, vsw = parse_vulkan_gpu(
            "Devices:\n========\n"
            "GPU0:\n\tdeviceType = PHYSICAL_DEVICE_TYPE_CPU\n\tdeviceName = llvmpipe\n\tdriverInfo = Mesa 26.0.8\n"
            "GPU1:\n\tdeviceType = PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU\n\tdeviceName = Adreno X1-85\n\tdriverInfo = Mesa 26.0.8-1ubuntu0.3\n"
        )
        assert vhw == "Adreno X1-85 (Mesa 26.0.8-1ubuntu0.3)", (vhw, vsw)
        assert vsw == "llvmpipe (Mesa 26.0.8)", (vhw, vsw)

        sys_class = root / "sys_class"
        dpu = sys_class / "drm" / "card1" / "device"
        dpu.mkdir(parents=True)
        (dpu / "uevent").write_text("DRIVER=msm_dpu\nOF_COMPATIBLE_0=qcom,x1e80100-dpu\n", encoding="utf-8")
        gpu_dev = sys_class / "devfreq" / "3d00000.gpu" / "device"
        gpu_dev.mkdir(parents=True)
        (gpu_dev / "uevent").write_text("DRIVER=adreno\nOF_COMPATIBLE_0=qcom,adreno-43050c01\n", encoding="utf-8")
        assert detect_gpu_from_sysfs(sys_class) == "qcom,adreno-43050c01 (adreno)"

        # 4. AC power detection (Qualcomm USB-C AC, battery, and peripheral scope=Device)
        psu_ac = root / "psu_ac"
        for name, fields in (
            ("qcom-battmgr-ac", {"type": "Mains", "online": "0"}),
            ("qcom-battmgr-usb", {"type": "USB", "online": "1"}),
            ("qcom-battmgr-bat", {"type": "Battery", "status": "Not charging"}),
        ):
            d = psu_ac / name
            d.mkdir(parents=True)
            for k, v in fields.items():
                (d / k).write_text(v, encoding="utf-8")
        assert detect_power_source(psu_ac) == "AC"

        psu_bat = root / "psu_bat"
        for name, fields in (
            ("qcom-battmgr-ac", {"type": "Mains", "online": "0"}),
            ("qcom-battmgr-usb", {"type": "USB", "online": "0"}),
            ("qcom-battmgr-bat", {"type": "Battery", "status": "Discharging"}),
        ):
            d = psu_bat / name
            d.mkdir(parents=True)
            for k, v in fields.items():
                (d / k).write_text(v, encoding="utf-8")
        assert detect_power_source(psu_bat) == "battery"

        psu_dev = root / "psu_dev"
        d = psu_dev / "hid-mouse-battery"
        d.mkdir(parents=True)
        (d / "type").write_text("Battery", encoding="utf-8")
        (d / "scope").write_text("Device", encoding="utf-8")
        (d / "status").write_text("Charging", encoding="utf-8")
        assert detect_power_source(psu_dev) is None

    print("run_comparison_linux self-test: OK")
    return 0


def parse_args():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--runs", type=int, default=31)
    ap.add_argument("--warmup", type=int, default=3)
    ap.add_argument("--skip-build", action="store_true")
    ap.add_argument("--output-dir", type=Path, default=OUT_DEFAULT)
    ap.add_argument(
        "--target",
        default="",
        help="comma-separated subset of: native-gui,\"native-gui software\",egui,iced,tauri,slint,gpui,electron",
    )
    ap.add_argument(
        "--smoke",
        action="store_true",
        help="one measured launch and no warm-ups, for a protocol check only",
    )
    ap.add_argument(
        "--self-test",
        action="store_true",
        help="run offline host-detection unit tests and exit",
    )
    return ap.parse_args()


def main() -> int:
    args = parse_args()
    if args.self_test:
        return run_self_tests()
    if not sys.platform.startswith("linux"):
        die("run_comparison_linux.py only runs on Linux")
    if not os.environ.get("DISPLAY"):
        die("DISPLAY is unset; run from an X11 desktop session")
    # One window observer for every app: put GTK, winit, and GPUI on X11.
    os.environ["GDK_BACKEND"] = "x11"
    os.environ["WINIT_UNIX_BACKEND"] = "x11"
    os.environ.pop("WAYLAND_DISPLAY", None)
    runs = args.runs
    warmup = args.warmup
    if args.smoke:
        runs, warmup = 1, 0
    if runs < 1 or warmup < 0:
        die("--runs must be >= 1 and --warmup >= 0")

    os.chdir(ROOT)
    compile_helper()
    launch_priority = prove_launch_priority()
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
        ws = measure_working_set(exe, target["title"], [], False, exe.parent, target.get("env"))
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
                    "pe_machine": elf_arch(exe),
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
                "pe_machine": elf_arch(exe),
                "host": host,
            }
        )
        for extra in ("label", "env"):
            if target.get(extra):
                results[-1][extra] = target[extra]
        job = {
            "name": target["name"],
            "exe": exe,
            "args": [],
            "title": target["title"],
            "loaded_title": target.get("loaded_title"),
            "env": target.get("env"),
            "shown_samples": [],
            "loaded_samples": [],
        }
        timing_jobs.append(job)

    # Graphics-stack overrides inherited by every app (empty for a stock run).
    host["graphics_env"] = {
        k: os.environ[k]
        for k in sorted(os.environ)
        if k.startswith(("__EGL_", "__GLX_", "VK_DRIVER", "VK_ICD", "GSK_", "MESA_", "LIBGL_", "GDK_DEBUG", "GDK_DISABLE", "NATIVE_GUI_GTK_"))
    }
    on_screen = visible_windows()
    host["visible_windows_at_start"] = on_screen
    if on_screen:
        print(f"warning: other windows are on screen and may repaint during the run: {', '.join(on_screen)}")
    sampler = FreqSampler()
    sampler.start()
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
            e_args = electron_args(exe, app)
            ws = measure_working_set(exe, "Benchmark Comparator", e_args, True, app)
            job = {
                "name": "Electron",
                "exe": exe,
                "args": e_args,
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
                        "pe_machine": elf_arch(exe),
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
                        "pe_machine": elf_arch(exe),
                        "ttw": ttw,
                        "ws": ws,
                        "note": "electron npm runtime + minimal app (apps/electron-min)"
                        + (", run with --no-sandbox (chrome-sandbox is not setuid root and the kernel blocks unprivileged user namespaces)" if "--no-sandbox" in e_args else ""),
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
            "status": "not-run (NSIS installer is a Windows package; this lane does not build a .deb or AppImage cell)",
            "note": "package-level Tauri cell is documented on the Windows lane only",
            "host": host,
        }
    )

    host["cpu_freq_during_run"] = sampler.stop()
    out_dir: Path = args.output_dir
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "comparison-linux.json").write_text(
        json.dumps(results, indent=2) + "\n", encoding="utf-8"
    )
    (out_dir / "comparison-webview-linux.json").write_text(
        json.dumps(web_rows, indent=2) + "\n", encoding="utf-8"
    )
    write_markdown(out_dir / "comparison-linux.md", results, web_rows, host, runs, warmup)
    print(f"wrote {out_dir / 'comparison-linux.json'}")
    print(f"wrote {out_dir / 'comparison-linux.md'}")
    print(f"wrote {out_dir / 'comparison-webview-linux.json'}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except KeyboardInterrupt:
        die("interrupted", 130)
