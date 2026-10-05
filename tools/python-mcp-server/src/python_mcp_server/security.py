"""Path sandboxing for the filesystem tools.

Every path a tool receives is funnelled through :meth:`Workspace.resolve`,
which rejects anything that resolves outside the configured roots. This keeps
``..`` traversal, absolute escapes, and symlinked escapes out of the file
tools without relying on the caller.
"""

from __future__ import annotations

from collections.abc import Iterable
from pathlib import Path


class PathAccessError(ValueError):
    """Raised when a requested path escapes the allowed roots."""


class Workspace:
    """A set of allowed root directories that file tools may read."""

    __slots__ = ("_roots",)

    def __init__(self, roots: Iterable[Path | str]) -> None:
        resolved = tuple(Path(root).expanduser().resolve() for root in roots)
        if not resolved:
            raise PathAccessError("at least one allowed root is required")
        self._roots = resolved

    @property
    def roots(self) -> tuple[Path, ...]:
        """The resolved roots this workspace exposes."""
        return self._roots

    def resolve(self, raw: str | Path) -> Path:
        """Resolve *raw* and guarantee the result lives under an allowed root.

        Args:
            raw: An absolute path, or a path relative to the primary sandbox
                root.

        Returns:
            The fully resolved absolute path.

        Raises:
            PathAccessError: if the resolved path is outside every root.
        """
        candidate = Path(raw).expanduser()
        if not candidate.is_absolute():
            # Relative paths resolve against the primary (first) root so a
            # sandboxed client can address files without knowing the host's
            # working directory.
            candidate = self._roots[0] / candidate
        resolved = candidate.resolve()
        if self.contains(resolved):
            return resolved
        allowed = ", ".join(str(root) for root in self._roots)
        raise PathAccessError(f"{str(raw)!r} is outside the allowed roots ({allowed})")

    def contains(self, path: Path) -> bool:
        """Return ``True`` if *path* is one of the roots or nested under one."""
        return any(path == root or root in path.parents for root in self._roots)
