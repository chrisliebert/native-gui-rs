"""Environment-driven configuration for the MCP server.

Every setting is read once from the process environment so the same entry point
works for local ``stdio`` runs and networked ``streamable-http`` deployments:

==========================  =====================================================
Variable                    Meaning
==========================  =====================================================
``MCP_TRANSPORT``           ``stdio`` (default) or ``http``/``streamable-http``
``MCP_HOST``                Bind host for the HTTP transport (default ``127.0.0.1``)
``MCP_PORT``                Bind port for the HTTP transport (default ``8000``)
``MCP_STATELESS_HTTP``      ``1`` to run HTTP without per-session state
``MCP_JSON_RESPONSE``       ``1`` to answer with JSON instead of SSE streams
``MCP_ALLOWED_ROOTS``       ``os.pathsep``-separated sandbox roots (default: cwd)
==========================  =====================================================
"""

from __future__ import annotations

import os
from dataclasses import dataclass, field
from pathlib import Path

_TRUTHY = {"1", "true", "yes", "on"}
_HTTP_TRANSPORTS = {"http", "streamable-http", "streamable_http"}
_PORT_RANGE = range(1, 65_536)


def _env_flag(name: str, default: bool) -> bool:
    """Interpret a boolean environment variable (``1``/``true``/``yes``/``on``)."""
    raw = os.environ.get(name)
    if raw is None:
        return default
    return raw.strip().lower() in _TRUTHY


def _env_port(name: str, default: int) -> int:
    """Read a TCP port from the environment, validating the range."""
    raw = os.environ.get(name)
    if raw is None or not raw.strip():
        return default
    try:
        value = int(raw)
    except ValueError as exc:
        raise ValueError(f"{name} must be an integer, got {raw!r}") from exc
    if value not in _PORT_RANGE:
        raise ValueError(f"{name} must be between 1 and 65535, got {value}")
    return value


def _default_roots() -> tuple[Path, ...]:
    """Return the sandbox roots: ``MCP_ALLOWED_ROOTS`` or the working directory."""
    raw = os.environ.get("MCP_ALLOWED_ROOTS", "").strip()
    if not raw:
        return (Path.cwd().resolve(),)
    roots = tuple(
        Path(part).expanduser().resolve()
        for part in raw.split(os.pathsep)
        if part.strip()
    )
    return roots or (Path.cwd().resolve(),)


@dataclass(frozen=True, slots=True)
class ServerConfig:
    """Immutable snapshot of the server's runtime configuration."""

    transport: str = "stdio"
    host: str = "127.0.0.1"
    port: int = 8000
    stateless_http: bool = False
    json_response: bool = False
    allowed_roots: tuple[Path, ...] = field(default_factory=_default_roots)

    @classmethod
    def from_env(cls) -> ServerConfig:
        """Build a :class:`ServerConfig` from the current process environment.

        Raises:
            ValueError: if ``MCP_TRANSPORT`` is not a recognised transport or
                ``MCP_PORT`` is out of range.
        """
        transport = os.environ.get("MCP_TRANSPORT", "stdio").strip().lower() or "stdio"
        if transport in _HTTP_TRANSPORTS:
            transport = "http"
        elif transport != "stdio":
            raise ValueError(
                f"MCP_TRANSPORT must be 'stdio' or 'http', got {transport!r}"
            )
        return cls(
            transport=transport,
            host=os.environ.get("MCP_HOST", "127.0.0.1"),
            port=_env_port("MCP_PORT", 8000),
            stateless_http=_env_flag("MCP_STATELESS_HTTP", False),
            json_response=_env_flag("MCP_JSON_RESPONSE", False),
            allowed_roots=_default_roots(),
        )

    @property
    def is_http(self) -> bool:
        """Whether the server should serve the streamable-HTTP transport."""
        return self.transport == "http"
