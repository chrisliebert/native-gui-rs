"""Tool modules.

Each module exposes a ``register(mcp)`` function that attaches its functions to
a :class:`~mcp.server.fastmcp.FastMCP` instance.
"""

from __future__ import annotations

from python_mcp_server.tools import calc, files, system, text

__all__ = ["calc", "files", "system", "text"]
