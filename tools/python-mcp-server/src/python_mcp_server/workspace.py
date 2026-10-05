"""Process-wide access to the active :class:`~python_mcp_server.security.Workspace`.

Tools call :func:`active`; the FastMCP lifespan calls :func:`configure` at
startup. When a tool is exercised directly (unit tests, REPL), :func:`active`
lazily configures a workspace from the environment so the tools are never
unusable.
"""

from __future__ import annotations

from collections.abc import Iterable
from pathlib import Path

from python_mcp_server.config import ServerConfig
from python_mcp_server.security import Workspace

_ACTIVE: Workspace | None = None


def configure(roots: Iterable[Path | str]) -> Workspace:
    """Install a new active workspace and return it."""
    global _ACTIVE
    _ACTIVE = Workspace(roots)
    return _ACTIVE


def active() -> Workspace:
    """Return the active workspace, creating one from the environment if needed."""
    global _ACTIVE
    if _ACTIVE is None:
        _ACTIVE = Workspace(ServerConfig.from_env().allowed_roots)
    return _ACTIVE


def reset() -> None:
    """Drop the active workspace (used by tests)."""
    global _ACTIVE
    _ACTIVE = None
