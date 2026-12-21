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
5. The data rows form one contiguous markdown table: no blank, heading, or
   prose line between the first and last row (one blank line splits the table in
   two and drops the header row from the second half).
6. (``--check-archive``, and always for the archive next to the checked backlog)
   every row in ``docs/backlog-archive.md`` is either ``done`` or carries
   the explicit gate marker ``gated`` with a ``closing lane`` named in its Notes
   cell (B-985). The archive is completed history, so a parked row must name the
   lane that can close it instead of looking like claimable work; a row that is
   genuinely still open belongs in the active table with a ``RESTORED`` note.

Warnings (reported, exit 0): done rows without a result note, ``claimed`` rows
older than 24 hours (claiming rule 4 allows takeover; date-only stamps age
from the end of that UTC day), ``open`` rows whose
``Claimed by`` cell still holds claim text (released-claim leftovers), and
``B-nnn`` mentions with no matching row that are not in ``RETIRED_IDS``.

Usage::

    python scripts/check_backlog.py                # check the repo backlog
    python scripts/check_backlog.py --file X.md    # check another file (fixtures)
    python scripts/check_backlog.py --json         # machine-readable report
    python scripts/check_backlog.py --fix          # escape raw pipes in cells
    python scripts/check_backlog.py --check-archive  # archived rows only (done | gated)

``--fix`` escapes unescaped pipes that cannot be cell separators (no space
padding on at least one side, or inside a backtick code span) so the rendered
markdown keeps the same text, and deletes blank lines that split the data
table; it never rewrites cell content otherwise. Line endings are preserved.

Exit codes: 0 clean (warnings allowed), 1 issues found, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

from planning_dir import resolve_backlog_path

ROW_RE = re.compile(r"^\|\s*(B-\d{3,})\s*\|")
ID_RE = re.compile(r"B-\d{3,}")
GH_URL_RE = re.compile(r"https?://github\.com/[^/\s]+/[^/\s]+/issues/(\d+)(?!\d)")
GH_EXPLICIT_LIST_RE = re.compile(
    r"(?i)\b(?:gh|github|issues?)\b[:\s]+"
    r"(#\d+(?:(?:\s*,\s*(?:and\s+)?|\s+and\s+|\s*[/&]\s*)#\d+)*)"
)
GH_HASH_NUM_RE = re.compile(r"(?<![\w/#&-])#(\d{1,6})(?![\w])")
GH_FALSE_PREFIX_RE = re.compile(
    r"(?i)(?:\bpr|\bpull|\bcommit|\bline|\brow|\bstep|\bphase|\bcomment"
    r"|\bsection|\bitem|\bfig|\bfigure|\bchapter|\bch\.?|\btable|\bpart"
    r"|\bnote|\bcase|\bpass|\brun|\bcheck|\brule)\s*$"
)
CLAIMED_AT_RE = re.compile(r"(\d{4})-(\d{2})-(\d{2})(?:[ T](\d{2}):(\d{2}))?")
EXPECTED_CELLS = 8
PRIORITIES = {"P0", "P1", "P2", "P3"}
STATUSES = {"open", "claimed", "done"}
MAX_WARNINGS_PRINTED = 20
CLAIM_STALE_AFTER_HOURS = 24
# Table-size hygiene (B-896). The active table renders one giant row per item, so
# a large done tail makes every edit rewrite multi-kilobyte lines; that is what
# stalls a diff editor on this file. Keep the done tail archived and cells small.
DONE_ROWS_WARN_THRESHOLD = 60
CELL_CHARS_WARN_LIMIT = 1200
CELL_NAMES = (
    "ID",
    "Priority",
    "Item",
    "Source",
    "Status",
    "Claimed by",
    "Plan",
    "Notes / Result",
)
# Archive invariant (B-985). docs/backlog-archive.md holds completed
# history: a row is there because it is closed, or because it is parked behind a
# host/contract gate that no lane on the current host can clear. A parked row
# uses the single explicit gate marker `gated` and names its closing lane in
# Notes; that keeps the active vocabulary (open/claimed/done) unchanged.
GATE_STATUS = "gated"
CLOSING_LANE_RE = re.compile(r"closing lane", re.IGNORECASE)
# Renumbered ids that history notes may mention but that have no row.
RETIRED_IDS = frozenset({
    "B-154", "B-155", "B-156", "B-157", "B-291", "B-453", "B-454", "B-455",
    "B-101", "B-102", "B-103", "B-104", "B-105", "B-106", "B-107", "B-108",
    "B-109", "B-110", "B-111", "B-112", "B-113", "B-114", "B-115", "B-116",
    "B-117", "B-132", "B-133", "B-134", "B-135", "B-136", "B-137", "B-138",
    "B-139", "B-140", "B-141", "B-142", "B-143", "B-906", "B-1148",
})


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def archive_path_for(path: Path) -> Path:
    """The archive that belongs to a backlog file (``backlog-archive.md`` beside it)."""
    return path.parent / "backlog-archive.md"


