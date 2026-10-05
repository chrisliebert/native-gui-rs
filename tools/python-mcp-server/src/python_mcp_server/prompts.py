"""Reusable prompt templates exposed to MCP clients."""

from __future__ import annotations

from typing import TYPE_CHECKING

if TYPE_CHECKING:  # pragma: no cover - typing only
    from mcp.server.fastmcp import FastMCP


def register(mcp: FastMCP) -> None:
    """Attach the server's prompts to *mcp*."""

    @mcp.prompt()
    def summarize_file(path: str) -> str:
        """Ask the model to read a file and summarise it.

        Args:
            path: Path of the file to summarise (must be inside a sandbox root).
        """
        return (
            f"Use the read_text_file tool to read {path!r}, then summarise it in "
            "three bullet points: its purpose, its structure, and anything that "
            "looks wrong or worth changing."
        )

    @mcp.prompt()
    def review_search_hits(pattern: str, path: str = ".") -> str:
        """Ask the model to review every hit of a search and group them.

        Args:
            pattern: The text or regular expression to search for.
            path: File or directory to search.
        """
        return (
            f"Call search_text with pattern={pattern!r} and path={path!r}, then "
            "group the matches by file and flag any that look like a bug, a "
            "leftover debug statement, or a TODO that should be tracked."
        )
