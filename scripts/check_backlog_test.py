#!/usr/bin/env python3
"""Self-tests for ``scripts/check_backlog.py`` (backlog hygiene checker).

Fixtures are inline strings, so the suite runs from any directory and in the CI
hygiene job::

    python scripts/check_backlog_test.py
"""

from __future__ import annotations

import importlib.util
import io
import contextlib
import sys
import tempfile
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

ARCHIVE_HEADER = (
    "# Backlog Archive\n\n"
    "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |\n"
    "|----|----------|------|--------|--------|------------|------|----------------|\n"
)


def archive_row(
    row_id: str,
    *,
    status: str = "done",
    notes: str = "result note",
    item: str = "an item",
) -> str:
    return f"| {row_id} | P2 | {item} | a source | {status} |  | plan | {notes} |"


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

    def test_four_digit_ids_are_parsed_and_validated(self) -> None:
        # The table crossed B-999 in October 2026; a 3-digit-only regex made
        # every 4-digit row invisible to the checker instead of failing loudly.
        text = HEADER + row("B-1000", status="claimed") + "\n" + row("B-1001") + "\n"
        _, report = check_backlog.check(text)
        self.assertEqual(report["rows"], 2)
        self.assertTrue(
            any("B-1000" in issue and "without a claimant" in issue for issue in report["issues"]),
            report,
        )

    def test_four_digit_duplicate_id_is_an_issue(self) -> None:
        text = HEADER + row("B-1000") + "\n" + row("B-1000", item="dupe") + "\n"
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

    def test_archive_accepts_done_and_gated_rows(self) -> None:
        text = (
            ARCHIVE_HEADER
            + archive_row("B-001")
            + "\n"
            + archive_row(
                "B-002",
                status="gated",
                notes="GATE 2026-10-05 (wave 28 L10): closing lane: macOS runtime smoke.",
            )
            + "\n"
        )
        report = check_backlog.check_archive(text)
        self.assertEqual(report["issues"], [], report)
        self.assertEqual(report["warnings"], [], report)
        self.assertEqual(report["rows"], 2)
        self.assertEqual(report["done"], 1)
        self.assertEqual(report["gated"], 1)

    def test_archive_rejects_rows_that_are_still_open_or_claimed(self) -> None:
        for status in ("open", "claimed"):
            text = ARCHIVE_HEADER + archive_row("B-001", status=status) + "\n"
            report = check_backlog.check_archive(text)
            self.assertTrue(
                any("neither 'done' nor the gate marker 'gated'" in i for i in report["issues"]),
                (status, report),
            )

    def test_archive_rejects_gated_row_without_a_closing_lane(self) -> None:
        text = ARCHIVE_HEADER + archive_row("B-001", status="gated", notes="parked") + "\n"
        report = check_backlog.check_archive(text)
        self.assertTrue(any("closing lane" in issue for issue in report["issues"]), report)

    def test_archive_malformed_row_is_an_issue(self) -> None:
        text = ARCHIVE_HEADER + "| B-001 | P2 | only three cells |\n"
        report = check_backlog.check_archive(text)
        self.assertTrue(any("cells" in issue for issue in report["issues"]), report)

    def test_archive_duplicate_id_warns(self) -> None:
        text = ARCHIVE_HEADER + archive_row("B-001") + "\n" + archive_row("B-001") + "\n"
        report = check_backlog.check_archive(text)
        self.assertEqual(report["issues"], [], report)
        self.assertTrue(
            any("duplicate archive id" in warning for warning in report["warnings"]), report
        )

    def _write_tree(self, tmp: str, archive_text: str) -> Path:
        """Write docs/backlog.md + docs/backlog-archive.md under tmp."""
        docs = Path(tmp) / "docs"
        docs.mkdir(parents=True)
        backlog = docs / "backlog.md"
        backlog.write_text(HEADER + row("B-001") + "\n", encoding="utf-8")
        (docs / "backlog-archive.md").write_text(archive_text, encoding="utf-8")
        return backlog

    def test_check_archive_flag_rejects_an_unclosed_archived_row(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            backlog = self._write_tree(tmp, ARCHIVE_HEADER + archive_row("B-001", status="open") + "\n")
            with contextlib.redirect_stdout(io.StringIO()) as out:
                code = check_backlog.main(["--file", str(backlog), "--check-archive"])
            self.assertEqual(code, 1)
            self.assertIn("neither 'done' nor the gate marker", out.getvalue())

    def test_check_archive_flag_passes_on_a_closed_archive(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            backlog = self._write_tree(
                tmp,
                ARCHIVE_HEADER
                + archive_row("B-001")
                + "\n"
                + archive_row("B-002", status="gated", notes="closing lane: macOS capture lane")
                + "\n",
            )
            with contextlib.redirect_stdout(io.StringIO()):
                code = check_backlog.main(["--file", str(backlog), "--check-archive"])
            self.assertEqual(code, 0)

    def test_default_run_checks_the_archive_next_to_the_backlog(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            backlog = self._write_tree(tmp, ARCHIVE_HEADER + archive_row("B-001", status="open") + "\n")
            with contextlib.redirect_stdout(io.StringIO()) as out:
                code = check_backlog.main(["--file", str(backlog)])
            self.assertEqual(code, 1)
            self.assertIn("archive:", out.getvalue())

    def test_extracts_github_issues_and_ignores_false_prefixes(self) -> None:
        text = (
            HEADER
            + row("B-001", source="GitHub #94, #90 (review)")
            + "\n"
            + row(
                "B-002",
                source="intake",
                notes="Linked to https://github.com/org/repo/issues/95 and GH: #96, #97. Ignore PR #92 and line #5.",
            )
            + "\n"
            + row("B-003", source="PR #92 follow-up", notes="see #88 note only")
            + "\n"
            + row("B-004", source="intake", item="Issues #100 and #101")
            + "\n"
        )
        _, report = check_backlog.check(text)
        self.assertEqual(report["issues"], [])
        self.assertEqual(
            report["github_issues"],
            {
                "B-001": [90, 94],
                "B-002": [95, 96, 97],
                "B-004": [100, 101],
            },
        )

    def test_github_issue_filter_lists_matching_rows(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            backlog = self._write_tree(tmp, ARCHIVE_HEADER)
            backlog.write_text(
                HEADER
                + row("B-001", source="GH: #95")
                + "\n"
                + row("B-002", source="GH: #96, #95")
                + "\n"
                + row("B-003", source="GH: #97")
                + "\n",
                encoding="utf-8",
            )
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = check_backlog.main(["--file", str(backlog), "--github-issue", "95", "--json"])
            self.assertEqual(code, 0)
            import json

            data = json.loads(out.getvalue())
            self.assertEqual(data["rows"], ["B-001", "B-002"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
