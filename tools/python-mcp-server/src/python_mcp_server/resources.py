"""Read-only MCP resources that describe the server's environment and sandbox."""

from __future__ import annotations

import json
from typing import TYPE_CHECKING

from python_mcp_server import workspace
from python_mcp_server.tools.system import collect_system_info

if TYPE_CHECKING:  # pragma: no cover - typing only
    from mcp.server.fastmcp import FastMCP

_GUIDE = """\
# python-mcp-server

A small, sandboxed toolkit for local code and text work.

## Tools
- `read_text_file(path, max_bytes=64000, encoding="utf-8")` — read a bounded
  text file under a sandbox root.
- `list_directory(path=".", recursive=False, include_hidden=False, max_entries=1000)`
  — list files and folders under a sandbox root.
- `search_text(pattern, path=".", regex=False, ignore_case=False, max_matches=200, max_file_bytes=1000000)`
  — find a literal string or regular expression across files.
- `analyze_text(text, top_n=10)` — word/line/character statistics and the most
  frequent words.
- `system_info()` — host, architecture, Python version, and working directory.
- `evaluate_expression(expression)` — safely evaluate arithmetic (`sqrt(2)*pi`).

## Sandbox
File tools may only touch paths under the configured roots (the working
directory by default, or `MCP_ALLOWED_ROOTS`).
"""


def register(mcp: FastMCP) -> None:
    """Attach the server's resources to *mcp*."""

    @mcp.resource("resource://system/info")
    def system_info_resource() -> str:
        """The host and Python environment as a JSON object."""
        return collect_system_info().model_dump_json(indent=2)

    @mcp.resource("resource://workspace/roots")
    def workspace_roots_resource() -> str:
        """The sandbox roots the file tools may read, as a JSON array."""
        roots = [str(root) for root in workspace.active().roots]
        return json.dumps(roots, indent=2)

    @mcp.resource("resource://server/guide")
    def guide_resource() -> str:
        """A short usage guide for this server's tools and sandbox rules."""
        return _GUIDE
