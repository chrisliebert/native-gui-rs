#!/usr/bin/env python3
"""Fixtures for ``check_book_samples.py``."""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
SCRIPT = Path(__file__).with_name("check_book_samples.py")
SPEC = importlib.util.spec_from_file_location("check_book_samples", SCRIPT)
check_book_samples = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
sys.modules[SPEC.name] = check_book_samples
SPEC.loader.exec_module(check_book_samples)


class SampleExtractionTests(unittest.TestCase):
    def test_only_explicit_marker_classifies_as_standalone(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "chapter.md").write_text(
                "```rust\nlet fragment = 1;\n```\n\n"
                "<!-- sample: standalone -->\n```rust\nfn main() {}\n```\n",
                encoding="utf-8",
            )
            samples = check_book_samples.extract_samples(root)
        self.assertEqual([item.classification for item in samples], ["fragment", "standalone"])

    def test_compile_reports_bad_explicit_sample(self) -> None:
        sample = check_book_samples.Sample("chapter.md", 1, "standalone", "fn main( {")
        failures = check_book_samples.compile_standalone([sample])
        self.assertEqual(len(failures), 1)
        self.assertIn("chapter.md:1", failures[0])


if __name__ == "__main__":
    unittest.main()