"""The FastMCP server instance, tool registration, and transport entry point."""

from __future__ import annotations

import logging
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager

from mcp.server.fastmcp import FastMCP

from python_mcp_server import prompts, resources, workspace
from python_mcp_server.config import ServerConfig
from python_mcp_server.tools import calc, files, system, text

logger = logging.getLogger("python_mcp_server")

INSTRUCTIONS = """\
python-mcp-server exposes a small, sandboxed toolkit for local code and text
work: read and search files, list directories, analyse text, inspect the host,
and evaluate arithmetic. File tools are confined to the configured sandbox
roots and return structured, bounded results.
"""


@asynccontextmanager
async def _lifespan(server: FastMCP) -> AsyncIterator[dict[str, object]]:
    """Configure shared state (the sandbox workspace) for the server's lifetime.

    The yielded mapping is available to tools through the request context as the
    lifespan context; the active workspace is also reachable via
    :func:`python_mcp_server.workspace.active`.
    """
    config = ServerConfig.from_env()
    active = workspace.configure(config.allowed_roots)
    logger.info("sandbox roots: %s", ", ".join(str(root) for root in active.roots))
    try:
        yield {"config": config, "workspace": active}
    finally:
        logger.info("python-mcp-server shutting down")


mcp = FastMCP(
    name="python-mcp-server",
    instructions=INSTRUCTIONS,
    lifespan=_lifespan,
)


def _register_all() -> None:
    """Register every tool, resource, and prompt on the shared server."""
    files.register(mcp)
    text.register(mcp)
    system.register(mcp)
    calc.register(mcp)
    resources.register(mcp)
    prompts.register(mcp)


_register_all()


def run() -> None:
    """Resolve configuration from the environment and serve the MCP transport.

    ``MCP_TRANSPORT=stdio`` (the default) speaks the stdio transport for local
    clients; ``MCP_TRANSPORT=http`` serves streamable-HTTP on ``MCP_HOST`` /
    ``MCP_PORT``. ``MCP_STATELESS_HTTP`` and ``MCP_JSON_RESPONSE`` tune the HTTP
    transport.
    """
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
    )
    config = ServerConfig.from_env()

    # FastMCP reads host/port/session settings from its Settings object.
    mcp.settings.host = config.host
    mcp.settings.port = config.port
    mcp.settings.stateless_http = config.stateless_http
    mcp.settings.json_response = config.json_response

    transport = "streamable-http" if config.is_http else "stdio"
    logger.info("starting python-mcp-server over %s", transport)
    mcp.run(transport=transport)


__all__ = ["INSTRUCTIONS", "mcp", "run"]