def load_archived_ids(path: Path) -> set[str]:
    archive_path = archive_path_for(path)
    if not archive_path.is_file():
        return set()
    try:
        archive_text = archive_path.read_text(encoding="utf-8")
        ids: set[str] = set()
        for line in archive_text.splitlines():
            match = ROW_RE.match(line)
            if match:
                ids.add(match.group(1))
        return ids
    except OSError:
        return set()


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


def extract_github_issues(cells: list[str]) -> list[int]:
    """Extract sorted, unique GitHub issue numbers linked from an 8-cell row.

    Matches full GitHub issue URLs and explicit ``GH`` / ``GitHub`` / ``issue(s)``
    lists across all cells, plus standalone ``#N`` tokens in the ``Source`` cell
    (skipping false prefixes such as ``PR #N`` or ``line #N``).
    """
    found: set[int] = set()
    for idx, text in enumerate(cells):
        for match in GH_URL_RE.finditer(text):
            number = int(match.group(1))
            if number > 0:
                found.add(number)
        for match in GH_EXPLICIT_LIST_RE.finditer(text):
            for num_str in re.findall(r"#(\d{1,6})(?!\d)", match.group(1)):
                number = int(num_str)
                if number > 0:
                    found.add(number)
        if idx == 3:
            for match in GH_HASH_NUM_RE.finditer(text):
                prefix = text[max(0, match.start() - 16) : match.start()]
                if not GH_FALSE_PREFIX_RE.search(prefix):
                    number = int(match.group(1))
                    if number > 0:
                        found.add(number)
    return sorted(found)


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


def check(
    text: str,
    *,
    apply_fix: bool = False,
    now: datetime | None = None,
    archived_ids: set[str] | None = None,
) -> tuple[str, dict]:
    """Return (possibly fixed text, report)."""
    lines = text.splitlines()
    issues: list[str] = []
    warnings: list[str] = []
    oversized: list[tuple[int, str, str, int]] = []
    done_rows = 0
    fixes: list[str] = []
    seen: dict[str, int] = {}
    github_issues: dict[str, list[int]] = {}
    out_lines: list[str] = []
    row_numbers: list[int] = []
    references: dict[str, list[int]] = {}
    current = now or datetime.now(timezone.utc)

    for number, line in enumerate(lines, start=1):
        for reference in ID_RE.findall(line):
            references.setdefault(reference, []).append(number)
        match = ROW_RE.match(line)
        if not match:
            out_lines.append(line)
            continue

        row_id = match.group(1)
        row_numbers.append(number)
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
            # Register the id anyway so its own mentions do not look orphaned.
            seen.setdefault(row_id, number)
            out_lines.append(line)
            continue

        _, priority, item, source, status, claimed, _plan, notes = cells
        for column, value in zip(CELL_NAMES, cells):
            if len(value) > CELL_CHARS_WARN_LIMIT:
                oversized.append((number, row_id, column, len(value)))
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
        if status == "open" and claimed:
            warnings.append(
                f"line {number} ({row_id}): open row carries claim text in Claimed by "
                "(clear it; only claimed rows name a claimant)"
            )
        if status == "claimed" and claimed:
            stamp_match = CLAIMED_AT_RE.search(claimed)
            if stamp_match:
                year, month, day, hour, minute = stamp_match.groups()
                if hour is None:
                    # Date-only stamps age from the end of that UTC day so a
                    # same-day claim is never treated as older than it can be.
                    stamp = datetime.strptime(f"{year}-{month}-{day} 23:59", "%Y-%m-%d %H:%M")
                else:
                    stamp = datetime.strptime(
                        f"{year}-{month}-{day} {hour}:{minute}", "%Y-%m-%d %H:%M"
                    )
                age_hours = (current - stamp.replace(tzinfo=timezone.utc)).total_seconds() / 3600
                if age_hours > CLAIM_STALE_AFTER_HOURS:
                    warnings.append(
                        f"line {number} ({row_id}): claim is {age_hours:.0f} h old "
                        f"(> {CLAIM_STALE_AFTER_HOURS} h; rule 4 allows takeover)"
                    )
        if status == "done":
            done_rows += 1
            if not notes:
                warnings.append(f"line {number} ({row_id}): done row without a result note")
        if row_id in seen:
            issues.append(
                f"line {number} ({row_id}): duplicate id (first seen on line {seen[row_id]})"
            )
        else:
            seen[row_id] = number
        linked = extract_github_issues(cells)
        if linked:
            github_issues[row_id] = linked

        out_lines.append(line)

    if row_numbers:
        first_row, last_row = row_numbers[0], row_numbers[-1]
        row_set = set(row_numbers)
        for number in range(first_row, last_row + 1):
            if number in row_set:
                continue
            stray = lines[number - 1]
            if not stray.strip() and apply_fix:
                fixes.append(f"line {number}: removed blank line inside the data table")
                continue
            description = (
                "blank line" if not stray.strip() else f"non-row line {stray.strip()[:60]!r}"
            )
            issues.append(
                f"line {number}: {description} inside the data table (rows must be "
                "contiguous; move headings above the table and run --fix to drop blank lines)"
            )
        if apply_fix:
            out_lines = [
                line
                for number, line in enumerate(out_lines, start=1)
                if not (first_row < number < last_row and not line.strip())
            ]

    valid_archived = archived_ids or set()
    for reference in sorted(references):
        if reference in seen or reference in RETIRED_IDS or reference in valid_archived:
            continue
        where = ", ".join(str(number) for number in references[reference][:4])
        warnings.append(
            f"{reference} is referenced on line(s) {where} but has no row and is not a"
            " retired id"
        )

    if done_rows > DONE_ROWS_WARN_THRESHOLD:
        warnings.append(
            f"active table holds {done_rows} done rows (> {DONE_ROWS_WARN_THRESHOLD}); "
            "archive the done tail with `python scripts/archive_backlog_done.py` so the "
            "table stays cheap to edit and to diff"
        )
    for number, row_id, column, length in oversized:
        warnings.append(
            f"line {number} ({row_id}): {column} cell is {length} chars "
            f"(> {CELL_CHARS_WARN_LIMIT}); trim it and move the detail into the archived row"
        )

    report = {
        "rows": len(seen),
        "github_issues": github_issues,
        "issues": issues,
        "warnings": warnings,
        "fixes": fixes,
    }
    newline = "\r\n" if "\r\n" in text else "\n"
    fixed_text = newline.join(out_lines) + (newline if text.endswith(("\n", "\r")) else "")
    return fixed_text, report


