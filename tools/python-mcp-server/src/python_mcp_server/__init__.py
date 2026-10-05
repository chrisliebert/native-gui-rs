"""python-mcp-server: a sandboxed FastMCP toolkit for local code and text work.

The package exposes :func:`main` for the ``python-mcp-server`` console script
and ``python -m python_mcp_server``; the FastMCP server itself lives in
:mod:`python_mcp_server.server`.
"""

from __future__ import annotations

__version__ = "0.1.0"
__all__ = ["__version__", "main"]


def main() -> None:
    """Entry point used by the console script and ``python -m``."""
    from python_mcp_server.server import run

    run()
