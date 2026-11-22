#!/usr/bin/env python3
"""Reproduce one published benchmark cell, or record why this host cannot.

The package is deliberately conservative:

* every immutable artifact and component source is re-hashed against the
  bundle manifest before anything is reported;
* the local host is compared with the bundle's declared host, and a mismatch
  produces a ``not-comparable`` record instead of a misleading rerun;
* the bundle's reproduction command is never executed unless ``--run`` is
  passed and the command is an allow-listed repository script;
* the evidence JSON records the environment, the hashes, the selected claim,
  and the exact outcome.

Usage:
    python3 scripts/benchmarks/publish/reproduce.py --bundle-id <id>
    python3 scripts/benchmarks/publish/reproduce.py --bundle-id <id> \
        --claim time-to-window --run --out target/reproduction.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

PUBLISH_DIR = Path(__file__).resolve().parent
REPO_ROOT = PUBLISH_DIR.parents[2]
sys.path.insert(0, str(PUBLISH_DIR))

import generate_public_page as pagegen  # noqa: E402

SCHEMA = "nrg-bench-reproduction/1"
NOT_COMPARABLE = 3
VERIFICATION_FAILED = 4

ARCH_ALIASES = {
    "x86_64": "x86_64",
    "amd64": "x86_64",
    "x64": "x86_64",
    "aarch64": "arm64",
    "arm64": "arm64",
}

OS_ALIASES = {
    "windows": "windows",
    "win32": "windows",
    "win11": "windows",
    "linux": "linux",
    "darwin": "macos",
    "macos": "macos",
}


def _normalize_arch(value: str) -> str:
    return ARCH_ALIASES.get(value.strip().lower(), value.strip().lower())


def _normalize_os(value: str) -> str:
    lowered = value.strip().lower()
    for key, normalized in OS_ALIASES.items():
        if lowered.startswith(key):
            return normalized
    return lowered


def _local_environment() -> dict[str, Any]:
    try:
        load = list(os.getloadavg())
    except (OSError, AttributeError):
        load = []
    try:
        git_rev = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=REPO_ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        git_rev = None
    return {
        "os": platform.system(),
        "arch": platform.machine(),
        "normalized_os": _normalize_os(platform.system()),
        "normalized_arch": _normalize_arch(platform.machine()),
        "release": platform.release(),
        "python": platform.python_version(),
        "cpu_count": os.cpu_count(),
        "load_average": load,
        "quiesced": False,
        "git_rev": git_rev,
    }


def _comparability(bundle_host: dict[str, Any], local: dict[str, Any]) -> dict[str, Any]:
    reasons: list[str] = []
    bundle_os = _normalize_os(str(bundle_host.get("os", "")))
    bundle_arch = _normalize_arch(str(bundle_host.get("arch", "")))
    if bundle_os != local["normalized_os"]:
        reasons.append(
            f"operating system differs: bundle={bundle_os} local={local['normalized_os']}"
        )
    if bundle_arch != local["normalized_arch"]:
        reasons.append(
            f"architecture differs: bundle={bundle_arch} local={local['normalized_arch']}"
        )
    if not bundle_host.get("quiesced", False):
        reasons.append("bundle host was not recorded as quiesced")
    return {"comparable": not reasons, "reasons": reasons}


def _select_claim(bundle: pagegen.Bundle, selector: str | None) -> pagegen.Claim | None:
    if selector:
        lowered = selector.lower()
        matches = [
            claim
            for claim in bundle.claims
            if lowered in claim.metric.lower() or lowered in claim.claim_id.lower()
        ]
        return matches[0] if matches else None
    for metric in ("time-to-window (median)", "runtime payload size"):
        for claim in bundle.claims:
            if claim.metric == metric:
                return claim
    return bundle.claims[0] if bundle.claims else None


def _allowed_command(command: str) -> bool:
    return command.strip().startswith("scripts/benchmarks/")


def reproduce(
    repo_root: Path,
    bundle_id: str,
    selector: str | None,
    run: bool,
    out: Path,
) -> int:
    page = pagegen.build_page(repo_root)
    bundle = next((item for item in page.bundles if item.bundle_id == bundle_id), None)
    if bundle is None:
        known = ", ".join(item.bundle_id for item in page.bundles)
        raise SystemExit(f"unknown bundle {bundle_id!r}; known: {known}")

    claim = _select_claim(bundle, selector)
    if claim is None:
        raise SystemExit(f"no claim matching {selector!r} in {bundle_id}")

    raw_bundle = json.loads((bundle.bundle_dir / "bundle.json").read_text(encoding="utf-8"))
    reproduction = raw_bundle.get("reproduction", {})
    command = str(reproduction.get("command", ""))
    local = _local_environment()
    comparability = _comparability(bundle.host, local)

    result: dict[str, Any] = {
        "schema": SCHEMA,
        "generated_at": datetime.now(timezone.utc).isoformat(),
        "bundle_id": bundle.bundle_id,
        "claim": {
            "id": claim.claim_id,
            "framework": claim.framework,
            "metric": claim.metric,
            "value": claim.value,
            "interval": claim.interval,
            "raw_link": claim.raw_link,
        },
        "bundle_host": bundle.host,
        "local_environment": local,
        "artifacts_verified": not bundle.component_drift,
        "component_drift": [
            {"component": drift["component"], "message": drift["message"]}
            for drift in bundle.component_drift
        ],
        "comparability": comparability,
        "reproduction_command": command,
        "ran_command": False,
        "exit_code": None,
    }

    exit_code = 0
    if not bundle.artifact_hashes:
        result["result"] = "verification-failed"
        result["reason"] = "bundle has no verified artifact hashes"
        exit_code = VERIFICATION_FAILED
    elif not comparability["comparable"]:
        result["result"] = "not-comparable"
        result["reason"] = "; ".join(comparability["reasons"])
        exit_code = NOT_COMPARABLE
    elif run:
        if not _allowed_command(command):
            result["result"] = "refused"
            result["reason"] = f"reproduction command is not allow-listed: {command!r}"
            exit_code = VERIFICATION_FAILED
        else:
            completed = subprocess.run(
                command,
                cwd=repo_root,
                shell=True,
                check=False,
                capture_output=True,
                text=True,
            )
            result["ran_command"] = True
            result["exit_code"] = completed.returncode
            result["stdout_tail"] = completed.stdout[-4000:]
            result["stderr_tail"] = completed.stderr[-4000:]
            result["result"] = "reproduced" if completed.returncode == 0 else "failed"
            exit_code = 0 if completed.returncode == 0 else 1
    else:
        result["result"] = "verified-only"
        result["reason"] = "host matches; pass --run to execute the reproduction command"

    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(f"reproduction: {result['result']} -> {out}")
    if result.get("reason"):
        print(f"reason: {result['reason']}")
    return exit_code


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo-root", default=str(REPO_ROOT))
    parser.add_argument("--bundle-id", required=True)
    parser.add_argument("--claim", default=None)
    parser.add_argument("--run", action="store_true")
    parser.add_argument("--out", default="target/reproduction/reproduction.json")
    args = parser.parse_args(argv)
    root = Path(args.repo_root).resolve()
    out = Path(args.out)
    if not out.is_absolute():
        out = root / out
    return reproduce(root, args.bundle_id, args.claim, args.run, out)


if __name__ == "__main__":
    raise SystemExit(main())
