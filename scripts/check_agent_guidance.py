#!/usr/bin/env python3
"""Agent verification-guidance wiring check (B-1445).

Coding agents in this repository find their rules through a handful of tracked
entry points: the always-on ``AGENTS.md`` files, the ``backlog-dev`` custom
agent, the ``.agents/skills`` workflows (mirrored to ``.github/skills`` and
kept identical by ``check_skill_parity.py``), the dispatch lane-brief template
and ``CONTRIBUTING.md``. The shared rules for closing work live in one place,
``docs/guides/agent-verification-contract.md``.

The rules only help if agents can reach them, so this check keeps the wiring
deterministic. It does not try to judge whether an agent obeyed them.

Errors fail the run:

1. the contract exists and keeps its required numbered sections (owning test
   target, expected values, visual evidence, platform honesty, flaky tests,
   book PDF checks, status, repository state, stop criteria, done report);
2. every entry point exists and links the contract by path;
3. every ``scripts/<file>`` that the contract or a root instruction file
   names in backticks exists, so a quoted command cannot silently rot.

Warnings (do not fail): ``scripts/<file>`` references in the other entry
points that no longer resolve.

Usage::

    python scripts/check_agent_guidance.py
    python scripts/check_agent_guidance.py --self-test
    python scripts/check_agent_guidance.py --json

Exit codes: 0 clean (warnings allowed), 1 issues found, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
from pathlib import Path

CONTRACT = "docs/guides/agent-verification-contract.md"

# Entry points agents actually load. `.github/skills/**` mirrors are covered
# by check_skill_parity.py (byte-identical), so only the canonical tree is listed.
ENTRY_POINTS: tuple[str, ...] = (
    "AGENTS.md",
    ".xgrok/AGENTS.md",
    ".github/agents/backlog-dev.agent.md",
    ".agents/skills/dev-cycle/SKILL.md",
    ".agents/skills/dispatch-wave/SKILL.md",
    ".agents/skills/dispatch-wave/assets/lane-brief-template.txt",
    ".agents/skills/gallery-review/SKILL.md",
    ".agents/skills/book-update/SKILL.md",
    ".agents/skills/test-matrix/SKILL.md",
    "CONTRIBUTING.md",
    "docs/guides/dev-cycle.md",
)

# Files whose `scripts/...` references are errors when they do not resolve.
STRICT_REFERENCES: tuple[str, ...] = (CONTRACT, "AGENTS.md")

# (section number, keyword that must appear in that "## N." heading)
REQUIRED_SECTIONS: tuple[tuple[int, str], ...] = (
    (1, "inventory"),
    (2, "owning test target"),
    (3, "expected value"),
    (4, "visual evidence"),
    (5, "platform honesty"),
    (6, "flaky"),
    (7, "book print"),
    (8, "status"),
    (9, "repository state"),
    (10, "stop"),
    (11, "done report"),
)

HEADING = re.compile(r"^##\s+(\d+)\.\s+(.*)$")
SCRIPT_REF = re.compile(r"`[^`]*?\bscripts/([A-Za-z0-9_.\-]+\.(?:py|sh|ps1))[^`]*`")


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def contract_issues(text: str) -> list[str]:
    headings: dict[int, str] = {}
    for line in text.splitlines():
        match = HEADING.match(line.strip())
        if match:
            headings[int(match.group(1))] = match.group(2).lower()
    issues = []
    for number, keyword in REQUIRED_SECTIONS:
        title = headings.get(number)
        if title is None or keyword not in title:
            issues.append(
                f"{CONTRACT}: missing section '## {number}.' about {keyword!r}"
                + (f" (found {title!r})" if title else "")
            )
    return issues


def script_refs(text: str) -> set[str]:
    names: set[str] = set()
    for match in SCRIPT_REF.finditer(text):
        names.add(match.group(1))
    return names


def collect_issues(root: Path) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    warnings: list[str] = []

    contract = root / CONTRACT
    if not contract.is_file():
        errors.append(f"{CONTRACT}: missing")
    else:
        errors.extend(contract_issues(contract.read_text(encoding="utf-8")))

    for rel in ENTRY_POINTS:
        path = root / rel
        if not path.is_file():
            errors.append(f"{rel}: entry point missing")
            continue
        if "agent-verification-contract.md" not in path.read_text(encoding="utf-8"):
            errors.append(f"{rel}: does not link {CONTRACT}")

    for rel in (CONTRACT, *ENTRY_POINTS):
        path = root / rel
        if not path.is_file():
            continue
        for name in sorted(script_refs(path.read_text(encoding="utf-8"))):
            if (root / "scripts" / name).is_file():
                continue
            message = f"{rel}: references missing scripts/{name}"
            (errors if rel in STRICT_REFERENCES else warnings).append(message)
    return errors, warnings


GOOD_CONTRACT = "# Contract\n\n" + "\n".join(
    f"## {number}. The {keyword} rules\n\nRun `python scripts/tool.py`.\n"
    for number, keyword in REQUIRED_SECTIONS
)


def _write(root: Path, rel: str, text: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def self_test() -> int:
    link = f"See [contract]({CONTRACT}).\n"
    with tempfile.TemporaryDirectory(prefix="agent-guidance-") as tmp:
        root = Path(tmp)
        _write(root, CONTRACT, GOOD_CONTRACT)
        _write(root, "scripts/tool.py", "")
        for rel in ENTRY_POINTS:
            _write(root, rel, link)
        errors, warnings = collect_issues(root)
        if errors or warnings:
            print(f"self-test failed: clean fixture reported {errors} {warnings}", file=sys.stderr)
            return 1

        # Drop a section, unlink an entry point, dangle a strict and a soft reference.
        _write(root, CONTRACT, GOOD_CONTRACT.replace("## 6. The flaky rules", "## 6. Misc"))
        _write(root, ".agents/skills/book-update/SKILL.md", "No link here.\n")
        _write(root, "AGENTS.md", link + "Run `python scripts/gone.py --x`.\n")
        _write(root, "CONTRIBUTING.md", link + "Run `bash scripts/old.sh`.\n")
        errors, warnings = collect_issues(root)
        joined = " | ".join(errors)
        for expected in (
            "'## 6.' about 'flaky'",
            "book-update/SKILL.md: does not link",
            "AGENTS.md: references missing scripts/gone.py",
        ):
            if expected not in joined:
                print(f"self-test failed: {expected!r} not in {errors}", file=sys.stderr)
                return 1
        if not any("scripts/old.sh" in warning for warning in warnings):
            print(f"self-test failed: soft reference not warned: {warnings}", file=sys.stderr)
            return 1
        if any("scripts/old.sh" in error for error in errors):
            print("self-test failed: soft reference escalated to an error", file=sys.stderr)
            return 1

        (root / CONTRACT).unlink()
        errors, _ = collect_issues(root)
        if f"{CONTRACT}: missing" not in errors:
            print(f"self-test failed: missing contract not reported: {errors}", file=sys.stderr)
            return 1
    print("agent guidance self-test: ok")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo-root", type=Path, default=None)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    root = (args.repo_root or repo_root()).resolve()
    if not root.is_dir():
        print(f"repo root not found: {root}", file=sys.stderr)
        return 2

    errors, warnings = collect_issues(root)
    if args.json:
        print(json.dumps({"repo_root": str(root), "errors": errors, "warnings": warnings}, indent=2))
    else:
        for warning in warnings:
            print(f"  warn: {warning}")
        for error in errors:
            print(f"  error: {error}")
    print(f"agent guidance: {len(errors)} error(s), {len(warnings)} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
