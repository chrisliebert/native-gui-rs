#!/usr/bin/env python3
"""Fixture tests for ``scripts/check_agent_customization.py`` (B-852).

Fixtures are built in a temporary directory, so the suite runs from any
checkout and in the CI hygiene lanes::

    python scripts/check_agent_customization_test.py
"""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

# Keep the import from writing scripts/__pycache__.
sys.dont_write_bytecode = True

SCRIPT = Path(__file__).resolve().parent / "check_agent_customization.py"
SPEC = importlib.util.spec_from_file_location("check_agent_customization", SCRIPT)
check_agent_customization = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(check_agent_customization)

AGENT = """\
---
name: "{name}"
description: "Use when testing."
tools: [{tools}]
---
Body.
"""


def write(root: Path, relative: str, text: str) -> Path:
    path = root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")
    return path


class AgentTests(unittest.TestCase):
    def assert_error(self, path: Path, needle: str) -> None:
        errors, _ = check_agent_customization.agent_issues(path)
        self.assertTrue(any(needle in error for error in errors), errors)

    def test_valid_agent_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(Path(tmp), ".github/agents/demo.agent.md", AGENT.format(name="Demo", tools="read, search, 'demo/*'"))
            errors, warnings = check_agent_customization.agent_issues(path)
            self.assertEqual(errors, [])
            self.assertEqual(warnings, [])

    def test_missing_description_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".github/agents/demo.agent.md",
                "---\nname: Demo\ntools: [read]\n---\n",
            )
            self.assert_error(path, "description")

    def test_tab_in_frontmatter_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".github/agents/demo.agent.md",
                "---\nname: Demo\ndescription:\t'x'\ntools: [read]\n---\n",
            )
            self.assert_error(path, "tab character")

    def test_unbracketed_tools_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".github/agents/demo.agent.md",
                "---\nname: Demo\ndescription: 'x'\ntools: read, search\n---\n",
            )
            self.assert_error(path, "malformed 'tools'")

    def test_block_tools_list_is_accepted(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".github/agents/demo.agent.md",
                "---\nname: Demo\ndescription: 'x'\ntools:\n  - read\n  - search\n---\n",
            )
            errors, warnings = check_agent_customization.agent_issues(path)
            self.assertEqual(errors, [])
            self.assertEqual(warnings, [])

    def test_unknown_tool_token_warns_but_does_not_fail(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(Path(tmp), ".github/agents/demo.agent.md", AGENT.format(name="Demo", tools="telepathy"))
            errors, warnings = check_agent_customization.agent_issues(path)
            self.assertEqual(errors, [])
            self.assertTrue(any("unrecognized tool token" in warning for warning in warnings), warnings)


class InstructionTests(unittest.TestCase):
    def test_absolute_link_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                "AGENTS.md",
                "# Agents\n\n## Notes\n\nSee [x](file:///Users/someone/repo/FILE.md).\n",
            )
            errors, _ = check_agent_customization.instruction_issues(path)
            self.assertTrue(any("file:///" in error for error in errors), errors)

    def test_pattern_mentioned_in_code_is_not_flagged(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                "AGENTS.md",
                "# Agents\n\n## Notes\n\nUse `file:///abs/path` nowhere; see ``file:///x``.\n"
                "\n```text\nfile:///example/in/a/fence\n```\n",
            )
            errors, _ = check_agent_customization.instruction_issues(path)
            self.assertEqual(errors, [])

    def test_missing_section_heading_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(Path(tmp), "AGENTS.md", "# Agents\n\nProse only.\n")
            errors, _ = check_agent_customization.instruction_issues(path)
            self.assertTrue(any("## " in error for error in errors), errors)

    def test_tab_inside_a_fence_is_ignored(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                "AGENTS.md",
                "# Agents\n\n## Code\n\n```text\n\tcommand\tvalue\n```\n",
            )
            errors, warnings = check_agent_customization.instruction_issues(path)
            self.assertEqual(errors, [])
            self.assertEqual(warnings, [])

    def test_long_file_and_duplicate_bullets_warn(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            bullet = "- a duplicate bullet that is comfortably long enough"
            body = "# Agents\n\n## Notes\n\n" + f"{bullet}\n{bullet}\n"
            body += "".join(f"\nline {index}\n" for index in range(160))
            path = write(Path(tmp), "AGENTS.md", body)
            errors, warnings = check_agent_customization.instruction_issues(path)
            self.assertEqual(errors, [])
            self.assertTrue(any("context budget" in warning for warning in warnings), warnings)
            self.assertTrue(any("duplicated bullet" in warning for warning in warnings), warnings)


class CollectionTests(unittest.TestCase):
    def test_clean_tree_has_no_findings(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, ".github/agents/demo.agent.md", AGENT.format(name="Demo", tools="read"))
            write(root, "AGENTS.md", "# Agents\n\n## Build\n\n- one bullet long enough to count.\n")
            errors, warnings = check_agent_customization.collect_issues(root)
            self.assertEqual(errors, [])
            self.assertEqual(warnings, [])

    def test_duplicate_agent_name_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write(root, ".github/agents/one.agent.md", AGENT.format(name="Same", tools="read"))
            write(root, ".github/agents/two.agent.md", AGENT.format(name="Same", tools="read"))
            write(root, "AGENTS.md", "# Agents\n\n## Build\n")
            errors, _ = check_agent_customization.collect_issues(root)
            self.assertTrue(any("duplicate agent name" in error for error in errors), errors)


class McpTests(unittest.TestCase):
    def test_portable_mcp_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".vscode/mcp.json",
                '{"servers": {"native-gui": {"command": "cargo", "args": ["run", "-p", "native-gui-mcp"]}, "rustAnalyzer": {"command": "rust-analyzer-mcp"}}}',
            )
            errors, warnings = check_agent_customization.mcp_issues(path)
            self.assertEqual(errors, [])
            self.assertEqual(warnings, [])

    def test_windows_drive_path_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".vscode/mcp.json",
                '{"servers": {"test": {"command": "C:/Users/cbert/.cargo/bin/test.exe"}}}',
            )
            errors, _ = check_agent_customization.mcp_issues(path)
            self.assertTrue(any("hardcoded Windows drive path" in err for err in errors), errors)
            self.assertTrue(any("hardcoded '.exe'" in err for err in errors), errors)

    def test_home_path_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".vscode/mcp.json",
                '{"servers": {"test": {"command": "/home/chris/.cargo/bin/test"}}}',
            )
            errors, _ = check_agent_customization.mcp_issues(path)
            self.assertTrue(any("hardcoded user home directory" in err for err in errors), errors)

    def test_user_home_variable_is_an_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = write(
                Path(tmp),
                ".vscode/mcp.json",
                '{"servers": {"test": {"command": "${userHome}/.cargo/bin/test"}}}',
            )
            errors, _ = check_agent_customization.mcp_issues(path)
            self.assertTrue(any("${userHome}" in err for err in errors), errors)


if __name__ == "__main__":
    unittest.main()
