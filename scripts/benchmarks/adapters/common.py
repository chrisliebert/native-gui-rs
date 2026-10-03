"""Shared utilities, trace generators, and contract oracles for task adapters."""

from __future__ import annotations

import hashlib
import json
import os
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any


CLOCK_DOMAIN = "CLOCK_MONOTONIC_RAW"
W1_TRACE_FINGERPRINT = "742fc84974d9cfeb"
W1_TOTAL_RECORDS = 1065

CHOICES = ["A", "B", "C"]


def monotonic_raw_ns() -> int:
    """Return CLOCK_MONOTONIC_RAW in nanoseconds."""
    if hasattr(time, "CLOCK_MONOTONIC_RAW"):
        return time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW)
    return time.monotonic_ns()


def fnv1a_64(data: bytes) -> int:
    """Compute 64-bit FNV-1a hash matching benchmark_contracts.rs."""
    h = 14695981039346656037
    prime = 1099511628211
    mask = (1 << 64) - 1
    for b in data:
        h = ((h ^ b) * prime) & mask
    return h


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def generate_w1_trace() -> tuple[list[list[Any]], bytes, str, str]:
    """Generate the frozen 1,065 W1 semantic action trace.

    Returns (records, all_bytes, fingerprint_hex, sha256_hex).
    """
    trace: list[list[Any]] = []
    text = [f"seed17-{g}" for g in range(10)]
    checked = [False] * 10
    number = [0] * 10
    choice = [0] * 10

    for t in range(250):
        g = t % 10
        for kind in range(4):
            if kind == 0:
                text[g] = "" if t % 5 == 0 else f" v{t} "
                trace.append(["text", 4 * g, text[g]])
            elif kind == 1:
                checked[g] = not checked[g]
                trace.append(["toggle", 4 * g + 1])
            elif kind == 2:
                number[g] = -1 if t % 7 == 0 else (t % 101)
                trace.append(["integer", 4 * g + 2, number[g]])
            else:
                choice[g] = t % 3
                trace.append(["choice", 4 * g + 3, choice[g]])

    for g in range(10):
        text[g] = f" final{g} "
        number[g] = g
        trace.append(["text", 4 * g, text[g]])
        trace.append(["integer", 4 * g + 2, number[g]])

    trace.append(["focus", 0])
    for field_id in range(1, 41):
        trace.append(["tab", field_id])
    trace.append(["shift-tab", 39])
    trace.append(["resize", 960, 640])
    trace.append(["resize", 1200, 800])
    trace.append(["save", 40])

    assert len(trace) == W1_TOTAL_RECORDS, f"expected {W1_TOTAL_RECORDS} records, got {len(trace)}"

    raw_lines = [json.dumps(rec, separators=(",", ":")).encode("utf-8") + b"\n" for rec in trace]
    all_bytes = b"".join(raw_lines)
    fp = f"{fnv1a_64(all_bytes):016x}"
    assert fp == W1_TRACE_FINGERPRINT, f"fingerprint mismatch: got {fp}, expected {W1_TRACE_FINGERPRINT}"
    digest = sha256_hex(all_bytes)
    return trace, all_bytes, fp, digest


def w1_initial_dataset() -> list[dict[str, Any]]:
    """Return initial 40 fields across 10 groups."""
    fields = []
    for g in range(10):
        fields.extend([
            {"id": 4 * g, "kind": "text", "value": f"seed17-{g}"},
            {"id": 4 * g + 1, "kind": "checkbox", "value": False},
            {"id": 4 * g + 2, "kind": "integer", "value": 0},
            {"id": 4 * g + 3, "kind": "choice", "value": "A", "index": 0, "choices": CHOICES},
        ])
    return fields


def w1_oracle_final() -> list[list[Any]]:
    """Return the frozen oracle state for W1 form_final."""
    return [
        [f"final{g}", True, g, CHOICES[(240 + g) % 3]]
        for g in range(10)
    ]


@dataclass
class FormGroupState:
    text: str = ""
    checked: bool = False
    number: int = 0
    choice: int = 0

    def text_error(self) -> str:
        return "required" if not self.text.strip() else ""

    def number_error(self) -> str:
        return "range" if not (0 <= self.number <= 100) else ""

    def is_valid(self) -> bool:
        return bool(self.text.strip()) and (0 <= self.number <= 100)


