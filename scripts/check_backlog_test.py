#!/usr/bin/env python3
"""Self-tests for ``scripts/check_backlog.py`` (backlog hygiene checker).

Fixtures are inline strings, so the suite runs from any directory and in the CI
hygiene job::

    python scripts/check_backlog_test.py
"""

from __future__ import annotations

import importlib.util
import sys
import unittest
from datetime import datetime, timezone
from pathlib import Path

# Keep the import from rewriting scripts/__pycache__ (tracked until B-313).
sys.dont_write_bytecode = True

SCRIPT = Path(__file__).resolve().parent / "check_backlog.py"
SPEC = importlib.util.spec_from_file_location("check_backlog", SCRIPT)
check_backlog = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(check_backlog)

HEADER = (
    "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |\n"
    "|----|----------|------|--------|--------|------------|------|----------------|\n"
)


def row(
    row_id: str,
    *,
    priority: str = "P2",
    status: str = "open",
    claimed: str = "",
    plan: str = "plan",
    notes: str = "",
    item: str = "an item",
    source: str = "a source",
) -> str:
    return f"| {row_id} | {priority} | {item} | {source} | {status} | {claimed} | {plan} | {notes} |"


class CheckBacklogTests(unittest.TestCase):
    def test_clean_table_has_no_issues_or_warnings(self) -> None:
        text = HEADER + row("B-001") + "\n"
        _, report = check_backlog.check(text)
        self.assertEqual(report["issues"], [])
        self.assertEqual(report["warnings"], [])
        self.assertEqual(report["rows"], 1)

    def test_malformed_row_reports_cell_count(self) -> None:
        text = HEADER + "| B-001 | P2 | only three cells |\n"
        _, report = check_backlog.check(text)
        self.assertTrue(any("cells" in issue for issue in report["issues"]), report)

    def test_duplicate_id_is_an_issue(self) -> None:
        text = HEADER + row("B-001") + "\n" + row("B-001", item="dupe") + "\n"
        _, report = check_backlog.check(text)
        self.assertTrue(any("duplicate id" in issue for issue in report["issues"]), report)

    def test_invalid_priority_and_status(self) -> None:
        text = HEADER + row("B-001", priority="P9", status="wip") + "\n"
        _, report = check_backlog.check(text)
        self.assertTrue(any("invalid priority" in issue for issue in report["issues"]))
        self.assertTrue(any("invalid status" in issue for issue in report["issues"]))

    def test_claimed_row_without_claimant(self) -> None:
        text = HEADER + row("B-001", status="claimed") + "\n"
        _, report = check_backlog.check(text)
        self.assertTrue(any("without a claimant" in issue for issue in report["issues"]))

    def test_open_row_with_claim_text_warns(self) -> None:
        released = HEADER + row("B-001", claimed="dev 2026-09-13 10:00 UTC (released)") + "\n"
        _, report = check_backlog.check(released)
        self.assertEqual(report["issues"], [])
        self.assertTrue(
            any("open row carries claim text" in warning for warning in report["warnings"]),
            report,
        )

        clean = HEADER + row("B-002") + "\n"
        _, report = check_backlog.check(clean)
        self.assertEqual(report["warnings"], [])

    def test_done_row_without_note_warns(self) -> None:
        text = HEADER + row("B-001", status="done") + "\n"
        _, report = check_backlog.check(text)
        self.assertEqual(report["issues"], [])
        self.assertTrue(any("result note" in warning for warning in report["warnings"]))

    def test_blank_line_inside_table_is_an_issue(self) -> None:
        text = HEADER + row("B-001") + "\n\n" + row("B-002") + "\n"
        _, report = check_backlog.check(text)
        self.assertTrue(any("blank line inside the data table" in i for i in report["issues"]), report)

    def test_fix_removes_blank_line_and_preserves_crlf(self) -> None:
        text = (HEADER + row("B-001") + "\n\n" + row("B-002") + "\n").replace("\n", "\r\n")
        fixed, report = check_backlog.check(text, apply_fix=True)
        self.assertEqual(report["issues"], [])
        self.assertTrue(any("removed blank line" in fix for fix in report["fixes"]), report)
        self.assertNotIn("\n\n\n", fixed)
        self.assertNotIn("\n\n", fixed.replace("\r\n", "\n"))
        self.assertIn("\r\n", fixed)
        # the repaired text is clean
        _, again = check_backlog.check(fixed)
        self.assertEqual(again["issues"], [])

    def test_heading_inside_table_is_an_issue(self) -> None:
        text = HEADER + row("B-001") + "\n## Claiming rules\n" + row("B-002") + "\n"
        _, report = check_backlog.check(text)
        self.assertTrue(any("non-row line" in issue for issue in report["issues"]), report)

    def test_stale_claim_warns_and_fresh_claim_does_not(self) -> None:
        now = datetime(2026, 9, 13, 12, 0, tzinfo=timezone.utc)
        stale = HEADER + row("B-001", status="claimed", claimed="dev 2026-09-11 00:00 UTC") + "\n"
        _, report = check_backlog.check(stale, now=now)
        self.assertTrue(any("claim is" in warning for warning in report["warnings"]), report)

        fresh = HEADER + row("B-002", status="claimed", claimed="dev 2026-09-13 10:00 UTC") + "\n"
        _, report = check_backlog.check(fresh, now=now)
        self.assertEqual(report["warnings"], [])

    def test_date_only_claim_stamp_ages_from_end_of_day(self) -> None:
        now = datetime(2026, 9, 13, 12, 0, tzinfo=timezone.utc)
        aged = HEADER + row("B-001", status="claimed", claimed="dev 2026-09-10") + "\n"
        _, report = check_backlog.check(aged, now=now)
        self.assertTrue(any("claim is" in warning for warning in report["warnings"]), report)

        same_day = HEADER + row("B-002", status="claimed", claimed="dev 2026-09-13") + "\n"
        _, report = check_backlog.check(same_day, now=now)
        self.assertEqual(report["warnings"], [])

    def test_unknown_reference_warns_but_retired_ids_do_not(self) -> None:
        unknown = HEADER + row("B-001", notes="see B-999") + "\n"
        _, report = check_backlog.check(unknown)
        self.assertTrue(any("B-999" in warning for warning in report["warnings"]), report)

        retired = HEADER + row("B-002", notes="renumbered from B-291") + "\n"
        _, report = check_backlog.check(retired)
        self.assertEqual(report["warnings"], [])

    def test_fix_leaves_clean_rows_untouched(self) -> None:
        text = HEADER + row("B-001", notes="keeps `inline code` text") + "\n"
        _, report = check_backlog.check(text, apply_fix=True)
        self.assertEqual(report["issues"], [])
        self.assertEqual(report["fixes"], [])

    def test_fix_escapes_code_span_pipe_without_losing_text(self) -> None:
        text = HEADER + row("B-001", notes="keeps `a | b` text") + "\n"
        fixed, report = check_backlog.check(text, apply_fix=True)
        self.assertEqual(report["issues"], [])
        self.assertTrue(any("escaped raw pipe" in fix for fix in report["fixes"]), report)
        self.assertIn("a \\| b", fixed)
        self.assertIn("keeps `a", fixed)


if __name__ == "__main__":
    unittest.main(verbosity=2)