def check_archive(text: str) -> dict:
    """Validate the archive invariant: every archived row is closed or gated (B-985).

    The archive is not a queue. A row may only stay there because it is ``done``
    or because it is parked behind a host/contract gate: status ``gated`` plus a
    ``closing lane`` named in the Notes cell. Anything else is either claimable
    work that must be restored to the active table (with a ``RESTORED`` note) or
    history that was never closed.

    Returns a report shaped like ``check``'s: ``rows``, ``done``, ``gated``,
    ``issues`` (exit 1), ``warnings`` (exit 0) and ``fixes`` (always empty).
    """
    issues: list[str] = []
    warnings: list[str] = []
    seen: dict[str, int] = {}
    done = 0
    gated = 0
    rows = 0
    for number, line in enumerate(text.splitlines(), start=1):
        match = ROW_RE.match(line)
        if not match:
            continue
        rows += 1
        row_id = match.group(1)
        cells = split_row_cells(line)
        if len(cells) != EXPECTED_CELLS:
            issues.append(
                f"line {number} ({row_id}): expected {EXPECTED_CELLS} cells, found {len(cells)}"
            )
            continue
        status, notes = cells[4], cells[7]
        if status == "done":
            done += 1
        elif status == GATE_STATUS:
            gated += 1
            if not CLOSING_LANE_RE.search(notes):
                issues.append(
                    f"line {number} ({row_id}): gated row must name its closing lane in the"
                    " Notes cell (add `closing lane: <lane>`)"
                )
        else:
            issues.append(
                f"line {number} ({row_id}): archived row status '{status}' is neither 'done'"
                f" nor the gate marker '{GATE_STATUS}' (restore it to the active table or"
                " close it)"
            )
        if row_id in seen:
            warnings.append(
                f"line {number} ({row_id}): duplicate archive id (first seen on line"
                f" {seen[row_id]}); id references would resolve ambiguously"
            )
        else:
            seen[row_id] = number
    return {
        "rows": rows,
        "done": done,
        "gated": gated,
        "issues": issues,
        "warnings": warnings,
        "fixes": [],
    }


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