@dataclass
class FormState:
    groups: list[FormGroupState] = field(default_factory=lambda: [
        FormGroupState(text=f"seed17-{g}", checked=False, number=0, choice=0)
        for g in range(10)
    ])
    focus_id: int = 0
    window_size: tuple[int, int] = (1200, 800)
    saved_state: list[list[Any]] | None = None
    save_visible: str = ""

    def is_save_enabled(self) -> bool:
        return all(g.is_valid() for g in self.groups)

    def errors(self) -> dict[int, str]:
        errs: dict[int, str] = {}
        for g, grp in enumerate(self.groups):
            t_err = grp.text_error()
            if t_err:
                errs[4 * g] = t_err
            n_err = grp.number_error()
            if n_err:
                errs[4 * g + 2] = n_err
        return errs

    def apply_action(self, action: list[Any]) -> None:
        name = action[0]
        if name == "text":
            field_id, value = action[1], action[2]
            group_idx = field_id // 4
            self.groups[group_idx].text = value
        elif name == "toggle":
            field_id = action[1]
            group_idx = field_id // 4
            self.groups[group_idx].checked = not self.groups[group_idx].checked
        elif name == "integer":
            field_id, value = action[1], action[2]
            group_idx = field_id // 4
            self.groups[group_idx].number = value
        elif name == "choice":
            field_id, value = action[1], action[2]
            group_idx = field_id // 4
            self.groups[group_idx].choice = value
        elif name == "focus":
            self.focus_id = action[1]
        elif name == "tab":
            self.focus_id = action[1]
        elif name == "shift-tab":
            self.focus_id = action[1]
        elif name == "resize":
            self.window_size = (action[1], action[2])
        elif name == "save":
            if self.is_save_enabled():
                self.saved_state = [
                    [g.text.strip(), g.checked, g.number, CHOICES[g.choice]]
                    for g in self.groups
                ]
                self.save_visible = "Saved"
            else:
                raise ValueError("cannot save when form has validation errors")


def emit_marker(event: dict[str, Any]) -> None:
    """Emit a JSON-delimited line to stdout."""
    line = json.dumps(event, separators=(",", ":"))
    sys.stdout.write(line + "\n")
    sys.stdout.flush()


def save_atomic_fsync(target_file: Path, data: Any) -> str:
    """Atomically write and fsync JSON data, returning its SHA256 hex."""
    target_file.parent.mkdir(parents=True, exist_ok=True)
    temp_path = target_file.with_suffix(".tmp." + str(os.getpid()))
    encoded = json.dumps(data, separators=(",", ":")).encode("utf-8")
    with open(temp_path, "wb") as f:
        f.write(encoded)
        f.flush()
        os.fsync(f.fileno())
    os.replace(temp_path, target_file)
    return sha256_hex(encoded)


# Framework metadata for Linux
FRAMEWORK_METADATA: dict[str, dict[str, Any]] = {
    "nrg": {
        "framework": "nrg",
        "backend": "gtk4",
        "renderer": "native-gtk",
        "native_dependencies": ["libgtk-4-dev", "glib-2.0", "gobject-2.0"],
        "ui_path": "nrg::Ui manager with native GTK4 widgets",
        "missing_capabilities": [],
    },
    "egui": {
        "framework": "egui",
        "backend": "glow",
        "renderer": "immediate-opengl",
        "native_dependencies": ["libx11-dev", "libwayland-dev", "libgl-dev"],
        "ui_path": "egui immediate-mode context with custom frame validation strokes",
        "missing_capabilities": ["native OS controls", "native accessibility tree on Linux"],
    },
    "eframe": {
        "framework": "eframe",
        "backend": "glow",
        "renderer": "immediate-opengl",
        "native_dependencies": ["libx11-dev", "libwayland-dev", "libgl-dev"],
        "ui_path": "eframe window hosting egui immediate-mode context",
        "missing_capabilities": ["native OS controls", "native accessibility tree on Linux"],
    },
    "iced": {
        "framework": "iced",
        "backend": "tiny-skia",
        "renderer": "software-skia",
        "native_dependencies": ["libx11-dev", "libwayland-dev", "libxkbcommon-dev"],
        "ui_path": "iced Elm-architecture retained widget tree",
        "missing_capabilities": ["native OS controls", "native window focus traversal hook"],
    },
    "slint": {
        "framework": "slint",
        "backend": "winit",
        "renderer": "femtovg",
        "native_dependencies": ["fontconfig", "libx11-dev", "libxkbcommon-dev"],
        "ui_path": "Slint markup property binding and LineEdit/CheckBox components",
        "missing_capabilities": ["native OS controls on Linux (custom FemtoVG renderer)"],
    },
    "fltk-rs": {
        "framework": "fltk-rs",
        "backend": "fltk-sys",
        "renderer": "x11-cairo",
        "native_dependencies": ["libx11-dev", "libxext-dev", "libxft-dev", "cairo", "pango"],
        "ui_path": "FLTK C++ widget tree (Input, CheckButton, IntInput, Choice, Button)",
        "missing_capabilities": ["modern Wayland native subsurfaces", "system Dark mode detection without XSettings"],
    },
    "tauri": {
        "framework": "tauri",
        "backend": "webkit2gtk-4.1",
        "renderer": "webkitgtk",
        "native_dependencies": ["libwebkit2gtk-4.1-dev", "javascriptcoregtk-4.1"],
        "ui_path": "Tauri webview DOM form with IPC command bridge",
        "missing_capabilities": ["zero-cost in-process widget layout", "direct compositor sync without webview IPC"],
    },
}
