#!/usr/bin/env python3
"""Fixture tests for ``scripts/check_all.py`` (B-853).

    python scripts/check_all_test.py
"""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

# Keep the import from writing scripts/__pycache__.
sys.dont_write_bytecode = True

SCRIPT = Path(__file__).resolve().parent / "check_all.py"
SPEC = importlib.util.spec_from_file_location("check_all", SCRIPT)
check_all = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(check_all)


class TableTests(unittest.TestCase):
    def test_ids_are_unique_and_scripts_exist(self) -> None:
        self.assertEqual(check_all.table_issues(Path(__file__).resolve().parent.parent), [])

    def test_missing_script_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            issues = check_all.table_issues(Path(tmp))
            self.assertTrue(issues)
            self.assertTrue(all("missing scripts/" in issue for issue in issues), issues)

    def test_check_ids_are_stable(self) -> None:
        ids = check_all.check_ids()
        self.assertIn("backlog", ids)
        self.assertIn("skill_parity", ids)
        self.assertIn("agent_customization", ids)
        self.assertIn("agent_guidance", ids)
        self.assertEqual(len(ids), len(set(ids)))


class SelectionTests(unittest.TestCase):
    def test_no_filter_returns_everything(self) -> None:
        self.assertEqual(len(check_all.select(None)), len(check_all.CHECKS))

    def test_only_selects_in_table_order(self) -> None:
        selected = [check[0] for check in check_all.select(["mojibake", "backlog"])]
        self.assertEqual(selected, ["backlog", "mojibake"])

    def test_unknown_id_is_rejected(self) -> None:
        with self.assertRaises(ValueError):
            check_all.select(["nope"])


if __name__ == "__main__":
    unittest.main()
