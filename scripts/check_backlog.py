#!/usr/bin/env python3
"""Backlog table hygiene checker for docs/backlog.md (TOOL-001, backlog B-308).

The backlog is the shared coordination log for every agent working in this
repository, so its table must stay machine-parseable. Raw ``|`` characters in
cell text silently shift every later column (28 rows were corrupted before this
checker existed), and duplicate ids break claiming.

Checks (exit 1 when any fail):

1. Every ``| B-nnn |`` row has exactly 8 cells (ID, Priority, Item, Source,
   Status, Claimed by, Plan, Notes / Result).
2. Ids are unique.
3. Priority is one of P0-P3 and status one of open/claimed/done.
4. Claimed rows name a claimant.

Warnings (reported, exit 0): done rows without a result note.

Usage::

    python scripts/check_backlog.py                # check the repo backlog
    python scripts/check_backlog.py --file X.md    # check another file (fixtures)
    python scripts/check_backlog.py --json         # machine-readable report
    python scripts/check_backlog.py --fix          # escape raw pipes in cells

``--fix`` escapes unescaped pipes that cannot be cell separators (no space
padding on at least one side, or inside a backtick code span) so the rendered
markdown keeps the same text; it never rewrites cell content otherwise.

Exit codes: 0 clean (warnings allowed), 1 issues found, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROW_RE = re.compile(r"^\|\s*(B-\d{3})\s*\|")
EXPECTED_CELLS = 8
PRIORITIES = {"P0", "P1", "P2", "P3"}
STATUSES = {"open", "claimed", "done"}
MAX_WARNINGS_PRINTED = 20


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def split_row_cells(line: str) -> list[str]:
    """Split a table row into cells, honoring backslash-escaped pipes."""
    cells: list[str] = []
    buf: list[str] = []
    escaped = False
    for ch in line.strip():
        if escaped:
            buf.append(ch)
            escaped = False
            continue
        if ch == "\\":
            buf.append(ch)
            escaped = True
            continue
        if ch == "|":
            cells.append("".join(buf).strip())
            buf = []
            continue
        buf.append(ch)
    cells.append("".join(buf).strip())
    if cells and cells[0] == "":
        cells.pop(0)
    if cells and cells[-1] == "":
        cells.pop()
    return cells


def escape_raw_pipes(line: str) -> str:
    """Escape pipes that cannot be structural separators.

    A pipe is kept as a separator only when it is whitespace-padded on both
    sides *and* outside a backtick code span (GitHub requires escaped pipes
    inside tables even within code spans).
    """
    out: list[str] = []
    in_code = False
    escaped = False
    n = len(line)
    for i, ch in enumerate(line):
        if escaped:
            out.append(ch)
            escaped = False
            continue
        if ch == "\\":
            out.append(ch)
            escaped = True
            continue
        if ch == "`":
            in_code = not in_code
            out.append(ch)
            continue
        if ch == "|":
            prev = line[i - 1] if i > 0 else " "
            nxt = line[i + 1] if i + 1 < n else " "
            padded = prev in " \t" and nxt in " \t"
            if in_code or not padded:
                out.append("\\")
            out.append(ch)
            continue
        out.append(ch)
    return "".join(out)


def check(text: str, *, apply_fix: bool = False) -> tuple[str, dict]:
    """Return (possibly fixed text, report)."""
    lines = text.splitlines()
    issues: list[str] = []
    warnings: list[str] = []
    fixes: list[str] = []
    seen: dict[str, int] = {}
    out_lines: list[str] = []

    for number, line in enumerate(lines, start=1):
        match = ROW_RE.match(line)
        if not match:
            out_lines.append(line)
            continue

        row_id = match.group(1)
        if apply_fix:
            candidate, actions = normalize_row(line)
            if actions:
                line = candidate
                fixes.append(f"line {number} ({row_id}): {', '.join(actions)}")

        cells = split_row_cells(line)
        if len(cells) != EXPECTED_CELLS:
            issues.append(
                f"line {number} ({row_id}): expected {EXPECTED_CELLS} cells, found {len(cells)}"
            )
            out_lines.append(line)
            continue

        _, priority, item, source, status, claimed, _plan, notes = cells
        if not item:
            issues.append(f"line {number} ({row_id}): empty item cell")
        if not source:
            issues.append(f"line {number} ({row_id}): empty source cell")
        if priority not in PRIORITIES:
            issues.append(f"line {number} ({row_id}): invalid priority '{priority}'")
        if status not in STATUSES:
            issues.append(f"line {number} ({row_id}): invalid status '{status}'")
        if status == "claimed" and not claimed:
            issues.append(f"line {number} ({row_id}): claimed row without a claimant")
        if status == "done" and not notes:
            warnings.append(f"line {number} ({row_id}): done row without a result note")
        if row_id in seen:
            issues.append(
                f"line {number} ({row_id}): duplicate id (first seen on line {seen[row_id]})"
            )
        else:
            seen[row_id] = number

        out_lines.append(line)

    report = {
        "rows": len(seen),
        "issues": issues,
        "warnings": warnings,
        "fixes": fixes,
    }
    fixed_text = "\n".join(out_lines) + ("\n" if text.endswith("\n") else "")
    return fixed_text, report


def normalize_row(line: str) -> tuple[str, list[str]]:
    """Repair a malformed row without losing cell text.

    Steps: escape non-structural pipes, drop extra trailing empty cells
    (``| | |``), fold any remaining overflow cells into the Notes cell
    (joined with ``" | "``), and pad a single missing cell with an empty
    string. Returns the new line plus notes describing what changed; the line
    is left untouched when the repair cannot reach exactly 8 cells.
    """
    actions: list[str] = []
    candidate = escape_raw_pipes(line)
    if candidate != line:
        actions.append("escaped raw pipe(s)")

    cells = split_row_cells(candidate)
    while len(cells) > EXPECTED_CELLS and cells[-1] == "":
        cells.pop()
        actions.append("dropped trailing empty cell")
    if len(cells) > EXPECTED_CELLS:
        overflow = " \\| ".join(cell for cell in cells[EXPECTED_CELLS - 1 :] if cell)
        cells = cells[: EXPECTED_CELLS - 1] + [overflow]
        actions.append("folded overflow cells into Notes")
    while len(cells) == EXPECTED_CELLS - 1:
        cells.append("")
        actions.append("padded missing cell")

    if len(cells) != EXPECTED_CELLS:
        return line, []
    return "| " + " | ".join(cells) + " |", actions


def explain_malformed(text: str) -> list[str]:
    """Per-row diagnostics for malformed rows (used by ``--explain``)."""
    explanation: list[str] = []
    for number, line in enumerate(text.splitlines(), start=1):
        match = ROW_RE.match(line)
        if not match:
            continue
        cells = split_row_cells(line)
        if len(cells) == EXPECTED_CELLS:
            continue
        overflow = " ~ ".join(cell[:65] for cell in cells[EXPECTED_CELLS:]) or "(missing cells)"
        explanation.append(
            f"line {number} ({match.group(1)}): {len(cells)} cells; overflow: {overflow}"
        )
    return explanation


def print_report(report: dict, *, stream) -> None:
    print(
        f"backlog hygiene: {report['rows']} rows checked, "
        f"{len(report['issues'])} issue(s), {len(report['warnings'])} warning(s)",
        file=stream,
    )
    for fix in report["fixes"]:
        print(f"  fixed: {fix}", file=stream)
    for issue in report["issues"]:
        print(f"  ERROR: {issue}", file=stream)
    for warning in report["warnings"][:MAX_WARNINGS_PRINTED]:
        print(f"  warning: {warning}", file=stream)
    hidden = len(report["warnings"]) - MAX_WARNINGS_PRINTED
    if hidden > 0:
        print(f"  ... and {hidden} more warning(s)", file=stream)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--file",
        type=Path,
        default=None,
        help="backlog file to check (default: docs/backlog.md next to this script)",
    )
    parser.add_argument("--json", action="store_true", help="print a JSON report")
    parser.add_argument(
        "--explain",
        action="store_true",
        help="explain every malformed row (cell count and overflow cells)",
    )
    parser.add_argument(
        "--fix",
        action="store_true",
        help="escape raw pipes that corrupt table cells, then re-write the file",
    )
    args = parser.parse_args(argv)

    path = args.file or (repo_root() / "docs" / "backlog.md")
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as err:
        print(f"error: cannot read {path}: {err}", file=sys.stderr)
        return 2

    fixed_text, report = check(text, apply_fix=args.fix)
    report["file"] = str(path)

    if args.fix and fixed_text != text:
        try:
            path.write_text(fixed_text, encoding="utf-8")
        except OSError as err:
            print(f"error: cannot write {path}: {err}", file=sys.stderr)
            return 2

    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print_report(report, stream=sys.stderr if args.json else sys.stdout)

    if args.explain:
        for line in explain_malformed(text):
            print(f"  explain: {line}")

    return 1 if report["issues"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
