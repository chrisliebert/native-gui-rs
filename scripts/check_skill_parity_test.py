#!/usr/bin/env python3
"""Fixture tests for ``scripts/check_skill_parity.py`` (B-849).

Fixtures are built in a temporary directory, so the suite runs from any
checkout and in the CI hygiene lanes::

    python scripts/check_skill_parity_test.py
"""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

# Keep the import from writing scripts/__pycache__.
sys.dont_write_bytecode = True

SCRIPT = Path(__file__).resolve().parent / "check_skill_parity.py"
SPEC = importlib.util.spec_from_file_location("check_skill_parity", SCRIPT)
check_skill_parity = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(check_skill_parity)

VALID = "---\nname: {name}\ndescription: 'Use when testing the parity checker.'\n---\n\n# {name}\n"


def write_skill(root: Path, tree: str, name: str, text: str) -> Path:
    path = root / tree / name / "SKILL.md"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


class FrontmatterTests(unittest.TestCase):
    def test_valid_frontmatter_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write_skill(Path(tmp), ".agents/skills", "demo", VALID.format(name="demo"))
            self.assertEqual(check_skill_parity.frontmatter_issues(path, "demo"), [])

    def test_missing_frontmatter_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write_skill(Path(tmp), ".agents/skills", "demo", "# demo\n")
            issues = check_skill_parity.frontmatter_issues(path, "demo")
            self.assertTrue(any("leading YAML frontmatter" in issue for issue in issues))

    def test_unterminated_frontmatter_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write_skill(Path(tmp), ".agents/skills", "demo", "---\nname: demo\n")
            issues = check_skill_parity.frontmatter_issues(path, "demo")
            self.assertTrue(any("unterminated" in issue for issue in issues))

    def test_name_must_match_folder(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write_skill(Path(tmp), ".agents/skills", "demo", VALID.format(name="other"))
            issues = check_skill_parity.frontmatter_issues(path, "demo")
            self.assertTrue(any("folder name" in issue for issue in issues))

    def test_missing_description_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write_skill(Path(tmp), ".agents/skills", "demo", "---\nname: demo\n---\n")
            issues = check_skill_parity.frontmatter_issues(path, "demo")
            self.assertTrue(any("description" in issue for issue in issues))

    def test_tab_in_frontmatter_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            text = "---\nname: demo\ndescription:\t'x'\n---\n"
            path = write_skill(Path(tmp), ".agents/skills", "demo", text)
            issues = check_skill_parity.frontmatter_issues(path, "demo")
            self.assertTrue(any("tab character" in issue for issue in issues))


class ParityTests(unittest.TestCase):
    def test_identical_trees_are_clean(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_skill(root, ".agents/skills", "demo", VALID.format(name="demo"))
            write_skill(root, ".github/skills", "demo", VALID.format(name="demo"))
            self.assertEqual(check_skill_parity.collect_issues(root), [])

    def test_content_drift_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_skill(root, ".agents/skills", "demo", VALID.format(name="demo"))
            write_skill(root, ".github/skills", "demo", "# stale\n")
            issues = check_skill_parity.collect_issues(root)
            self.assertTrue(any("content differs" in issue for issue in issues))

    def test_missing_and_extra_files_are_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_skill(root, ".agents/skills", "demo", VALID.format(name="demo"))
            assets = root / ".agents/skills/demo/assets/template.txt"
            assets.parent.mkdir(parents=True)
            assets.write_text("t\n", encoding="utf-8")
            write_skill(root, ".github/skills", "demo", VALID.format(name="demo"))
            extra = root / ".github/skills/demo/stray.md"
            extra.write_text("x\n", encoding="utf-8")

            issues = check_skill_parity.collect_issues(root)
            self.assertTrue(any("assets/template.txt" in issue for issue in issues))
            self.assertTrue(any("stray.md" in issue for issue in issues))

    def test_missing_tree_is_reported(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_skill(root, ".agents/skills", "demo", VALID.format(name="demo"))
            issues = check_skill_parity.collect_issues(root)
            self.assertTrue(any("not found" in issue for issue in issues))

    def test_fix_restores_parity_and_is_idempotent(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_skill(root, ".agents/skills", "demo", VALID.format(name="demo"))
            assets = root / ".agents/skills/demo/assets/template.txt"
            assets.parent.mkdir(parents=True)
            assets.write_text("t\n", encoding="utf-8")
            write_skill(root, ".github/skills", "demo", "# stale\n")

            actions = check_skill_parity.apply_fix(root)
            self.assertTrue(actions)
            self.assertEqual(check_skill_parity.collect_issues(root), [])
            self.assertEqual(check_skill_parity.apply_fix(root), [])


if __name__ == "__main__":
    unittest.main()