def print_archive_report(report: dict, *, stream) -> None:
    print(
        f"backlog archive: {report['rows']} rows checked ({report['done']} done, "
        f"{report['gated']} gated), {len(report['issues'])} issue(s), "
        f"{len(report['warnings'])} warning(s)",
        file=stream,
    )
    for issue in report["issues"]:
        print(f"  ERROR: {issue}", file=stream)
    for warning in report["warnings"][:MAX_WARNINGS_PRINTED]:
        print(f"  warning: {warning}", file=stream)
    hidden = len(report["warnings"]) - MAX_WARNINGS_PRINTED
    if hidden > 0:
        print(f"  ... and {hidden} more warning(s)", file=stream)


def print_report(report: dict, *, stream) -> None:
    print(
        f"backlog hygiene: {report['rows']} rows checked, "
        f"{len(report['issues'])} issue(s), {len(report['warnings'])} warning(s)",
        file=stream,
    )
    archive = report.get("archive")
    if archive:
        print(
            f"  archive: {archive['rows']} rows ({archive['done']} done, "
            f"{archive['gated']} gated), {len(archive['issues'])} issue(s)",
            file=stream,
        )
    linked = report.get("github_issues") or {}
    if linked:
        unique_issues = sorted({num for nums in linked.values() for num in nums})
        print(
            f"  github issues: {len(linked)} row(s) linked to {len(unique_issues)} issue(s)",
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
        help="backlog file to check (default: backlog.md in the planning docs, see planning_dir.py)",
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
        help="escape raw pipes that corrupt table cells and drop table-splitting "
        "blank lines, then re-write the file",
    )
    parser.add_argument(
        "--check-archive",
        action="store_true",
        help="check only the archived rows (docs/backlog-archive.md next to "
        "--file): every row must be `done` or the explicit gate marker `gated`",
    )
    parser.add_argument(
        "--github-issue",
        type=int,
        default=None,
        help="list only backlog rows linked to this GitHub issue number",
    )
    parser.add_argument(
        "--no-prompt",
        action="store_true",
        help="do not prompt interactively when NATIVE_GUI_PLANNING_DIR is unset",
    )
    args = parser.parse_args(argv)

    path = args.file or resolve_backlog_path(prompt=not args.no_prompt)
    if args.file is None and not path.is_file():
        print(f"skipped: {path} not found (set NATIVE_GUI_PLANNING_DIR or place planning docs in ../native-gui-docs)")
        return 0
    archive_path = archive_path_for(path)
    if args.check_archive:
        try:
            archive_text = archive_path.read_bytes().decode("utf-8")
        except (OSError, UnicodeDecodeError) as err:
            print(f"error: cannot read {archive_path}: {err}", file=sys.stderr)
            return 2
        archive_report = check_archive(archive_text)
        archive_report["file"] = str(archive_path)
        if args.json:
            print(json.dumps(archive_report, indent=2))
        else:
            print_archive_report(archive_report, stream=sys.stdout)
        return 1 if archive_report["issues"] else 0

    try:
        # Read bytes so ``--fix`` preserves the file's original line endings.
        text = path.read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError) as err:
        print(f"error: cannot read {path}: {err}", file=sys.stderr)
        return 2

    archived = load_archived_ids(path) if path.name == "backlog.md" else set()
    fixed_text, report = check(text, apply_fix=args.fix, archived_ids=archived)
    report["file"] = str(path)
    if args.github_issue is not None:
        matched = sorted(
            row_id for row_id, nums in report["github_issues"].items() if args.github_issue in nums
        )
        if args.json:
            print(json.dumps({"github_issue": args.github_issue, "rows": matched}, indent=2))
        else:
            if matched:
                print(f"GitHub issue #{args.github_issue}: {', '.join(matched)}")
            else:
                print(f"GitHub issue #{args.github_issue}: (no linked backlog rows)")
        return 0
    # The archive is completed history, so it is checked alongside the backlog it
    # belongs to: every parked row keeps the explicit `gated` marker (B-985).
    if path.name == "backlog.md" and archive_path.is_file():
        try:
            archive_report = check_archive(archive_path.read_bytes().decode("utf-8"))
        except (OSError, UnicodeDecodeError) as err:
            report["issues"].append(f"archive: cannot read {archive_path}: {err}")
        else:
            report["archive"] = archive_report
            report["issues"].extend(f"archive: {issue}" for issue in archive_report["issues"])
            report["warnings"].extend(
                f"archive: {warning}" for warning in archive_report["warnings"]
            )

    if args.fix and fixed_text != text:
        try:
            path.write_bytes(fixed_text.encode("utf-8"))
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
