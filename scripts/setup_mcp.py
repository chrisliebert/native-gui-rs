#!/usr/bin/env python3
"""Cross-platform MCP setup and health verification doctor.

Verifies that Model Context Protocol (MCP) servers configured in `.vscode/mcp.json`
are runnable on the current machine and operating system (Windows, Linux, macOS),
and can automatically install any missing prerequisites.

Usage:
    python scripts/setup_mcp.py          # check and test MCP servers
    python scripts/setup_mcp.py --install # install missing rust-analyzer / rust-analyzer-mcp
    python scripts/setup_mcp.py --json   # emit JSON status report

Exit codes:
    0: All MCP servers and prerequisites are operational.
    1: One or more prerequisites are missing or health checks failed.
    2: Usage or environmental error.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def check_cargo() -> tuple[bool, str]:
    cargo_bin = shutil.which("cargo")
    if not cargo_bin:
        return False, "cargo not found in PATH"
    try:
        res = subprocess.run([cargo_bin, "--version"], capture_output=True, text=True, timeout=10)
        if res.returncode == 0:
            return True, res.stdout.strip()
        return False, f"cargo --version failed: {res.stderr.strip()}"
    except Exception as exc:
        return False, f"cargo check error: {exc}"


def check_rust_analyzer() -> tuple[bool, str]:
    ra_bin = shutil.which("rust-analyzer")
    if not ra_bin:
        return False, "rust-analyzer not found in PATH"
    try:
        res = subprocess.run([ra_bin, "--version"], capture_output=True, text=True, timeout=10)
        if res.returncode == 0:
            return True, res.stdout.strip()
        return False, f"rust-analyzer --version failed: {res.stderr.strip()}"
    except Exception as exc:
        return False, f"rust-analyzer check error: {exc}"


def check_rust_analyzer_mcp() -> tuple[bool, str]:
    ra_mcp_bin = shutil.which("rust-analyzer-mcp")
    if not ra_mcp_bin:
        return False, "rust-analyzer-mcp not found in PATH (install with: cargo install rust-analyzer-mcp)"
    try:
        res = subprocess.run([ra_mcp_bin, "--version"], capture_output=True, text=True, timeout=10)
        if res.returncode == 0:
            return True, res.stdout.strip()
        return False, f"rust-analyzer-mcp --version failed: {res.stderr.strip()}"
    except Exception as exc:
        return False, f"rust-analyzer-mcp check error: {exc}"


def smoke_mcp_server(cmd: list[str], cwd: Path, server_name: str, timeout: float = 15.0) -> tuple[bool, str]:
    init_request = {
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "clientInfo": {"name": "setup_mcp_doctor", "version": "1.0"},
            "capabilities": {},
        },
    }
    raw_req = json.dumps(init_request) + "\n"
    try:
        proc = subprocess.Popen(
            cmd,
            cwd=str(cwd),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        stdout, stderr = proc.communicate(input=raw_req, timeout=timeout)
        proc.poll()
        for line in stdout.splitlines():
            line = line.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
                if msg.get("id") == 1 and "result" in msg:
                    srv_info = msg["result"].get("serverInfo", {})
                    name = srv_info.get("name", "")
                    version = srv_info.get("version", "")
                    return True, f"responded cleanly ({name} v{version})"
            except json.JSONDecodeError:
                continue
        err_hint = stderr.strip() if stderr else f"exit code {proc.returncode}"
        return False, f"failed to get valid initialize response: {err_hint}"
    except subprocess.TimeoutExpired:
        if 'proc' in locals():
            proc.kill()
        return False, f"timeout ({timeout}s) waiting for initialize response"
    except Exception as exc:
        return False, f"spawn error: {exc}"


def check_mcp_json_portability(mcp_path: Path) -> list[str]:
    issues: list[str] = []
    if not mcp_path.is_file():
        return [f"{mcp_path} not found"]
    try:
        data = json.loads(mcp_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return [f"Failed to parse {mcp_path}: {exc}"]

    servers = data.get("servers", {})
    if not isinstance(servers, dict) or not servers:
        return [f"{mcp_path} has no 'servers' object"]

    for name, cfg in servers.items():
        if not isinstance(cfg, dict):
            issues.append(f"server {name!r} is not an object")
            continue
        cmd = cfg.get("command", "")
        if not isinstance(cmd, str):
            issues.append(f"server {name!r} 'command' is not a string")
            continue
        # Disallow hardcoded Windows drive letters
        if len(cmd) > 1 and cmd[1] == ":" and cmd[0].isalpha():
            issues.append(f"server {name!r} has hardcoded Windows drive path in command: {cmd!r}")
        # Disallow hardcoded user home directories
        if cmd.startswith("/home/") or cmd.startswith("/Users/") or "\\Users\\" in cmd or "/Users/" in cmd:
            issues.append(f"server {name!r} has hardcoded home directory in command: {cmd!r}")
        # Disallow .exe extension in command for portability
        if cmd.lower().endswith(".exe"):
            issues.append(f"server {name!r} has hardcoded '.exe' in command: {cmd!r} (use bare name without .exe)")
        # Disallow unexpanded variables
        if "${userHome}" in cmd:
            issues.append(f"server {name!r} uses ${{userHome}} which may not expand portably across all hosts: {cmd!r}")

    return issues


def install_prerequisites() -> bool:
    all_ok = True
    # 1. rustup component add rust-analyzer if rust-analyzer missing
    ok, _ = check_rust_analyzer()
    if not ok:
        rustup_bin = shutil.which("rustup")
        if rustup_bin:
            print("Installing rust-analyzer component via rustup...")
            res = subprocess.run([rustup_bin, "component", "add", "rust-analyzer"])
            if res.returncode != 0:
                print("Failed to install rust-analyzer component via rustup", file=sys.stderr)
                all_ok = False
        else:
            print("rustup not found; cannot auto-install rust-analyzer component", file=sys.stderr)
            all_ok = False

    # 2. cargo install rust-analyzer-mcp if missing
    ok, _ = check_rust_analyzer_mcp()
    if not ok:
        cargo_bin = shutil.which("cargo")
        if cargo_bin:
            print("Installing rust-analyzer-mcp via cargo...")
            res = subprocess.run([cargo_bin, "install", "rust-analyzer-mcp"])
            if res.returncode != 0:
                print("Failed to install rust-analyzer-mcp via cargo", file=sys.stderr)
                all_ok = False
        else:
            print("cargo not found; cannot auto-install rust-analyzer-mcp", file=sys.stderr)
            all_ok = False

    return all_ok


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--install", action="store_true", help="Install missing rust components automatically")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    root = repo_root()
    mcp_json_path = root / ".vscode" / "mcp.json"

    if args.install:
        install_prerequisites()

    report: dict[str, object] = {
        "platform": sys.platform,
        "repo_root": str(root),
        "checks": {},
        "issues": [],
    }

    checks: dict[str, dict[str, object]] = {}

    # Check cargo
    cargo_ok, cargo_msg = check_cargo()
    checks["cargo"] = {"ok": cargo_ok, "detail": cargo_msg}

    # Check rust-analyzer
    ra_ok, ra_msg = check_rust_analyzer()
    checks["rust_analyzer"] = {"ok": ra_ok, "detail": ra_msg}

    # Check rust-analyzer-mcp
    ramcp_ok, ramcp_msg = check_rust_analyzer_mcp()
    checks["rust_analyzer_mcp"] = {"ok": ramcp_ok, "detail": ramcp_msg}

    # Check mcp.json portability
    port_issues = check_mcp_json_portability(mcp_json_path)
    checks["mcp_json_portability"] = {"ok": len(port_issues) == 0, "issues": port_issues}

    # Smoke test native-gui
    ng_smoke_ok, ng_smoke_msg = smoke_mcp_server(
        ["cargo", "run", "--quiet", "-p", "native-gui-mcp"],
        cwd=root,
        server_name="native-gui",
        timeout=20.0,
    )
    checks["smoke_native_gui"] = {"ok": ng_smoke_ok, "detail": ng_smoke_msg}

    # Smoke test rust-analyzer-mcp if installed
    if ramcp_ok:
        ra_smoke_ok, ra_smoke_msg = smoke_mcp_server(
            ["rust-analyzer-mcp"],
            cwd=root,
            server_name="rust-analyzer-mcp",
            timeout=10.0,
        )
    else:
        ra_smoke_ok = False
        ra_smoke_msg = "skipped: rust-analyzer-mcp binary is not installed in PATH"
    checks["smoke_rust_analyzer_mcp"] = {"ok": ra_smoke_ok, "detail": ra_smoke_msg}

    all_passed = (
        cargo_ok
        and ra_ok
        and ramcp_ok
        and len(port_issues) == 0
        and ng_smoke_ok
        and ra_smoke_ok
    )

    report["checks"] = checks
    report["all_passed"] = all_passed

    if args.json:
        print(json.dumps(report, indent=2))
        return 0 if all_passed else 1

    print("=== Native GUI MCP Health Check ===")
    print(f"Platform: {sys.platform}")
    print(f"Repo root: {root}")
    print()

    for name, res in checks.items():
        status = "[ OK ]" if res.get("ok") else "[FAIL]"
        detail = res.get("detail", "")
        issues = res.get("issues")
        if issues:
            detail = "; ".join(issues)
        print(f"{status} {name:25}: {detail}")

    print()
    if all_passed:
        print("All MCP servers are configured portably and operational!")
        return 0
    else:
        print("Some MCP checks failed. Run with --install to install missing components automatically.")
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
