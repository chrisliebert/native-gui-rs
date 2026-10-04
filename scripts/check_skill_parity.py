#!/usr/bin/env python3
"""Skill-tree parity checker (B-849).

The repository keeps every agent skill in two trees::

    .agents/skills/<name>/SKILL.md   # runtime-discovered copy
    .github/skills/<name>/SKILL.md   # GitHub-facing mirror

VS Code discovers skills under both roots, but the runtime enumerates
``.agents/skills`` — so when the two drift, agents silently follow whichever
copy wins, and stale guidance is loaded. This checker makes the mirror
deterministic:

1. Both roots exist and hold the same relative file set (recursively, so
   ``SKILL.md`` and bundled ``assets/`` are both covered).
2. Every file is byte-identical between the two trees.
3. Every ``SKILL.md`` carries leading YAML frontmatter with a ``name`` equal to
   its folder name and a non-empty ``description`` — the two silent-failure
   modes documented by the VS Code agent-customization guidance. Tabs in
   frontmatter are rejected for the same reason.

Usage::

    python scripts/check_skill_parity.py
    python scripts/check_skill_parity.py --fix        # make .github match .agents
    python scripts/check_skill_parity.py --self-test  # run inline fixtures
    python scripts/check_skill_parity.py --json

Exit codes: 0 clean, 1 issues found, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import sys
from pathlib import Path

CANONICAL = Path(".agents") / "skills"
MIRROR = Path(".github") / "skills"

REQUIRED_FRONTMATTER_KEYS = ("name", "description")


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def skill_files(root: Path) -> dict[str, Path]:
    """Every file under ``root`` as ``relative POSIX path -> absolute path``."""
    files: dict[str, Path] = {}
    if not root.is_dir():
        return files
    for path in sorted(root.rglob("*")):
        if path.is_file():
            files[path.relative_to(root).as_posix()] = path
    return files


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def frontmatter_issues(skill_md: Path, folder: str) -> list[str]:
    """Frontmatter problems for one ``SKILL.md`` (empty means valid)."""
    label = skill_md.as_posix()
    text = skill_md.read_text(encoding="utf-8")
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return [f"{label}: missing leading YAML frontmatter (--- block)"]

    end = None
    for index, line in enumerate(lines[1:], start=1):
        if line.strip() == "---":
            end = index
            break
    if end is None:
        return [f"{label}: unterminated YAML frontmatter (no closing ---)"]

    block = lines[1:end]
    issues: list[str] = []
    values: dict[str, str] = {}
    for line in block:
        if "\t" in line:
            issues.append(f"{label}: tab character in frontmatter (use spaces)")
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if ":" not in stripped or stripped.startswith("-"):
            continue
        key, _, value = stripped.partition(":")
        values[key.strip()] = value.strip().strip("'\"")

    for key in REQUIRED_FRONTMATTER_KEYS:
        if not values.get(key):
            issues.append(f"{label}: frontmatter is missing a non-empty '{key}'")

    name = values.get("name", "")
    if name and name != folder:
        issues.append(
            f"{label}: frontmatter name '{name}' != folder name '{folder}'"
        )
    return issues


def frontmatter_issues_in_root(root: Path) -> list[str]:
    issues: list[str] = []
    if not root.is_dir():
        return issues
    for skill_md in sorted(root.glob("*/SKILL.md")):
        issues.extend(frontmatter_issues(skill_md, skill_md.parent.name))
    return issues


def parity_issues(canonical: Path, mirror: Path) -> list[str]:
    issues: list[str] = []
    canonical_files = skill_files(canonical)
    mirror_files = skill_files(mirror)

    for rel in sorted(set(canonical_files) - set(mirror_files)):
        issues.append(f"missing in {mirror.as_posix()}: {rel}")
    for rel in sorted(set(mirror_files) - set(canonical_files)):
        issues.append(f"only in {mirror.as_posix()}: {rel}")
    for rel in sorted(set(canonical_files) & set(mirror_files)):
        if digest(canonical_files[rel]) != digest(mirror_files[rel]):
            issues.append(f"content differs: {rel}")
    return issues


def collect_issues(root: Path) -> list[str]:
    issues: list[str] = []
    canonical = root / CANONICAL
    mirror = root / MIRROR
    if not canonical.is_dir():
        issues.append(f"{CANONICAL.as_posix()}: directory not found under {root}")
    if not mirror.is_dir():
        issues.append(f"{MIRROR.as_posix()}: directory not found under {root}")
    if canonical.is_dir() and mirror.is_dir():
        issues.extend(parity_issues(canonical, mirror))
    issues.extend(frontmatter_issues_in_root(canonical))
    issues.extend(frontmatter_issues_in_root(mirror))
    return issues


def apply_fix(root: Path) -> list[str]:
    """Make the mirror equal the canonical tree; returns the actions taken."""
    canonical = root / CANONICAL
    mirror = root / MIRROR
    if not canonical.is_dir():
        raise FileNotFoundError(f"{canonical} is missing; nothing to copy from")
    actions: list[str] = []
    for rel, source in skill_files(canonical).items():
        target = mirror / rel
        if not target.is_file() or digest(source) != digest(target):
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
            actions.append(f"copied {rel}")
    for rel in sorted(set(skill_files(mirror)) - set(skill_files(canonical))):
        (mirror / rel).unlink()
        actions.append(f"removed stray {rel}")
    return actions


def self_test() -> int:
    import tempfile

    with tempfile.TemporaryDirectory(prefix="skill-parity-") as tmp:
        root = Path(tmp)
        good = root / CANONICAL / "demo" / "SKILL.md"
        good.parent.mkdir(parents=True)
        good.write_text(
            "---\nname: demo\ndescription: 'Use when demoing.'\n---\n\n# Demo\n",
            encoding="utf-8",
        )
        mirror = root / MIRROR / "demo" / "SKILL.md"
        mirror.parent.mkdir(parents=True)
        shutil.copyfile(good, mirror)
        if collect_issues(root):
            print("self-test failed: identical fixture reported issues", file=sys.stderr)
            return 1

        # Drift the mirror and break its frontmatter: both must be reported.
        mirror.write_text("---\nname: other\n---\n\n# Demo\n", encoding="utf-8")
        issues = collect_issues(root)
        if not any("content differs" in issue for issue in issues):
            print("self-test failed: drift not detected", file=sys.stderr)
            return 1
        if not any("folder name" in issue for issue in issues):
            print("self-test failed: name mismatch not detected", file=sys.stderr)
            return 1
        if not any("description" in issue for issue in issues):
            print("self-test failed: missing description not detected", file=sys.stderr)
            return 1

        # --fix restores parity and stays idempotent.
        apply_fix(root)
        if collect_issues(root):
            print("self-test failed: --fix did not restore parity", file=sys.stderr)
            return 1
        if apply_fix(root):
            print("self-test failed: --fix is not idempotent", file=sys.stderr)
            return 1
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo-root", type=Path, default=None)
    parser.add_argument(
        "--fix",
        action="store_true",
        help="make .github/skills equal .agents/skills, then re-check",
    )
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    root = (args.repo_root or repo_root()).resolve()
    if not root.is_dir():
        print(f"repo root not found: {root}", file=sys.stderr)
        return 2

    actions = apply_fix(root) if args.fix else []
    issues = collect_issues(root)
    if args.json:
        print(json.dumps({"repo_root": str(root), "actions": actions, "issues": issues}, indent=2))
    elif issues:
        for issue in issues:
            print(f"  - {issue}")
    print(
        f"skill parity: {len(skill_files(root / CANONICAL))} file(s) in "
        f"{CANONICAL.as_posix()}, {len(issues)} issue(s)"
        + (f", {len(actions)} fixed" if actions else "")
    )
    return 1 if issues else 0


if __name__ == "__main__":
    raise SystemExit(main())
