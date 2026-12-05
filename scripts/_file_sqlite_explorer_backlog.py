"""One-shot append of SQLITE-EXPLORER backlog rows. Deleted after use."""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BACKLOG = ROOT / "docs" / "backlog.md"
ARCHIVE = ROOT / "docs" / "archive" / "backlog-archive.md"
ROW_RE = re.compile(r"^\|\s*(B-(\d{3,}))\s*\|")
NOTE = (
    "Do not build in the filing turn. No rusqlite, no query planner, no background thread. "
    "A real read-only file open is a later feature-gated item, not part of {span}."
)
SOURCE = (
    "SQLite Explorer review 2026-10-09; "
    "apps/native-gui-examples/examples/common/sqlite_explorer.rs"
)

SPECS = [
    (
        "P0",
        "SQLITE-EXPLORER-1: Claim hygiene. This is an in-memory demo engine, not libsqlite3. "
        "Subtitle and status must say so. Gallery blurb says 24 customers, 16 products, 40 orders, "
        "79 line items, and users; code and tours use 12, 5, 8, 10, 24, and customers. Soften the "
        "mock byte-verified immutable database banner. PRAGMA database_list reports :memory: unless "
        "a real file is open.",
        "Copy and docs only. Fix the generator source for the sample-data blurb, then regenerate. "
        "Do not hand-edit docs/showcase/gui_sqlite_explorer.md if the generator owns it. Do not change the engine.",
    ),
    (
        "P1",
        "SQLITE-EXPLORER-2: Fail closed. LEFT JOIN is executed as an inner join. DISTINCT is parsed "
        "and discarded. Comments and other unsupported forms must error, not return wrong rows.",
        "Return SyntaxError for DISTINCT, LEFT, RIGHT, FULL, GROUP, UNION, subqueries, and leading "
        "comments. Do not execute them.",
    ),
    (
        "P1",
        "SQLITE-EXPLORER-3: Count and filter correctness. COUNT(*) is applied after OFFSET, LIMIT, and "
        "the result cap, so SELECT count(*) FROM users LIMIT 1 returns 1. AND / OR split only on the "
        "exact uppercase strings. Operator scan is not quote-aware. LIKE treats null as the text NULL. "
        "NOT LIKE is ignored. price > '100' is false for every real.",
        "Count pre-limit matches and ignore the cap for that aggregate. Split AND / OR "
        "case-insensitively and not inside quotes. LIKE on null is false. Reject NOT LIKE until it "
        "exists. Add falsifiers for both create_sample_database and create_showcase_database.",
    ),
    (
        "P2",
        "SQLITE-EXPLORER-4: Shell truthfulness. Status should show duration, matched count, and cap. "
        "ASCII diagram boxes are 44 columns wide and overflow long names. Mermaid is dead code while "
        "diagram mode shows ASCII only. Export CSV bytes are untested. gui_sqlite_explorer.rs drops "
        "handle_event errors. Autoclose still reads NGRS_SQLITE_EXPLORER_AUTOCLOSE_MS.",
        "Status line, wider or wrapping diagram boxes, Mermaid shown or dropped from the product "
        "surface, export test (header, display order, leading = neutralized), surface event errors, "
        "accept NATIVE_GUI_SQLITE_EXPLORER_AUTOCLOSE_MS and keep the old name as a fallback.",
    ),
    (
        "P2",
        "SQLITE-EXPLORER-5: Coverage move. Engine checks live in mock_sqlite_explorer.rs, which cargo "
        "test does not run. showcase_tours only checks simple selects and one inner join.",
        "New apps/native-gui-examples/tests/sqlite_explorer_semantics.rs so default cargo test -p "
        "native-gui-examples runs the falsifiers. Keep the example as the walkthrough. Extend that "
        "walkthrough with export, a syntax error, and cancel-before-run.",
    ),
]


def ids_in(path: Path) -> set[int]:
    if not path.is_file():
        return set()
    found: set[int] = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        match = ROW_RE.match(line)
        if match:
            found.add(int(match.group(2)))
    return found


def main() -> int:
    raw = BACKLOG.read_bytes()
    newline = "\r\n" if b"\r\n" in raw else "\n"
    text = raw.decode("utf-8")
    if newline == "\r\n":
        text = text.replace("\r\n", "\n")
    lines = text.split("\n")
    if lines and lines[-1] == "":
        body = lines[:-1]
        trailing_nl = True
    else:
        body = lines
        trailing_nl = text.endswith("\n")

    if any("SQLITE-EXPLORER-1:" in line for line in body):
        print("SQLITE-EXPLORER-1 already filed; nothing to do")
        return 0

    row_indexes = [i for i, line in enumerate(body) if ROW_RE.match(line)]
    if not row_indexes:
        print("no backlog rows found", file=sys.stderr)
        return 1
    last_idx = row_indexes[-1]
    last_match = ROW_RE.match(body[last_idx])
    assert last_match is not None
    last_id = int(last_match.group(2))
    taken = ids_in(BACKLOG) | ids_in(ARCHIVE)
    start = max(taken) + 1
    if last_id != max(ids_in(BACKLOG)):
        print(
            f"warning: last table row B-{last_id} is not the max active id",
            file=sys.stderr,
        )
    new_ids = list(range(start, start + len(SPECS)))
    if any(n in taken for n in new_ids):
        print(f"id collision: {new_ids}", file=sys.stderr)
        return 1
    span = f"B-{new_ids[0]}..B-{new_ids[-1]}"
    note = NOTE.format(span=span)
    new_lines = []
    for bid, (priority, item, plan) in zip(new_ids, SPECS):
        cells = [f"B-{bid}", priority, item, SOURCE, "open", "", plan, note]
        for name, cell in zip(
            ("ID", "Priority", "Item", "Source", "Status", "Claimed by", "Plan", "Notes"),
            cells,
        ):
            if "|" in cell:
                print(f"raw pipe in {name} of B-{bid}", file=sys.stderr)
                return 1
            if len(cell) > 1200:
                print(f"{name} of B-{bid} is {len(cell)} chars", file=sys.stderr)
                return 1
        new_lines.append("| " + " | ".join(cells) + " |")

    updated = body[: last_idx + 1] + new_lines + body[last_idx + 1 :]
    out = "\n".join(updated)
    if trailing_nl or text.endswith("\n"):
        out += "\n"
    BACKLOG.write_bytes(out.replace("\n", newline).encode("utf-8"))
    print(f"filed {span} after B-{last_id}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
