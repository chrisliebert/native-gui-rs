"""Host and environment introspection.

This module also demonstrates MCP ``Context`` usage: the tool logs to the
client's log stream (never to stdout, which would corrupt the stdio transport).
"""

from __future__ import annotations

import os
import platform
import socket
import sys
from pathlib import Path
from typing import TYPE_CHECKING

from mcp.server.fastmcp import Context

from python_mcp_server.models import SystemInfo

if TYPE_CHECKING:  # pragma: no cover - typing only
    from mcp.server.fastmcp import FastMCP

_TOOL_NAME = "system_info"


def collect_system_info() -> SystemInfo:
    """Gather host, interpreter, and working-directory facts (no I/O beyond the OS)."""
    return SystemInfo(
        hostname=socket.gethostname(),
        platform=platform.system() or sys.platform,
        platform_release=platform.release(),
        architecture=platform.machine(),
        python_version=platform.python_version(),
        cpu_count=os.cpu_count() or 1,
        working_directory=str(Path.cwd()),
    )


async def system_info(ctx: Context) -> SystemInfo:
    """Report the host, Python runtime, and working directory of the server.

    Use this to discover which machine the server is running on before issuing
    filesystem reads.

    Returns:
        A ``SystemInfo`` describing the host and interpreter.
    """
    await ctx.debug(f"{_TOOL_NAME}: collecting environment facts")
    info = collect_system_info()
    await ctx.info(
        f"{_TOOL_NAME}: {info.platform} {info.platform_release} "
        f"({info.architecture}), Python {info.python_version}"
    )
    return info


def register(mcp: FastMCP) -> None:
    """Attach the system tool to *mcp*."""
    mcp.tool()(system_info)
