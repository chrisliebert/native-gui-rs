#!/usr/bin/env python3
"""Validate the claim-to-evidence ledger (`docs/claim-evidence-ledger.md`).

Structural guard for the claim ledger, complementing the manual claim-evidence
review step in `docs/quality/release-checklist.md`. It enforces:

  * seven data cells per ledger row, unique `CL-nnn` ids;
  * the evidence-level and status vocabularies documented in the ledger;
  * every backticked path in a row exists on disk (files and directories);
  * every backlog-row reference in the ledger resolves to a row in the optional planning folder's `backlog.md` (skipped when it is not present);
  * policy: a `supported` row uses a runtime-backed evidence level and lists
    no open items.

Usage:
    python scripts/check_claims.py            # check the repository ledger
    python scripts/check_claims.py --self-test
    python scripts/check_claims.py --file path/to/ledger.md
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

from planning_dir import backlog_path

REPO_ROOT = Path(__file__).resolve().parent.parent
LEDGER_PATH = REPO_ROOT / "docs" / "quality" / "claim-evidence-ledger.md"
BACKLOG_PATH = backlog_path()

EVIDENCE_LEVELS = {
    "mock-test",
    "compile-only",
    "native-smoke",
    "screenshot",
    "runtime-at",
    "measured",
    "ga-parity",
    "planned",
}
RUNTIME_BACKED_LEVELS = {
    "mock-test",
    "native-smoke",
    "screenshot",
    "runtime-at",
    "measured",
    "ga-parity",
}
STATUSES = {"supported", "partial", "in-development", "planned"}

ID_RE = re.compile(r"^CL-\d{3}$")
BACKLOG_ID_RE = re.compile(r"\bB-\d{3,}\b")
PATH_TOKEN_RE = re.compile(r"`([^`]+)`")
ROW_RE = re.compile(r"^\|\s*CL-")

# Path-looking tokens: contain a slash, or end with a known extension. Plain
# words in backticks (`windows-rs`, `Mock`) are not treated as paths.
PATH_SUFFIXES = (
    ".md",
    ".rs",
    ".py",
    ".sh",
    ".ps1",
    ".yml",
    ".yaml",
    ".json",
    ".toml",
    ".png",
)


def backlog_ids(path: Path) -> set[str]:
    ids: set[str] = set()
    if path.is_file():
        text = path.read_text(encoding="utf-8")
        ids.update(re.findall(r"^\|\s*(B-\d{3,})\s*\|", text, re.MULTILINE))
    archive_path = path.parent / "backlog-archive.md"
    if archive_path.is_file():
        archive_text = archive_path.read_text(encoding="utf-8")
        ids.update(re.findall(r"^\|\s*(B-\d{3,})\s*\|", archive_text, re.MULTILINE))
    return ids


def looks_like_path(token: str) -> bool:
    token = token.strip()
    if not token or token.startswith("http") or token.startswith("www."):
        return False
    if token in {"—", "-"} or " " in token:
        return False
    if "/" in token:
        return True
    return token.endswith(PATH_SUFFIXES)


def parse_rows(text: str) -> list[list[str]]:
    rows = []
    for line in text.splitlines():
        if not ROW_RE.match(line):
            continue
        cells = [cell.strip() for cell in line.split("|")]
        # split('|') yields an empty leading and trailing cell.
        if cells and cells[0] == "":
            cells = cells[1:]
        if cells and cells[-1] == "":
            cells = cells[:-1]
        rows.append(cells)
    return rows


def validate(text: str, root: Path, known_ids: set[str] | None) -> list[str]:
    issues: list[str] = []
    rows = parse_rows(text)
    if not rows:
        return ["no ledger rows found (expected rows starting with '| CL-')"]

    seen: set[str] = set()
    for cells in rows:
        if len(cells) != 7:
            issues.append(
                f"row '{cells[0] if cells else '?'}': expected 7 cells, found {len(cells)}"
            )
            continue
        claim_id, _claim, surface, level, evidence, status, open_items = cells

        if not ID_RE.match(claim_id):
            issues.append(f"row '{claim_id}': id must match CL-nnn")
        if claim_id in seen:
            issues.append(f"duplicate id: {claim_id}")
        seen.add(claim_id)

        if level not in EVIDENCE_LEVELS:
            issues.append(
                f"{claim_id}: unknown evidence level '{level}' "
                f"(expected one of: {', '.join(sorted(EVIDENCE_LEVELS))})"
            )
        if status not in STATUSES:
            issues.append(
                f"{claim_id}: unknown status '{status}' "
                f"(expected one of: {', '.join(sorted(STATUSES))})"
            )
        if status == "supported":
            if level not in RUNTIME_BACKED_LEVELS:
                issues.append(
                    f"{claim_id}: status 'supported' needs a runtime-backed evidence "
                    f"level, found '{level}'"
                )
            if open_items not in {"—", "-", ""}:
                issues.append(
                    f"{claim_id}: status 'supported' must not list open items "
                    f"(found '{open_items}')"
                )

        for column, cell in (
            ("public surface", surface),
            ("evidence", evidence),
            ("open items", open_items),
        ):
            paths = [
                token
                for token in PATH_TOKEN_RE.findall(cell)
                if looks_like_path(token)
            ]
            if column in {"public surface", "evidence"} and not paths:
                issues.append(
                    f"{claim_id}: {column} column must reference at least one path"
                )
            for token in paths:
                candidate = root / token.rstrip("/")
                if not candidate.exists():
                    issues.append(f"{claim_id}: {column} path does not exist: {token}")

        for backlog_id in BACKLOG_ID_RE.findall(" | ".join(cells)):
            if known_ids is not None and backlog_id not in known_ids:
                issues.append(
                    f"{claim_id}: references {backlog_id}, which is not a backlog row"
                )

    return issues


def self_test() -> int:
    """Fixture-driven tests: good ledger passes, bad ledgers fail as expected."""
    good = (
        "| ID | Claim | Public surface | Evidence level | Proving evidence | Status | Open items |\n"
        "|---|---|---|---|---|---|---|\n"
        "| CL-001 | Windows native controls | `README.md` | native-smoke | `crates/native-gui-win32/src/lib.rs` | supported | — |\n"
        "| CL-002 | Cocoa in development | `README.md` | compile-only | `crates/native-gui-cocoa/src/lib.rs` | in-development | B-150 |\n"
    )
    cases: list[tuple[str, str, str]] = [
        ("valid ledger passes", good, ""),
        (
            "unknown evidence level fails",
            good.replace("native-smoke", "totally-real"),
            "unknown evidence level",
        ),
        (
            "unknown status fails",
            good.replace("| in-development |", "| released |"),
            "unknown status",
        ),
        (
            "supported with compile-only fails",
            good.replace("native-smoke", "compile-only"),
            "runtime-backed evidence",
        ),
        (
            "supported with open items fails",
            good.replace("| supported | — |", "| supported | B-999 |"),
            "must not list open items",
        ),
        (
            "missing evidence path fails",
            good.replace("`crates/native-gui-win32/src/lib.rs`", "`crates/native-gui-win32/src/does_not_exist.rs`"),
            "does not exist",
        ),
        (
            "phantom backlog id fails",
            good.replace("B-150", "B-999999"),
            "not a backlog row",
        ),
        (
            "duplicate id fails",
            good + "| CL-001 | Again | `README.md` | planned | `README.md` | planned | — |\n",
            "duplicate id",
        ),
        (
            "wrong cell count fails",
            "| CL-007 | Only | three | cells |\n",
            "expected 7 cells",
        ),
        (
            "empty ledger fails",
            "| ID | Claim | Public surface | Evidence level | Proving evidence | Status | Open items |\n",
            "no ledger rows",
        ),
    ]

    known_ids = {"B-150"}
    failures = 0
    for name, fixture, expected in cases:
        issues = validate(fixture, REPO_ROOT, known_ids)
        if expected:
            if not any(expected in issue for issue in issues):
                failures += 1
                print(f"FAIL: {name}: expected an issue containing '{expected}', got {issues}")
        elif issues:
            failures += 1
            print(f"FAIL: {name}: expected no issues, got {issues}")
        else:
            print(f"ok: {name}")

    if failures:
        print(f"self-test: {failures} failure(s)")
        return 1
    print(f"self-test: OK ({len(cases)} cases)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--file", type=Path, default=LEDGER_PATH, help="ledger file to check")
    parser.add_argument("--self-test", action="store_true", help="run fixture tests")
    args = parser.parse_args()

    if args.self_test:
        return self_test()

    if not args.file.exists():
        print(f"claim ledger not found: {args.file}", file=sys.stderr)
        return 1

    text = args.file.read_text(encoding="utf-8")
    issues = validate(
        text, REPO_ROOT, backlog_ids(BACKLOG_PATH) if BACKLOG_PATH.is_file() else None
    )
    if issues:
        for issue in issues:
            print(f"ERROR: {args.file.name}: {issue}", file=sys.stderr)
        print(f"claim ledger: {len(issues)} issue(s)", file=sys.stderr)
        return 1

    rows = parse_rows(text)
    print(f"claim ledger: {len(rows)} claim(s) checked, 0 issue(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
