#!/usr/bin/env python3
"""Unit tests for size-probe measurement script (B-826 / LEAN-P5)."""

from __future__ import annotations

import unittest
from pathlib import Path

import measure


class TestSizeProbe(unittest.TestCase):
    def test_os_detection(self) -> None:
        os_name = measure.detect_os()
        self.assertIn(os_name, ["linux", "windows", "macos"])

    def test_default_backends(self) -> None:
        self.assertEqual(measure.default_backend_for_os("linux"), "gtk")
        self.assertEqual(measure.default_backend_for_os("windows"), "windows")
        self.assertEqual(measure.default_backend_for_os("macos"), "cocoa")
        self.assertEqual(measure.default_backend_for_os("unknown"), "mock")

    def test_feature_flags(self) -> None:
        self.assertEqual(measure.feature_flag_for_backend("gtk"), ["--features", "gtk-backend"])
        self.assertEqual(measure.feature_flag_for_backend("windows"), ["--features", "windows-backend"])
        self.assertEqual(measure.feature_flag_for_backend("cocoa"), ["--features", "cocoa-backend"])
        self.assertEqual(measure.feature_flag_for_backend("mock"), ["--features", "mock"])

    def test_format_bytes(self) -> None:
        self.assertEqual(measure.format_bytes(500), "500 B")
        self.assertEqual(measure.format_bytes(2048), "2.0 KB")
        self.assertEqual(measure.format_bytes(1048576), "1.00 MB")
        self.assertEqual(measure.format_bytes(int(1.41 * 1024 * 1024)), "1.41 MB")

    def test_committed_budgets_structure(self) -> None:
        for os_name in ["linux", "windows", "macos"]:
            self.assertIn(os_name, measure.COMMITTED_BUDGETS)
            budgets = measure.COMMITTED_BUDGETS[os_name]
            self.assertIn("mock", budgets)
            for profile in ["release", "release-fast", "release-small"]:
                self.assertIn(profile, budgets["mock"])
                self.assertGreater(budgets["mock"][profile], 0)

        # Linux GTK baseline check
        gtk_budgets = measure.COMMITTED_BUDGETS["linux"]["gtk"]
        self.assertAlmostEqual(gtk_budgets["release-small"] / (1024 * 1024), 0.90, places=2)
        self.assertAlmostEqual(gtk_budgets["release"] / (1024 * 1024), 1.41, places=2)

    def test_tolerance_threshold_calculation(self) -> None:
        budget = 1_000_000
        tolerance = 0.05
        max_allowed = int(budget * (1.0 + tolerance))
        self.assertEqual(max_allowed, 1_050_000)

        # At budget: passes
        self.assertTrue(1_000_000 <= max_allowed)
        # At exactly +5%: passes
        self.assertTrue(1_050_000 <= max_allowed)
        # At +5.1%: fails
        self.assertFalse(1_050_001 <= max_allowed)


if __name__ == "__main__":
    unittest.main()
