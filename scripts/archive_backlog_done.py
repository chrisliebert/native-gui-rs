#!/usr/bin/env python3
"""Archive the completed tail of the active backlog (backlog B-896).

Why
---
`docs/backlog.md` renders one giant table row per item, and its `Notes / Result`
cells grow without limit. With ~240 completed rows in the active table the file
passed 600 KB / 1,100 lines and individual rows reached 4.5 KB, so every edit
rewrote multi-kilobyte lines: a diff editor spun on it indefinitely, and the
file became a favourite target for truncating writes. Moving the completed tail
into `docs/backlog-archive.md` keeps the active table small without
losing a single row - the archive is still scanned for ids by
`check_backlog.py`, so references to archived rows keep resolving.

Safety
------
* **Optimistic concurrency.** The file's SHA-256 is captured before the work and
  re-checked immediately before writing. If anything (a sibling agent session,
  the operator's editor) changed the file in between, the run aborts and writes
  nothing. This is what makes it safe to run while other sessions are active.
* **Nothing is destroyed.** Archived rows are appended verbatim, full 8-cell
  rows, to the archive.
* `--dry-run` prints the plan and writes nothing; `--self-test` runs fixtures in
  a temporary directory.

Usage
-----
    python scripts/archive_backlog_done.py --dry-run
    python scripts/archive_backlog_done.py                  # keep the newest 25
    python scripts/archive_backlog_done.py --keep-recent 40
    python scripts/archive_backlog_done.py --self-test

Exit codes: 0 success (or a dry run), 1 aborted or failed.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

from planning_dir import resolve_planning_dir

REPO_ROOT = Path(__file__).resolve().parent.parent
BACKLOG = Path("backlog.md")
ARCHIVE = Path("backlog-archive.md")
HEADER_RE = re.compile(r"^\|\s*ID\s*\|\s*Priority\s*\|")
SEPARATOR_RE = re.compile(r"^\|[\s:-]+\|")
ROW_RE = re.compile(r"^\|\s*(B-\d{3,})\s*\|")
DEFAULT_KEEP_RECENT = 25
ARCHIVE_COLUMNS = (
    "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |\n"
    "|----|----------|------|--------|--------|------------|------|----------------|\n"
)


def status_of(row: str) -> str:
    cells = row.split("|")
    return cells[5].strip() if len(cells) > 5 else ""


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def archivable(text: str, keep_recent: int) -> tuple[list[str], list[str]] | None:
    """Return ``(moved_rows, kept_lines)`` or ``None`` when there is nothing to do.

    ``kept_lines`` is the whole document with the completed tail removed; the
    newest ``keep_recent`` completed rows stay in the active table so the cycle
    record can still cite recent work.
    """
    lines = text.split("\n")
    header = next((i for i, line in enumerate(lines) if HEADER_RE.match(line)), None)
    if header is None or header + 1 >= len(lines) or not SEPARATOR_RE.match(lines[header + 1]):
        return None

    first = header + 2
    last = first
    while last < len(lines) and ROW_RE.match(lines[last]):
        last += 1
    rows = lines[first:last]
    done = [row for row in rows if status_of(row) == "done"]
    if not done:
        return None

    done_sorted = sorted(done, key=lambda row: int(ROW_RE.match(row).group(1).split("-")[1]))  # type: ignore[union-attr]
    keep = {id(row) for row in done_sorted[-keep_recent:]} if keep_recent > 0 else set()
    moved = [row for row in rows if status_of(row) == "done" and id(row) not in keep]
    if not moved:
        return None

    kept_rows = [row for row in rows if row not in moved]
    kept_lines = lines[:first] + kept_rows + lines[last:]
    return moved, kept_lines


def run(root: Path, keep_recent: int, dry_run: bool) -> int:
    backlog = root / BACKLOG
    archive = root / ARCHIVE
    if not backlog.is_file():
        print(f"archive_backlog_done: {BACKLOG} not found under {root}")
        return 1

    before = digest(backlog)
    text = backlog.read_text(encoding="utf-8")
    newline = "\r\n" if "\r\n" in text else "\n"
    result = archivable(text.replace("\r\n", "\n"), keep_recent)
    if result is None:
        print("archive_backlog_done: nothing to archive (no completed rows to move)")
        return 0

    moved, kept_lines = result
    ids = [ROW_RE.match(row).group(1) for row in moved]  # type: ignore[union-attr]
    today = datetime.now(timezone.utc).strftime("%Y-%m-%d")
    section = (
        f"\n## Archived from the active table ({today}): {ids[0]}..{ids[-1]}\n\n"
        f"{len(moved)} completed rows moved out of `docs/backlog.md` so the active table "
        "stays cheap to edit and to diff (B-896). Rows are verbatim.\n\n"
        + ARCHIVE_COLUMNS
        + "\n".join(moved)
        + "\n"
    )

    print(
        f"archive_backlog_done: {len(moved)} completed row(s) {ids[0]}..{ids[-1]} "
        f"-> {ARCHIVE} (keeping the newest {keep_recent} completed rows active)"
    )
    if dry_run:
        print(f"archive_backlog_done: dry run - {BACKLOG} {len(text.splitlines())} to "
              f"{len(kept_lines)} lines, nothing written")
        return 0

    # Re-check immediately before writing: another session may have written the
    # file while this run was computing (it takes a moment on a 600 KB table).
    if digest(backlog) != before:
        print(
            "archive_backlog_done: ABORTED - docs/backlog.md changed while the plan was "
            "being computed (another session is writing it). Re-run when it is quiet."
        )
        return 1

    backlog.write_text(newline.join(kept_lines), encoding="utf-8", newline="")
    archive_text = archive.read_text(encoding="utf-8") if archive.is_file() else ""
    if archive_text and not archive_text.endswith("\n"):
        archive_text += "\n"
    archive.write_text(archive_text + section.replace("\n", newline), encoding="utf-8", newline="")
    print(f"archive_backlog_done: wrote {BACKLOG} ({len(kept_lines)} lines) and {ARCHIVE}")
    return 0


def run_self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "docs").mkdir(parents=True)
        rows = [
            f"| B-{n:03d} | P2 | item {n} | src | done | agent | plan | result {n} |"
            for n in range(10, 22)
        ]
        rows.append("| B-100 | P1 | open item | src | open |  | plan |  |")
        (root / BACKLOG).write_text(
            "# Backlog\n\n## Items\n\n"
            "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |\n"
            "|----|----------|------|--------|--------|------------|------|----------------|\n"
            + "\n".join(rows)
            + "\n\n## Notes after the table\n\ntrailing prose must survive\n",
            encoding="utf-8",
        )
        (root / ARCHIVE).write_text("# Backlog Archive\n\n", encoding="utf-8")

        problems: list[str] = []
        if run(root, keep_recent=2, dry_run=True) != 0:
            problems.append("dry run failed")
        if (root / BACKLOG).read_text(encoding="utf-8").count("B-011") != 1:
            problems.append("dry run modified the backlog")

        if run(root, keep_recent=2, dry_run=False) != 0:
            problems.append("archive run failed")
        active = (root / BACKLOG).read_text(encoding="utf-8")
        arch = (root / ARCHIVE).read_text(encoding="utf-8")
        if active.count("| B-1") != 1 or "| B-100 |" not in active:
            problems.append("open row was not preserved in the active table")
        for keep in ("B-020", "B-021"):
            if f"| {keep} |" not in active:
                problems.append(f"{keep} should have stayed active (keep-recent 2)")
        for moved in ("B-010", "B-019"):
            if f"| {moved} |" not in arch:
                problems.append(f"{moved} was not archived")
            if f"| {moved} |" in active:
                problems.append(f"{moved} is still in the active table")
        if "trailing prose must survive" not in active:
            problems.append("prose after the table was dropped")

        if problems:
            for problem in problems:
                print(f"archive_backlog_done self-test FAIL: {problem}")
            return 1
        print("archive_backlog_done self-test: OK (moves the completed tail, keeps the "
              "newest rows and open rows, preserves trailing prose, dry run writes nothing)")
        return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", type=Path, default=None, help="planning docs directory (default: planning_dir.py)")
    parser.add_argument("--keep-recent", type=int, default=DEFAULT_KEEP_RECENT,
                        help=f"completed rows to leave active (default {DEFAULT_KEEP_RECENT})")
    parser.add_argument("--dry-run", action="store_true", help="print the plan, write nothing")
    parser.add_argument("--no-prompt", action="store_true",
                        help="do not prompt interactively when NATIVE_GUI_PLANNING_DIR is unset")
    parser.add_argument("--self-test", action="store_true", help="run fixtures in a temp directory")
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()
    return run((args.repo or resolve_planning_dir(prompt=not args.no_prompt)).resolve(), args.keep_recent, args.dry_run)


if __name__ == "__main__":
    sys.exit(main())
