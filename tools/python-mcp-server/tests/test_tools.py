"""Unit tests for the tool layer, the sandbox, and the registration surface."""

from __future__ import annotations

import asyncio

import pytest

from python_mcp_server import workspace
from python_mcp_server.security import PathAccessError
from python_mcp_server.tools import calc, files, system, text


class _StubContext:
    """Minimal async stand-in for ``mcp.server.fastmcp.Context``."""

    def __init__(self) -> None:
        self.messages: list[str] = []

    async def debug(self, message: str) -> None:
        self.messages.append(f"debug:{message}")

    async def info(self, message: str) -> None:
        self.messages.append(f"info:{message}")


@pytest.fixture()
def sandbox(tmp_path):
    """Point the active workspace at a temporary tree and populate it."""
    (tmp_path / "notes.txt").write_text(
        "Hello world. Hello again!\nSecond line here.\n", encoding="utf-8"
    )
    (tmp_path / "data").mkdir()
    (tmp_path / "data" / "nums.csv").write_text("a,b\n1,2\n", encoding="utf-8")
    (tmp_path / ".hidden").write_text("secret", encoding="utf-8")
    workspace.configure([tmp_path])
    try:
        yield tmp_path
    finally:
        workspace.reset()


def test_read_text_file_returns_content_and_stats(sandbox):
    result = files.read_text_file("notes.txt")
    assert result.content.startswith("Hello world.")
    assert result.truncated is False
    assert result.line_count == 2
    assert result.size_bytes > 0
    assert result.path.endswith("notes.txt")


def test_read_text_file_truncates(sandbox):
    result = files.read_text_file("notes.txt", max_bytes=5)
    assert result.truncated is True
    assert result.content == "Hello"
    assert result.size_bytes > 5


def test_read_text_file_rejects_escape(sandbox):
    with pytest.raises(PathAccessError):
        files.read_text_file(str(sandbox.parent / "elsewhere.txt"))


def test_read_text_file_rejects_directory(sandbox):
    with pytest.raises(IsADirectoryError):
        files.read_text_file("data")


def test_read_text_file_validates_max_bytes(sandbox):
    with pytest.raises(ValueError):
        files.read_text_file("notes.txt", max_bytes=0)


def test_list_directory_excludes_hidden_by_default(sandbox):
    listing = files.list_directory(".")
    names = {entry.name for entry in listing.entries}
    assert {"notes.txt", "data"} <= names
    assert ".hidden" not in names


def test_list_directory_recursive_and_hidden(sandbox):
    listing = files.list_directory(".", recursive=True, include_hidden=True)
    names = {entry.name for entry in listing.entries}
    assert {"notes.txt", "data", "nums.csv", ".hidden"} <= names
    assert all(
        entry.kind in {"file", "directory", "symlink", "other"}
        for entry in listing.entries
    )


def test_search_text_literal_case_insensitive(sandbox):
    result = files.search_text("hello", ignore_case=True)
    assert result.matches
    assert all("hello" in match.line.lower() for match in result.matches)
    assert result.files_scanned >= 1


def test_search_text_regex(sandbox):
    result = files.search_text(r"\d+,\d+", regex=True, path="data")
    assert len(result.matches) == 1
    assert result.matches[0].line_number == 2


def test_search_text_rejects_empty_pattern(sandbox):
    with pytest.raises(ValueError):
        files.search_text("")


def test_analyze_text_statistics():
    result = text.analyze_text("One two two.\nThree two one!", top_n=2)
    assert result.words == 6
    assert result.unique_words == 3
    assert result.lines == 2
    assert result.non_empty_lines == 2
    assert result.sentences == 2
    assert result.top_words[0].word == "two"
    assert result.top_words[0].count == 3


def test_analyze_text_rejects_negative_top_n():
    with pytest.raises(ValueError):
        text.analyze_text("hi", top_n=-1)


def test_evaluate_expression_arithmetic():
    result = calc.evaluate_expression("sqrt(2) * (3 + 4)")
    assert result.result == pytest.approx(9.899494936611665)
    assert calc.evaluate_expression("2 ** 10").formatted == "1024"
    assert calc.evaluate_expression("floor(7 / 2)").result == 3.0


@pytest.mark.parametrize(
    "expression",
    [
        "",
        "   ",
        "__import__('os').system('echo hi')",
        "open('x')",
        "(1).__class__",
        "[x for x in range(3)]",
        "lambda: 1",
        "1 +",
        "10 ** 100000",
    ],
)
def test_evaluate_expression_rejects_unsafe_input(expression):
    with pytest.raises(ValueError):
        calc.evaluate_expression(expression)


def test_evaluate_expression_rejects_non_finite():
    with pytest.raises(ValueError):
        calc.evaluate_expression("1 / 0")
    with pytest.raises(ValueError):
        calc.evaluate_expression("log(0)")


def test_system_info_tool_and_helper():
    stub = _StubContext()
    info = asyncio.run(system.system_info(stub))
    assert info.cpu_count >= 1
    assert info.architecture
    assert info.python_version.startswith("3.")
    assert info == system.collect_system_info()
    assert any(message.startswith("info:") for message in stub.messages)


def test_registered_tools_and_schemas_exclude_context():
    from python_mcp_server.server import mcp

    tools = {tool.name: tool for tool in asyncio.run(mcp.list_tools())}
    expected = {
        "read_text_file",
        "list_directory",
        "search_text",
        "analyze_text",
        "system_info",
        "evaluate_expression",
    }
    assert expected <= set(tools)
    properties = tools["system_info"].inputSchema.get("properties") or {}
    assert "ctx" not in properties
    assert properties == {}


def test_registered_resources_and_prompts():
    from python_mcp_server.server import mcp

    resources = {str(res.uri) for res in asyncio.run(mcp.list_resources())}
    prompts = {prompt.name for prompt in asyncio.run(mcp.list_prompts())}
    assert "resource://system/info" in resources
    assert "resource://workspace/roots" in resources
    assert {"summarize_file", "review_search_hits"} <= prompts
