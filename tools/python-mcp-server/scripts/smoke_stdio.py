"""End-to-end smoke test: drive the server over the real stdio transport.

Run with ``uv run python scripts/smoke_stdio.py``. It launches the server as a
subprocess, initialises a client session, lists the tools, calls two of them,
and reads a resource — exercising the same path a real MCP client uses.
"""

from __future__ import annotations

import asyncio
import json
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from pydantic import AnyUrl


async def main() -> int:
    params = StdioServerParameters(
        command=sys.executable,
        args=["-m", "python_mcp_server"],
    )
    async with (
        stdio_client(params) as (read, write),
        ClientSession(read, write) as session,
    ):
        await session.initialize()

        tools = sorted(tool.name for tool in (await session.list_tools()).tools)
        print(f"tools ({len(tools)}): {tools}")

        calc = await session.call_tool(
            "evaluate_expression", {"expression": "sqrt(2) * pi"}
        )
        print(f"evaluate_expression: {json.dumps(calc.structuredContent)}")

        info = await session.call_tool("system_info", {})
        print(f"system_info structured: {bool(info.structuredContent)}")

        roots = await session.read_resource(AnyUrl("resource://workspace/roots"))
        print(f"resource://workspace/roots -> {roots.contents[0].text!r}")
    return 0


if __name__ == "__main__":
    raise SystemExit(asyncio.run(main()))
