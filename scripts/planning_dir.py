"""Locate the private planning docs (backlog, roadmaps, spikes, audits).

They live in the `the-native-contract` repository under `native-gui-docs/`.
Set NATIVE_GUI_PLANNING_DIR to that directory, or clone the repository next
to this one as `the-native-contract`.
"""

from __future__ import annotations

import os
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent


def planning_dir() -> Path:
    override = os.environ.get("NATIVE_GUI_PLANNING_DIR")
    if override:
        return Path(override).expanduser().resolve()
    return (REPO_ROOT.parent / "the-native-contract" / "native-gui-docs").resolve()


def backlog_path() -> Path:
    return planning_dir() / "backlog.md"
