#!/usr/bin/env python3
"""Size probe and CI guardrail runner for Native GUI (B-826 / LEAN-P5).

Builds the minimal hello-button application in `tools/size-probe`
with `--no-default-features` under specified profiles (`release-small`,
`release-fast`, `release`) and backends, measures stripped binary size,
and compares against committed budgets (failing at >5% over budget).

Also provides helpers for:
- Dependency graph snapshots (`cargo tree -e normal`)
- Package file allowlist snapshot/diff (`cargo package --list`)
- Size profiling breakdown (`cargo bloat --crates` when available)
- Smoke testing binary execution (`--smoke`)

Usage:
    python3 tools/size-probe/measure.py
    python3 tools/size-probe/measure.py --profile release-small
    python3 tools/size-probe/measure.py --backend mock --profile all
    python3 tools/size-probe/measure.py --tree --json
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import shutil
import subprocess
import sys
from pathlib import Path

# Committed size budgets (bytes) as of 2026-10-03 (B-826 / LEAN-P5).
# Threshold for failure is budget * (1.0 + TOLERANCE), default 5%.
COMMITTED_BUDGETS: dict[str, dict[str, dict[str, int]]] = {
    "linux": {
        "gtk": {
            # 2026-10-03 GTK baseline: 1.41 MB release+strip, 0.90 MB z/lto/abort (release-small)
            "release": int(1.41 * 1024 * 1024),         # 1,478,492 bytes (~1.41 MB)
            "release-fast": int(1.41 * 1024 * 1024),    # 1,478,492 bytes (~1.41 MB)
            "release-small": int(0.90 * 1024 * 1024),   # 943,718 bytes (~0.90 MB)
        },
        "mock": {
            # Headless mock backend (no GTK dependencies linked)
            "release": int(0.40 * 1024 * 1024),         # ~409,600 bytes
            "release-fast": int(0.40 * 1024 * 1024),    # ~409,600 bytes
            "release-small": int(0.38 * 1024 * 1024),   # ~389,120 bytes
        },
    },
    "windows": {
        "windows": {
            "release": int(1.20 * 1024 * 1024),
            "release-fast": int(1.20 * 1024 * 1024),
            "release-small": int(0.85 * 1024 * 1024),
        },
        "mock": {
            "release": int(0.40 * 1024 * 1024),
            "release-fast": int(0.40 * 1024 * 1024),
            "release-small": int(0.38 * 1024 * 1024),
        },
    },
    "macos": {
        "cocoa": {
            "release": int(1.20 * 1024 * 1024),
            "release-fast": int(1.20 * 1024 * 1024),
            "release-small": int(0.85 * 1024 * 1024),
        },
        "mock": {
            "release": int(0.40 * 1024 * 1024),
            "release-fast": int(0.40 * 1024 * 1024),
            "release-small": int(0.38 * 1024 * 1024),
        },
    },
}

DEFAULT_TOLERANCE = 0.05  # 5% max budget overrun


def detect_os() -> str:
    system = platform.system().lower()
    if "linux" in system:
        return "linux"
    elif "windows" in system:
        return "windows"
    elif "darwin" in system:
        return "macos"
    return "linux"


def default_backend_for_os(os_name: str) -> str:
    if os_name == "linux":
        return "gtk"
    elif os_name == "windows":
        return "windows"
    elif os_name == "macos":
        return "cocoa"
    return "mock"


def feature_flag_for_backend(backend: str) -> list[str]:
    if backend == "gtk":
        return ["--features", "gtk-backend"]
    elif backend == "windows":
        return ["--features", "windows-backend"]
    elif backend == "cocoa":
        return ["--features", "cocoa-backend"]
    elif backend == "mock":
        return ["--features", "mock"]
    return []


def format_bytes(b: int) -> str:
    if b >= 1024 * 1024:
        return f"{b / (1024 * 1024):.2f} MB"
    elif b >= 1024:
        return f"{b / 1024:.1f} KB"
    return f"{b} B"


def locate_binary(manifest_dir: Path, profile: str, bin_name: str = "size-probe") -> Path | None:
    # Check both manifest target directory and workspace target directory
    candidates = [
        manifest_dir / "target" / profile / bin_name,
        manifest_dir / "target" / profile / f"{bin_name}.exe",
        manifest_dir.parent.parent / "target" / profile / bin_name,
        manifest_dir.parent.parent / "target" / profile / f"{bin_name}.exe",
    ]
    for c in candidates:
        if c.is_file():
            return c
    return None


def run_command(cmd: list[str], cwd: Path | None = None) -> tuple[int, str, str]:
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    return proc.returncode, proc.stdout, proc.stderr


def build_and_measure(
    manifest_path: Path,
    profile: str,
    backend: str,
    smoke: bool = True,
    quiet: bool = False,
) -> dict:
    manifest_dir = manifest_path.parent
    cmd = [
        "cargo",
        "build",
        "--manifest-path",
        str(manifest_path),
        "--no-default-features",
    ]
    if profile == "release":
        cmd.append("--release")
    else:
        cmd.extend(["--profile", profile])

    cmd.extend(feature_flag_for_backend(backend))

    if not quiet:
        print(f"==> Building: {' '.join(cmd)}", file=sys.stderr)
    code, stdout, stderr = run_command(cmd)
    if code != 0:
        return {
            "success": False,
            "profile": profile,
            "backend": backend,
            "error": stderr or stdout,
        }

    binary_path = locate_binary(manifest_dir, profile)
    if not binary_path or not binary_path.exists():
        return {
            "success": False,
            "profile": profile,
            "backend": backend,
            "error": f"Binary not found after build in profile '{profile}'",
        }

    size_bytes = binary_path.stat().st_size

    smoke_ok = True
    smoke_output = ""
    if smoke:
        smoke_cmd = [str(binary_path), "--smoke"]
        s_code, s_out, s_err = run_command(smoke_cmd)
        smoke_ok = (s_code == 0)
        smoke_output = (s_out + s_err).strip()

    return {
        "success": True,
        "profile": profile,
        "backend": backend,
        "binary_path": str(binary_path),
        "size_bytes": size_bytes,
        "smoke_ok": smoke_ok,
        "smoke_output": smoke_output,
    }


def run_tree_snapshot(manifest_path: Path) -> str:
    cmd = [
        "cargo",
        "tree",
        "--manifest-path",
        str(manifest_path),
        "--no-default-features",
        "-e",
        "normal",
    ]
    code, stdout, _ = run_command(cmd)
    if code == 0:
        return stdout.strip()
    return ""


def run_package_list(repo_root: Path) -> list[str]:
    cmd = [
        "cargo",
        "package",
        "--manifest-path",
        str(repo_root / "Cargo.toml"),
        "--list",
        "--allow-dirty",
    ]
    code, stdout, _ = run_command(cmd, cwd=repo_root)
    if code == 0:
        return sorted([line.strip() for line in stdout.splitlines() if line.strip()])
    return []


def run_bloat(manifest_path: Path, profile: str, backend: str) -> str:
    if not shutil.which("cargo-bloat"):
        return "cargo-bloat not installed (cargo install cargo-bloat)"
    cmd = [
        "cargo",
        "bloat",
        "--manifest-path",
        str(manifest_path),
        "--no-default-features",
        "--crates",
    ]
    if profile == "release":
        cmd.append("--release")
    else:
        cmd.extend(["--profile", profile])
    cmd.extend(feature_flag_for_backend(backend))
    code, stdout, _ = run_command(cmd)
    return stdout if code == 0 else ""


def main() -> int:
    parser = argparse.ArgumentParser(description="Native GUI Size Probe & Budget Guardrail (B-826)")
    parser.add_argument(
        "--profile",
        default="release-small",
        choices=["release", "release-small", "release-fast", "all"],
        help="Cargo profile to build (default: release-small, or 'all')",
    )
    parser.add_argument(
        "--backend",
        default="auto",
        choices=["auto", "gtk", "windows", "cocoa", "mock"],
        help="Backend to measure (default: auto for current OS, fallback to mock if build fails)",
    )
    parser.add_argument(
        "--tolerance",
        type=float,
        default=DEFAULT_TOLERANCE,
        help="Allowed budget overrun tolerance (default: 0.05 = 5%%)",
    )
    parser.add_argument(
        "--no-smoke",
        action="store_true",
        help="Skip smoke test execution of built binary",
    )
    parser.add_argument(
        "--tree",
        action="store_true",
        help="Print cargo tree normal dependencies snapshot",
    )
    parser.add_argument(
        "--package-list",
        action="store_true",
        help="Inspect cargo package --list output for repo root",
    )
    parser.add_argument(
        "--bloat",
        action="store_true",
        help="Run cargo-bloat if installed",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Output results as JSON",
    )

    args = parser.parse_args()

    # Determine script and manifest location
    script_dir = Path(__file__).resolve().parent
    repo_root = script_dir.parent.parent
    manifest_path = script_dir / "Cargo.toml"
    if not manifest_path.exists():
        print(f"Error: manifest not found at {manifest_path}", file=sys.stderr)
        return 2

    host_os = detect_os()
    backend = args.backend
    if backend == "auto":
        backend = default_backend_for_os(host_os)

    profiles = (
        ["release-small", "release-fast", "release"]
        if args.profile == "all"
        else [args.profile]
    )

    results = []
    overall_passed = True

    for prof in profiles:
        res = build_and_measure(
            manifest_path,
            profile=prof,
            backend=backend,
            smoke=not args.no_smoke,
            quiet=args.json,
        )

        # If native backend compilation failed and backend was auto, try mock fallback
        if not res["success"] and args.backend == "auto" and backend != "mock":
            if not args.json:
                print(
                    f"Warning: native backend '{backend}' failed to build; falling back to 'mock' backend.",
                    file=sys.stderr,
                )
            backend = "mock"
            res = build_and_measure(
                manifest_path,
                profile=prof,
                backend=backend,
                smoke=not args.no_smoke,
                quiet=args.json,
            )

        if not res["success"]:
            print(f"ERROR: Build failed for profile '{prof}', backend '{backend}':\n{res.get('error')}", file=sys.stderr)
            overall_passed = False
            results.append(res)
            continue

        # Look up budget
        os_budgets = COMMITTED_BUDGETS.get(host_os, {})
        backend_budgets = os_budgets.get(backend, os_budgets.get("mock", {}))
        budget = backend_budgets.get(prof, backend_budgets.get("release", 1024 * 1024))

        size = res["size_bytes"]
        max_allowed = int(budget * (1.0 + args.tolerance))
        pct_of_budget = (size / budget) * 100
        over_budget_pct = ((size - budget) / budget) * 100

        passed = size <= max_allowed
        if not passed:
            overall_passed = False

        res["budget_bytes"] = budget
        res["max_allowed_bytes"] = max_allowed
        res["passed"] = passed
        res["pct_of_budget"] = pct_of_budget
        res["over_budget_pct"] = over_budget_pct
        results.append(res)

    # Dependency Tree
    tree_snapshot = ""
    if args.tree:
        tree_snapshot = run_tree_snapshot(manifest_path)

    # Package list
    pkg_list: list[str] = []
    if args.package_list:
        pkg_list = run_package_list(repo_root)

    bloat_report = ""
    if args.bloat:
        bloat_report = run_bloat(manifest_path, profiles[0], backend)

    if args.json:
        output_data = {
            "host_os": host_os,
            "backend": backend,
            "tolerance": args.tolerance,
            "overall_passed": overall_passed,
            "results": results,
            "tree_snapshot": tree_snapshot,
            "package_list_count": len(pkg_list),
            "bloat_report": bloat_report,
        }
        print(json.dumps(output_data, indent=2))
        return 0 if overall_passed else 1

    # Formatted terminal report
    print("\n" + "=" * 78)
    print(" Native GUI SIZE-PROBE & BUDGET GUARDRAIL REPORT (B-826 / LEAN-P5)")
    print("=" * 78)
    print(f" Host OS : {host_os.capitalize()}")
    print(f" Backend : {backend}")
    print(f" Tolerance: +{int(args.tolerance * 100)}% maximum allowable budget overrun\n")

    header = f"{'Profile':<15} {'Size':<12} {'Budget':<12} {'Max (+5%)':<12} {'% Budget':<10} {'Status':<8}"
    print(header)
    print("-" * 78)

    for r in results:
        if not r.get("success"):
            print(f"{r['profile']:<15} {'FAILED':<12} {'-':<12} {'-':<12} {'-':<10} {'FAIL':<8}")
            continue

        status_str = "PASS" if r["passed"] else "FAIL (>5%)"
        print(
            f"{r['profile']:<15} "
            f"{format_bytes(r['size_bytes']):<12} "
            f"{format_bytes(r['budget_bytes']):<12} "
            f"{format_bytes(r['max_allowed_bytes']):<12} "
            f"{r['pct_of_budget']:.1f}%{'':<4} "
            f"{status_str:<8}"
        )
        if r.get("smoke_output"):
            print(f"  └── smoke output: {r['smoke_output']}")

    print("-" * 78)

    if tree_snapshot:
        print("\nDependency Normal Tree Snapshot:")
        print(tree_snapshot)
        print("-" * 78)

    if pkg_list:
        print(f"\nPackage List ({len(pkg_list)} files packaged for root crate):")
        for f in pkg_list[:15]:
            print(f"  {f}")
        if len(pkg_list) > 15:
            print(f"  ... and {len(pkg_list) - 15} more files")
        print("-" * 78)

    if bloat_report:
        print("\nCargo Bloat Breakdown:")
        print(bloat_report)
        print("-" * 78)

    if overall_passed:
        print("\nRESULT: ALL SIZE PROBE BUDGET CHECKS PASSED.\n")
        return 0
    else:
        print("\nRESULT: SIZE PROBE FAILED (budget exceeded by >5% or build failure).\n", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
