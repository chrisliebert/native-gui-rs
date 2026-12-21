#!/usr/bin/env python3
"""One-command hygiene entry point.

The repository's fast, dependency-free documentation and customization
checkers are scattered across `scripts/`, and CI runs each as its own step for
clear failure attribution. This wrapper gives humans and agents a single entry
point that runs the same set locally (or through the `hygiene_all` MCP lane):

    python scripts/check_all.py                 # every checker
    python scripts/check_all.py --list          # ids and commands
    python scripts/check_all.py --only backlog  # one or more ids
    python scripts/check_all.py --json

CI keeps the per-checker steps; this wrapper is the local/agent convenience and
is not meant to duplicate them in the pipeline.

Usage / exit codes: 0 all selected checks passed, 1 a check failed or could not
run, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

# (id, script, extra args, description)
CHECKS: tuple[tuple[str, str, tuple[str, ...], str], ...] = (
    ("backlog", "check_backlog.py", (), "Backlog table hygiene"),
    ("backlog_self_test", "check_backlog_test.py", (), "Backlog checker fixtures"),
    ("planning_dir_self_test", "planning_dir.py", ("--self-test",), "Planning dir resolver fixtures"),
    (
        "report_issue_resolution_self_test",
        "report_issue_resolution.py",
        ("--self-test",),
        "GitHub issue resolution reporter fixtures",
    ),
    ("mojibake", "check_mojibake.py", (), "Documentation encoding"),
    ("mojibake_self_test", "check_mojibake.py", ("--self-test",), "Mojibake fixtures"),
    ("claims", "check_claims.py", (), "Claim-to-evidence ledger"),
    ("claims_self_test", "check_claims.py", ("--self-test",), "Claim ledger fixtures"),
    ("corruption", "check_corruption.py", (), "Placeholder-content corruption"),
    ("corruption_self_test", "check_corruption.py", ("--self-test",), "Corruption checker fixtures"),
    ("content_shrink", "check_content_shrink.py", (), "Content-mass shrink guard"),
    (
        "content_shrink_self_test",
        "check_content_shrink.py",
        ("--self-test",),
        "Content-shrink checker fixtures",
    ),
    (
        "recover_worktree_self_test",
        "recover_worktree.py",
        ("--self-test",),
        "Content-recovery tool fixtures",
    ),
    (
        "archive_backlog_self_test",
        "archive_backlog_done.py",
        ("--self-test",),
        "Backlog archive tool fixtures",
    ),
    ("go_live_self_test", "go_live_status.py", ("--self-test",), "Go-live status fixtures"),
    ("skill_parity", "check_skill_parity.py", (), "Skill-tree parity and frontmatter"),
    ("skill_parity_self_test", "check_skill_parity.py", ("--self-test",), "Skill parity fixtures"),
    ("skill_parity_fixtures", "check_skill_parity_test.py", (), "Skill parity fixture suite"),
    (
        "agent_customization",
        "check_agent_customization.py",
        (),
        "Custom agents and instructions",
    ),
    (
        "agent_customization_self_test",
        "check_agent_customization.py",
        ("--self-test",),
        "Customization lint fixtures",
    ),
    (
        "agent_customization_fixtures",
        "check_agent_customization_test.py",
        (),
        "Customization fixture suite",
    ),
    ("agent_guidance", "check_agent_guidance.py", (), "Agent verification-contract wiring"),
    (
        "agent_guidance_self_test",
        "check_agent_guidance.py",
        ("--self-test",),
        "Agent guidance fixtures",
    ),
    ("safety_comments", "check_safety_comments.py", (), "Backend SAFETY comments (all backends)"),
    (
        "safety_comments_gtk",
        "check_safety_comments.py",
        ("--backend", "gtk"),
        "Gtk SAFETY comments",
    ),
    (
        "safety_comments_win32",
        "check_safety_comments.py",
        ("--backend", "win32"),
        "Win32 SAFETY comments",
    ),
    ("example_coverage", "check_example_coverage.py", (), "Example twin coverage"),
    ("crate_docs", "sync_crate_docs.py", ("--check",), "Packaged guides match docs/"),
    ("crate_docs_self_test", "sync_crate_docs.py", ("--self-test",), "Packaged guide link rewriting fixtures"),
    (
        "visual_glitches_self_test",
        "audit_visual_glitches.py",
        ("--self-test",),
        "Visual glitch heuristic fixtures",
    ),
    (
        "inspect_screenshots_self_test",
        "inspect_screenshots.py",
        ("--self-test",),
        "Screenshot inspection and regression detector fixtures",
    ),
)

PER_CHECK_TIMEOUT_SECS = 600


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def check_ids() -> list[str]:
    return [check[0] for check in CHECKS]


def select(only: list[str] | None) -> list[tuple[str, str, tuple[str, ...], str]]:
    """The checks to run; unknown ids raise ValueError."""
    if not only:
        return list(CHECKS)
    known = {check[0] for check in CHECKS}
    unknown = [name for name in only if name not in known]
    if unknown:
        raise ValueError(f"unknown check id(s): {', '.join(sorted(unknown))}")
    wanted = set(only)
    return [check for check in CHECKS if check[0] in wanted]


def table_issues(root: Path) -> list[str]:
    """Structural problems with the check table (used by --self-test)."""
    issues: list[str] = []
    seen: set[str] = set()
    for check_id, script, _args, _description in CHECKS:
        if check_id in seen:
            issues.append(f"duplicate check id: {check_id}")
        seen.add(check_id)
        if not (root / "scripts" / script).is_file():
            issues.append(f"{check_id}: missing scripts/{script}")
    return issues


def run_checks(root: Path, checks: list[tuple[str, str, tuple[str, ...], str]]) -> dict:
    results = []
    for check_id, script, extra_args, description in checks:
        command = [sys.executable, f"scripts/{script}", *extra_args]
        started = time.monotonic()
        try:
            completed = subprocess.run(
                command,
                cwd=root,
                capture_output=True,
                text=True,
                timeout=PER_CHECK_TIMEOUT_SECS,
            )
            status = "passed" if completed.returncode == 0 else "failed"
            detail = (completed.stdout + completed.stderr).strip().splitlines()
        except subprocess.TimeoutExpired:
            status = "timeout"
            detail = [f"timed out after {PER_CHECK_TIMEOUT_SECS}s"]
        results.append(
            {
                "id": check_id,
                "description": description,
                "status": status,
                "duration_ms": int((time.monotonic() - started) * 1000),
                "last_line": detail[-1] if detail else "",
            }
        )
    return {"checks": results}


def self_test() -> int:
    issues = table_issues(repo_root())
    if issues:
        for issue in issues:
            print(f"  error: {issue}", file=sys.stderr)
        return 1
    try:
        select(["backlog"])
        select(None)
    except ValueError as error:  # pragma: no cover - defensive
        print(f"self-test failed: {error}", file=sys.stderr)
        return 1
    try:
        select(["no_such_check"])
    except ValueError:
        pass
    else:
        print("self-test failed: unknown id was accepted", file=sys.stderr)
        return 1
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo-root", type=Path, default=None)
    parser.add_argument("--list", action="store_true", help="print the check table and exit")
    parser.add_argument("--only", action="append", metavar="ID", help="run only this check (repeatable)")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    root = (args.repo_root or repo_root()).resolve()
    if not root.is_dir():
        print(f"repo root not found: {root}", file=sys.stderr)
        return 2

    if args.self_test:
        return self_test()

    if args.list:
        for check_id, script, extra_args, description in CHECKS:
            suffix = f" {' '.join(extra_args)}" if extra_args else ""
            print(f"{check_id:<32} python scripts/{script}{suffix}  # {description}")
        return 0

    try:
        checks = select(args.only)
    except ValueError as error:
        print(str(error), file=sys.stderr)
        return 2

    report = run_checks(root, checks)
    failures = [check for check in report["checks"] if check["status"] != "passed"]
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for check in report["checks"]:
            marker = "ok " if check["status"] == "passed" else "FAIL"
            print(f"[{marker}] {check['id']:<30} {check['duration_ms']:>6} ms  {check['last_line']}")
    print(f"hygiene: {len(checks) - len(failures)}/{len(checks)} check(s) passed")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
