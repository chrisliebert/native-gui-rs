"""Locate optional local planning docs (backlog, roadmaps, spikes, audits).

Set NATIVE_GUI_PLANNING_DIR to that folder, or place it next to this
repository as `native-gui-docs`. Tooling skips these checks when the
folder is absent.
"""

from __future__ import annotations

import os
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent


def planning_dir() -> Path:
    override = os.environ.get("NATIVE_GUI_PLANNING_DIR")
    if override:
        return Path(override).expanduser().resolve()
    return (REPO_ROOT.parent / "native-gui-docs").resolve()


def backlog_path() -> Path:
    return planning_dir() / "backlog.md"
