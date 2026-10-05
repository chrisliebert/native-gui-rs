"""Filesystem tools: read, list, and search — all constrained to the sandbox roots."""

from __future__ import annotations

import re
from collections.abc import Iterator
from pathlib import Path
from typing import TYPE_CHECKING

from python_mcp_server import workspace
from python_mcp_server.models import (
    DirectoryEntry,
    DirectoryListing,
    FileContent,
    SearchMatch,
    SearchResult,
)

if TYPE_CHECKING:  # pragma: no cover - typing only
    from mcp.server.fastmcp import FastMCP

_MAX_LINE_CHARS = 400


def _kind(path: Path) -> str:
    """Classify a filesystem entry as file, directory, symlink, or other."""
    if path.is_symlink():
        return "symlink"
    if path.is_dir():
        return "directory"
    if path.is_file():
        return "file"
    return "other"


def _is_hidden(path: Path, root: Path) -> bool:
    """Whether any path segment below *root* starts with a dot."""
    try:
        parts = path.relative_to(root).parts
    except ValueError:  # pragma: no cover - defensive
        return False
    return any(part.startswith(".") for part in parts)


def _walk(root: Path, recursive: bool, include_hidden: bool) -> Iterator[Path]:
    """Yield entries beneath *root*, optionally recursing and skipping dotfiles."""
    if root.is_file():
        yield root
        return
    candidates = root.rglob("*") if recursive else root.iterdir()
    for child in candidates:
        if not include_hidden and _is_hidden(child, root):
            continue
        yield child


def read_text_file(
    path: str,
    max_bytes: int = 64_000,
    encoding: str = "utf-8",
) -> FileContent:
    """Read a text file inside the sandbox and return its bounded contents.

    Args:
        path: File to read — absolute, or relative to the primary sandbox root.
        max_bytes: Maximum number of bytes to return. Larger files are cut to
            this many bytes and flagged with ``truncated=True``.
        encoding: Text codec used to decode the bytes.

    Returns:
        A ``FileContent`` with the decoded text plus size and line statistics.

    Raises:
        ValueError: if ``max_bytes`` is not positive.
        PathAccessError: if ``path`` escapes the allowed roots.
        FileNotFoundError: if the file does not exist.
        IsADirectoryError: if ``path`` points at a directory.
    """
    if max_bytes <= 0:
        raise ValueError("max_bytes must be positive")
    target = workspace.active().resolve(path)
    if target.is_dir():
        raise IsADirectoryError(f"{target} is a directory; use list_directory instead")
    with target.open("rb") as handle:
        raw = handle.read(max_bytes + 1)
    truncated = len(raw) > max_bytes
    if truncated:
        raw = raw[:max_bytes]
    text = raw.decode(encoding, errors="replace")
    return FileContent(
        path=str(target),
        encoding=encoding,
        size_bytes=target.stat().st_size,
        truncated=truncated,
        line_count=len(text.splitlines()),
        content=text,
    )


def list_directory(
    path: str = ".",
    recursive: bool = False,
    include_hidden: bool = False,
    max_entries: int = 1_000,
) -> DirectoryListing:
    """List the entries of a directory inside the sandbox.

    Args:
        path: Directory to list — absolute, or relative to the primary sandbox
            root.
        recursive: Walk sub-directories as well as the immediate children.
        include_hidden: Include entries whose name starts with a dot.
        max_entries: Upper bound on the number of entries returned.

    Returns:
        A ``DirectoryListing`` sorted case-insensitively by path.

    Raises:
        ValueError: if ``max_entries`` is not positive.
        PathAccessError: if ``path`` escapes the allowed roots.
        NotADirectoryError: if ``path`` is not a directory.
    """
    if max_entries <= 0:
        raise ValueError("max_entries must be positive")
    root = workspace.active().resolve(path)
    if not root.is_dir():
        raise NotADirectoryError(f"{root} is not a directory")

    collected: list[Path] = []
    truncated = False
    for child in _walk(root, recursive, include_hidden):
        collected.append(child)
        if len(collected) > max_entries:
            collected.pop()
            truncated = True
            break
    collected.sort(key=lambda item: str(item).lower())

    entries: list[DirectoryEntry] = []
    for child in collected:
        try:
            size = child.stat().st_size if child.is_file() else None
        except OSError:  # pragma: no cover - races/inaccessible entries
            size = None
        entries.append(
            DirectoryEntry(
                name=child.name,
                path=str(child),
                kind=_kind(child),
                size_bytes=size,
            )
        )
    return DirectoryListing(
        path=str(root),
        recursive=recursive,
        entries=entries,
        truncated=truncated,
    )


def search_text(
    pattern: str,
    path: str = ".",
    regex: bool = False,
    ignore_case: bool = False,
    max_matches: int = 200,
    max_file_bytes: int = 1_000_000,
) -> SearchResult:
    """Search for a literal string or regular expression across files in the sandbox.

    Args:
        pattern: The text (or regular expression) to find.
        path: A file or directory to search — must live under an allowed root.
        regex: Treat ``pattern`` as a Python regular expression when ``True``,
            otherwise match it literally.
        ignore_case: Match without regard to letter case.
        max_matches: Upper bound on the number of matches returned.
        max_file_bytes: Skip files larger than this many bytes.

    Returns:
        A ``SearchResult`` describing every match and how many files were read.

    Raises:
        ValueError: if ``pattern`` is empty or ``max_matches`` is not positive.
        PathAccessError: if ``path`` escapes the allowed roots.
        FileNotFoundError: if ``path`` does not exist.
    """
    if not pattern:
        raise ValueError("pattern must not be empty")
    if max_matches <= 0:
        raise ValueError("max_matches must be positive")
    root = workspace.active().resolve(path)
    if not root.exists():
        raise FileNotFoundError(f"{root} does not exist")

    flags = re.IGNORECASE if ignore_case else 0
    compiled = re.compile(pattern if regex else re.escape(pattern), flags)

    matches: list[SearchMatch] = []
    files_scanned = 0
    truncated = False
    for candidate in _walk(root, recursive=True, include_hidden=False):
        if not candidate.is_file():
            continue
        if len(matches) >= max_matches:
            truncated = True
            break
        try:
            if candidate.stat().st_size > max_file_bytes:
                continue
            text = candidate.read_text(encoding="utf-8", errors="replace")
        except OSError:  # pragma: no cover - unreadable files are skipped
            continue
        files_scanned += 1
        for number, line in enumerate(text.splitlines(), start=1):
            hit = compiled.search(line)
            if hit is None:
                continue
            matches.append(
                SearchMatch(
                    path=str(candidate),
                    line_number=number,
                    line=line.strip()[:_MAX_LINE_CHARS],
                    column=hit.start() + 1,
                )
            )
            if len(matches) >= max_matches:
                truncated = True
                break
    return SearchResult(
        pattern=pattern,
        regex=regex,
        ignore_case=ignore_case,
        matches=matches,
        files_scanned=files_scanned,
        truncated=truncated,
    )


def register(mcp: FastMCP) -> None:
    """Attach the filesystem tools to *mcp* (docstrings become descriptions)."""
    mcp.tool()(read_text_file)
    mcp.tool()(list_directory)
    mcp.tool()(search_text)
