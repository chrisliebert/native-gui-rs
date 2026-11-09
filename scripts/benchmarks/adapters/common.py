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


def require_synthetic_request(request: dict[str, Any]) -> None:
    """Refuse native admission for adapters that only simulate workload state."""
    if not isinstance(request, dict) or request.get("synthetic") is not True:
        raise ValueError(
            "native task adapter is not implemented; explicit synthetic=true is required"
        )


def read_synthetic_request(task: str, framework: str, synthetic: bool) -> dict[str, Any]:
    """Read an explicit fixture request without substituting malformed input."""
    line = "" if sys.stdin.isatty() else sys.stdin.readline()
    request = json.loads(line) if line else {"task": task, "framework": framework}
    if not isinstance(request, dict):
        raise ValueError("adapter start request must be a JSON object")
    if synthetic:
        if "synthetic" in request and request["synthetic"] is not True:
            raise ValueError("--synthetic conflicts with the start request")
        request["synthetic"] = True
    require_synthetic_request(request)
    return request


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
    """Atomically write and fsync data, returning its SHA256 hex."""
    target_file.parent.mkdir(parents=True, exist_ok=True)
    temp_path = target_file.with_suffix(".tmp." + str(os.getpid()))
    if isinstance(data, bytes):
        encoded = data
    elif isinstance(data, str):
        encoded = data.encode("utf-8")
    else:
        encoded = json.dumps(data, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    with open(temp_path, "wb") as f:
        f.write(encoded)
        f.flush()
        os.fsync(f.fileno())
    os.replace(temp_path, target_file)
    return sha256_hex(encoded)


# ---------------------------------------------------------------------------
# W2: Data Table Browser (BENCH-004 / B-773)
# ---------------------------------------------------------------------------

W2_SEED = 770
W2_SCROLL_ACTIONS = 1000
W2_JUMP_ACTIONS = 1000
W2_EDIT_ACTIONS = 100


def mix_64(seed: int, row: int, col: int) -> int:
    """Unsigned 64-bit mixer matching benchmark_contracts.rs and contract-v1.md."""
    mask = (1 << 64) - 1
    r_term = (row * 6364136223846793005) & mask
    c_term = (col * 1442695040888963407) & mask
    return ((seed ^ r_term) + c_term) & mask


def w2_cell(row: int, col: int) -> Any:
    """Compute cell(row, col) per BENCH-001/1.0.0 contract."""
    m = col % 4
    if m == 0:
        return mix_64(770, row, col) % 1000
    elif m == 1:
        padding = 256 if row % 10 == 0 else 8
        return f"r{row}/c{col}/café/雪/" + ("x" * padding)
    elif m == 2:
        return ((row + col) % 2 == 0)
    else:
        return (row // 7) % 100


def w2_row_bytes(row: int, columns: int = 8) -> bytes:
    """Canonical row encoding [id, [cells]] + LF."""
    values = [w2_cell(row, c) for c in range(columns)]
    return json.dumps([row, values], separators=(",", ":"), ensure_ascii=False).encode("utf-8") + b"\n"


def w2_jump_top(i: int, total_rows: int) -> int:
    """Compute requested jump top index per contract-v1.md line 175-176."""
    if i == 0:
        return 0
    elif i == 1:
        return (total_rows - 40) // 2
    elif i == 2:
        return total_rows - 40
    else:
        return mix_64(770, i, 0) % (total_rows - 39)


def w2_scroll_top(i: int, total_rows: int) -> int:
    """Compute requested scroll top index per contract-v1.md line 174."""
    return min((i * (total_rows - 40)) // 999, total_rows - 40)


def generate_w2_trace(rows: int = 10000, columns: int = 8) -> tuple[list[list[Any]], bytes, str, str]:
    """Generate the frozen W2 data-table action trace.

    Returns (records, all_bytes, fingerprint_hex, sha256_hex).
    """
    m_count = rows // 10
    trace: list[list[Any]] = [
        ["filter", "r mod 10==0"],
        ["sort", [[3, "asc"], [0, "desc"], ["id", "asc"]]],
    ]
    for i in range(1000):
        trace.append(["scroll", w2_scroll_top(i, m_count)])
    for i in range(1000):
        trace.append(["jump", w2_jump_top(i, m_count)])
    trace.append(["select", m_count // 2])
    for i in range(100):
        trace.append(["edit", i, 1, f"edit{i}"])
    trace.append(["export", m_count])

    raw_lines = [json.dumps(rec, separators=(",", ":"), ensure_ascii=False).encode("utf-8") + b"\n" for rec in trace]
    all_bytes = b"".join(raw_lines)
    fp = f"{fnv1a_64(all_bytes):016x}"
    digest = sha256_hex(all_bytes)
    return trace, all_bytes, fp, digest


def w2_initial_dataset(rows: int = 10000, columns: int = 8) -> tuple[bytes, str]:
    """Return dataset manifest bytes and sha256."""
    info = {
        "workload": "W2",
        "rows": rows,
        "columns": columns,
        "seed": W2_SEED,
        "profile": "resident",
    }
    encoded = json.dumps(info, separators=(",", ":"), sort_keys=True).encode("utf-8")
    return encoded, sha256_hex(encoded)


def w2_oracle(rows: int = 10000, columns: int = 8) -> dict[str, Any]:
    """Independent oracle for W2 data-table browser."""
    ids = [r for r in range(rows) if r % 10 == 0]
    ids.sort(key=lambda r: ((r // 7) % 100, -(mix_64(770, r, 0) % 1000), r))
    m_count = len(ids)
    ordered_rows = []
    for r in ids:
        row_cells = [w2_cell(r, c) for c in range(columns)]
        ordered_rows.append([r, row_cells])
    for i in range(min(100, m_count)):
        ordered_rows[i][1][1] = f"edit{i}"
    encoded_lines = [
        json.dumps(row, separators=(",", ":"), ensure_ascii=False).encode("utf-8") + b"\n"
        for row in ordered_rows
    ]
    export_bytes = b"".join(encoded_lines)
    export_digest = sha256_hex(export_bytes)
    return {
        "match_count": m_count,
        "ordered_ids": ids,
        "export_digest": export_digest,
        "export_visible": f"Exported {m_count}",
        "inspector_row": ordered_rows[m_count // 2],
    }


@dataclass
class TableState:
    total_rows: int = 10000
    columns: int = 8
    rows: list[list[Any]] = field(default_factory=list)
    filtered_rows: list[list[Any]] = field(default_factory=list)
    selected_row: list[Any] | None = None
    inspected_value: Any | None = None
    viewport: list[list[Any]] = field(default_factory=list)
    export_data: list[list[Any]] = field(default_factory=list)
    export_visible: str = ""
    export_digest: str = ""

    def __post_init__(self) -> None:
        if not self.rows:
            self.rows = [
                [r, [w2_cell(r, c) for c in range(self.columns)]]
                for r in range(self.total_rows)
            ]

    def apply_filter(self) -> None:
        self.filtered_rows = [row for row in self.rows if row[0] % 10 == 0]

    def apply_sort(self) -> None:
        self.filtered_rows.sort(key=lambda r: (r[1][3], -r[1][0], r[0]))

    def set_viewport(self, top_index: int, count: int = 40) -> None:
        self.viewport = self.filtered_rows[top_index : top_index + count]
        assert len(self.viewport) == count, f"expected {count} rows in viewport, got {len(self.viewport)}"

    def select_row(self, position: int) -> None:
        self.selected_row = self.filtered_rows[position]
        self.inspected_value = self.selected_row[1]

    def edit_cell(self, position: int, col: int, value: str) -> None:
        self.filtered_rows[position][1][col] = value

    def export(self) -> bytes:
        self.export_data = self.filtered_rows
        lines = [
            json.dumps(row, separators=(",", ":"), ensure_ascii=False).encode("utf-8") + b"\n"
            for row in self.export_data
        ]
        all_bytes = b"".join(lines)
        self.export_digest = sha256_hex(all_bytes)
        self.export_visible = f"Exported {len(self.filtered_rows)}"
        return all_bytes


# ---------------------------------------------------------------------------
# W3: Live Log Viewer (BENCH-004 / B-773)
# ---------------------------------------------------------------------------

W3_SEED = 771
W3_BATCH_LINES = 100
W3_BATCHES = 600
W3_PERIOD_MS = 100
W3_PROBES = 240
W3_SEARCHES = 60
W3_SCROLLS = 60
W3_QUEUE_CAPACITY = 10


def w3_log_line(i: int) -> str:
    """Format line i per contract-v1.md line 187."""
    level = "ERROR" if i % 100 == 0 else "INFO"
    return f"{i}:{level}:seed771\n"


def generate_w3_trace(operation: str = "loaded-probe", initial_lines: int = 100000) -> tuple[list[list[Any]], bytes, str, str]:
    """Generate W3 action trace.

    When operation is 'loaded-probe', generates 240 probe actions matching report.py.
    Otherwise generates the interleaved batch/probe/search/scroll trace (960 actions).
    Returns (records, all_bytes, fingerprint_hex, sha256_hex).
    """
    trace: list[list[Any]] = []
    if operation == "loaded-probe":
        for p in range(240):
            trace.append(["probe", p, f"probe{p}"])
    else:
        events: list[tuple[int, int, list[Any]]] = []
        for b in range(600):
            events.append((b * 100, 0, ["batch", b, 100, initial_lines + b * 100]))
        for p in range(240):
            events.append((p * 250, 1, ["probe", p, f"probe{p}"]))
        for k in range(60):
            events.append((k * 1000, 2, ["search", k, "ERROR"]))
            events.append((k * 1000 + 500, 2, ["scroll", k, (k * initial_lines) // 60]))
        events.sort(key=lambda item: (item[0], item[1]))
        trace = [item[2] for item in events]

    raw_lines = [json.dumps(rec, separators=(",", ":")).encode("utf-8") + b"\n" for rec in trace]
    all_bytes = b"".join(raw_lines)
    fp = f"{fnv1a_64(all_bytes):016x}"
    digest = sha256_hex(all_bytes)
    return trace, all_bytes, fp, digest


def w3_initial_dataset(initial_lines: int = 100000) -> tuple[bytes, str]:
    """Return dataset manifest bytes and sha256."""
    info = {
        "workload": "W3",
        "initial_lines": initial_lines,
        "seed": W3_SEED,
        "format": "<i>:<level>:seed771",
    }
    encoded = json.dumps(info, separators=(",", ":"), sort_keys=True).encode("utf-8")
    return encoded, sha256_hex(encoded)


def w3_oracle(initial_lines: int = 100000) -> dict[str, Any]:
    """Independent oracle for W3 live log viewer."""
    final_count = initial_lines + 60000
    error_count = (final_count - 1) // 100 + 1 if final_count > 0 else 0
    first_row = w3_log_line(0)
    middle_row = w3_log_line(final_count // 2)
    last_row = w3_log_line(final_count - 1)
    return {
        "initial_lines": initial_lines,
        "final_count": final_count,
        "error_count": error_count,
        "first_row": first_row.strip(),
        "middle_row": middle_row.strip(),
        "last_row": last_row.strip(),
    }


@dataclass
class LogState:
    initial_lines: int = 100000
    applied_count: int = 0
    accepted_count: int = 0
    rejected_count: int = 0
    lost_count: int = 0
    queue: list[tuple[int, int]] = field(default_factory=list)
    queue_capacity: int = 10
    max_queue_depth: int = 0
    probe_results: list[dict[str, Any]] = field(default_factory=list)
    search_results: list[dict[str, Any]] = field(default_factory=list)
    scroll_results: list[dict[str, Any]] = field(default_factory=list)
    first_row: str = ""
    middle_row: str = ""
    last_row: str = ""

    def __post_init__(self) -> None:
        self.applied_count = self.initial_lines
        self.accepted_count = self.initial_lines
        self.first_row = w3_log_line(0).strip()
        self.middle_row = w3_log_line(self.initial_lines // 2).strip()
        self.last_row = w3_log_line(self.initial_lines - 1).strip()

    def enqueue_batch(self, batch_id: int, count: int) -> bool:
        if len(self.queue) >= self.queue_capacity:
            self.rejected_count += count
            return False
        self.queue.append((batch_id, count))
        self.accepted_count += count
        if len(self.queue) > self.max_queue_depth:
            self.max_queue_depth = len(self.queue)
        return True

    def drain_queue(self) -> None:
        while self.queue:
            batch_id, count = self.queue.pop(0)
            self.applied_count += count
        final_count = self.applied_count
        self.middle_row = w3_log_line(final_count // 2).strip()
        self.last_row = w3_log_line(final_count - 1).strip()

    def apply_batch_immediate(self, batch_id: int, count: int) -> None:
        self.accepted_count += count
        self.applied_count += count
        final_count = self.applied_count
        self.middle_row = w3_log_line(final_count // 2).strip()
        self.last_row = w3_log_line(final_count - 1).strip()

    def apply_probe(self, probe_id: int, text: str) -> None:
        self.probe_results.append({
            "probe_id": probe_id,
            "text": text,
            "normalized": text.strip(),
            "valid": True,
        })

    def apply_search(self, search_id: int, term: str) -> dict[str, Any]:
        watermark = self.applied_count
        match_count = (watermark - 1) // 100 + 1 if watermark > 0 else 0
        last_match_id = ((watermark - 1) // 100) * 100 if watermark > 0 else 0
        last_text = w3_log_line(last_match_id).strip()
        result = {
            "search_id": search_id,
            "term": term,
            "watermark": watermark,
            "match_count": match_count,
            "last_match_id": last_match_id,
            "last_match_text": last_text,
        }
        self.search_results.append(result)
        return result

    def apply_scroll(self, scroll_id: int, top_id: int) -> list[str]:
        rows = [w3_log_line(top_id + offset).strip() for offset in range(40)]
        self.scroll_results.append({
            "scroll_id": scroll_id,
            "top_id": top_id,
            "count": len(rows),
        })
        return rows



# Framework metadata for Linux
FRAMEWORK_METADATA: dict[str, dict[str, Any]] = {
    "native-gui": {
        "framework": "native-gui",
        "backend": "gtk4",
        "renderer": "native-gtk",
        "native_dependencies": ["libgtk-4-dev", "glib-2.0", "gobject-2.0"],
        "ui_path": "native_gui::Ui manager with native GTK4 widgets",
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


# ---------------------------------------------------------------------------
# W2-L: Large-grid scenarios (BENCH-012 / B-783; contract BENCH-001/1.1.0)
# ---------------------------------------------------------------------------
#
# The frozen constants below mirror `contract-v1.json` -> `w2_large_grid`.
# `generate_w2l_trace` produces the canonical semantic trace whose FNV-1a
# fingerprint and export digest are ground-truth fixtures: the Rust conformance
# test in `crates/native-gui/tests/benchmark_contracts.rs` recomputes the fingerprint
# independently. No timing is taken here.

W2L_SEED = 770
W2L_ROWS = (10000, 100000, 1000000)
W2L_COLUMNS = (8, 32)
W2L_PROFILES = ("resident", "lazy")
W2L_SCENARIOS = (
    "populate",
    "sequential_scroll",
    "random_access",
    "filter",
    "sort",
    "edit",
    "update",
    "loaded_trace",
    "export_close",
)
W2L_SCROLL_ACTIONS = 1000
W2L_JUMP_ACTIONS = 1000
W2L_EDITS = 1000
W2L_UPDATE_BATCHES = 600
W2L_UPDATES_PER_BATCH = 100
W2L_LOADED_PROBES = 1000
W2L_EDIT_STRIDE = 7919
W2L_UPDATE_STRIDE = 7919
W2L_BAND_WIDTH = 8
W2L_VIEWPORT_ROWS = 40
W2L_PREDICATE_DIVISORS = (0, 100, 10, 1)
W2L_EMPTY_LABEL = "0 rows"


def w2l_scroll_top(i: int, rows: int) -> int:
    """Sequential-scroll top index, `floor(i*(N-40)/999)` (contract W2-L)."""
    return min((i * (rows - W2L_VIEWPORT_ROWS)) // (W2L_SCROLL_ACTIONS - 1), rows - W2L_VIEWPORT_ROWS)


def w2l_jump_top(i: int, rows: int) -> int:
    """Random-access jump top index (contract W2-L), first three overridden."""
    if i == 0:
        return 0
    if i == 1:
        return (rows - W2L_VIEWPORT_ROWS) // 2
    if i == 2:
        return rows - W2L_VIEWPORT_ROWS
    return mix_64(W2L_SEED, i, 0) % (rows - (W2L_VIEWPORT_ROWS - 1))


def w2l_band_start(i: int, columns: int) -> int:
    """Horizontal band start, `8*(i mod (C/8))` (contract W2-L random access)."""
    return W2L_BAND_WIDTH * (i % (columns // W2L_BAND_WIDTH))


def w2l_edit_row(i: int, rows: int) -> int:
    """Edited row for edit `i`, `(i*7919) mod N` (contract W2-L)."""
    return (i * W2L_EDIT_STRIDE) % rows


def w2l_update_row(j: int, rows: int) -> int:
    """Updated row for update sequence `j`, `(j*7919) mod N` (contract W2-L)."""
    return (j * W2L_UPDATE_STRIDE) % rows


def w2l_update_sequence(batches: int = W2L_UPDATE_BATCHES,
                        per_batch: int = W2L_UPDATES_PER_BATCH) -> int:
    """Total update count for the sustained-update scenario."""
    return batches * per_batch


def w2l_last_write_wins(rows: int, batches: int = W2L_UPDATE_BATCHES,
                        per_batch: int = W2L_UPDATES_PER_BATCH) -> dict[int, int]:
    """Independent last-write-wins oracle: row -> winning sequence number `j`."""
    applied: dict[int, int] = {}
    for j in range(w2l_update_sequence(batches, per_batch)):
        applied[w2l_update_row(j, rows)] = j
    return applied


def w2l_checkpoint_rows(rows: int) -> list[int]:
    """Populate first/middle/last viewport top rows (contract W2-L)."""
    return [0, (rows - W2L_VIEWPORT_ROWS) // 2, rows - W2L_VIEWPORT_ROWS]


def w2l_predicate_matches(rows: int, divisor: int) -> list[int]:
    """Matching row IDs in reset ascending order for one filter predicate.

    `divisor == 0` is the always-false predicate (`"0 rows"`); `1` matches all.
    """
    if divisor == 0:
        return []
    return [r for r in range(rows) if r % divisor == 0]


def w2l_export_bytes(rows: int, columns: int) -> bytes:
    """Standalone export/close baseline: every seed row, ID order, no edits."""
    return b"".join(w2l_row_bytes(r, columns) for r in range(rows))


def w2l_row_bytes(row: int, columns: int) -> bytes:
    """Canonical `[id,[cells]]`+LF row; identical to `w2_row_bytes`."""
    return w2_row_bytes(row, columns)


def generate_w2l_trace(rows: int = 10000, columns: int = 8,
                       profile: str = "resident") -> tuple[list[list[Any]], bytes, str, str]:
    """Generate the canonical W2-L semantic trace for one grid cell.

    Nine independently reset scenarios are concatenated; every scenario is
    introduced by a `["scenario", name]` record so the byte stream is
    unambiguous. Update batches are summarized by identity (the per-update
    row/value mapping is the independent oracle's job, not the trace's).

    Returns (records, all_bytes, fingerprint_hex, sha256_hex).
    """
    assert rows in W2L_ROWS, f"rows must be one of {W2L_ROWS}"
    assert columns in W2L_COLUMNS, f"columns must be one of {W2L_COLUMNS}"
    assert profile in W2L_PROFILES, f"profile must be one of {W2L_PROFILES}"

    trace: list[list[Any]] = []

    trace.append(["scenario", "populate"])
    for checkpoint in w2l_checkpoint_rows(rows):
        trace.append(["checkpoint", checkpoint])

    trace.append(["scenario", "sequential_scroll"])
    for i in range(W2L_SCROLL_ACTIONS):
        trace.append(["scroll", w2l_scroll_top(i, rows)])

    trace.append(["scenario", "random_access"])
    for i in range(W2L_JUMP_ACTIONS):
        trace.append(["jump", w2l_jump_top(i, rows), w2l_band_start(i, columns)])

    trace.append(["scenario", "filter"])
    for divisor in W2L_PREDICATE_DIVISORS:
        trace.append(["filter", divisor])

    trace.append(["scenario", "sort"])
    trace.append(["sort", 0])  # column3 asc, column0 desc, ID asc
    trace.append(["sort", 1])  # column3 desc, column0 asc, ID asc

    trace.append(["scenario", "edit"])
    for i in range(W2L_EDITS):
        trace.append(["edit", w2l_edit_row(i, rows), 1, f"edit{i}"])

    trace.append(["scenario", "update"])
    for b in range(W2L_UPDATE_BATCHES):
        trace.append(["update-batch", b])

    trace.append(["scenario", "loaded_trace"])
    for i in range(W2L_LOADED_PROBES):
        trace.append(["probe", i, mix_64(W2L_SEED, i, 0) % (rows - (W2L_VIEWPORT_ROWS - 1))])

    trace.append(["scenario", "export_close"])
    trace.append(["export", rows])
    trace.append(["close"])

    raw_lines = [
        json.dumps(rec, separators=(",", ":"), ensure_ascii=False).encode("utf-8") + b"\n"
        for rec in trace
    ]
    all_bytes = b"".join(raw_lines)
    fp = f"{fnv1a_64(all_bytes):016x}"
    digest = sha256_hex(all_bytes)
    return trace, all_bytes, fp, digest


def w2l_oracle(rows: int = 10000, columns: int = 8,
               profile: str = "resident") -> dict[str, Any]:
    """Independent W2-L ground-truth oracle for one grid cell (no adapter code)."""
    export = w2l_export_bytes(rows, columns)
    return {
        "rows": rows,
        "columns": columns,
        "profile": profile,
        "seed": W2L_SEED,
        "checkpoint_rows": w2l_checkpoint_rows(rows),
        "filter_counts": {
            str(divisor): len(w2l_predicate_matches(rows, divisor))
            for divisor in W2L_PREDICATE_DIVISORS
        },
        "empty_label": W2L_EMPTY_LABEL,
        "edit_rows": [w2l_edit_row(i, rows) for i in range(W2L_EDITS)],
        "edit_rows_distinct": len({w2l_edit_row(i, rows) for i in range(W2L_EDITS)}),
        "update_last_write_wins": w2l_last_write_wins(rows),
        "export_bytes": len(export),
        "export_fingerprint": f"{fnv1a_64(export):016x}",
        "export_sha256": sha256_hex(export),
    }


# ---------------------------------------------------------------------------
# W5: Worker-to-Visible Delivery (BENCH-011 / B-781)
# ---------------------------------------------------------------------------

W5_PAYLOAD_SIZES = (1024, 65536, 1048576)
W5_RATES_PER_S = (1, 10)
W5_OFFERED_DURATION_S = 60
W5_DRAIN_TIMEOUT_S = 10
W5_QUEUE_CAPACITY = 10
W5_LATE_THRESHOLD_NS = 100_000_000  # 100 ms

W5_GOLDEN_HASHES: dict[tuple[int, int], str] = {
    (1024, 1): "28d89f900d18a7d89ac6b27d0be4401bbf2a55c9e9a2af1fcda3fc9d28292b07",
    (1024, 10): "b7f6968a966b5a4130cd943e59f3991ffa769c80a80020e99a55ec8ba13aeadf",
    (65536, 1): "d7eecf43d8fee50b5d019b74ae6e943418abfc920db43b119454e901f2a25d35",
    (65536, 10): "ff0cff8808a8303ccac0f08f3d014168b9990932868fbeed1c072169254dd0b9",
    (1048576, 1): "bb9b557d590cdb2daec11806af435cd0dcde6f78ab864eba4521b5eccc8afbf3",
    (1048576, 10): "fbee7762db85d03552e7b1f806531959e4f80f3bf345a0941999200be4c1ab66",
}


def w5_batch_body(payload_bytes: int) -> str:
    """ASCII 'x' repeated payload_bytes - 1 followed by LF."""
    assert payload_bytes >= 1
    return ("x" * (payload_bytes - 1)) + "\n"


def w5_oracle(payload_bytes: int, rate: int) -> dict[str, Any]:
    """Independent W5 ground-truth oracle for one payload x rate cell."""
    total_batches = rate * W5_OFFERED_DURATION_S
    total_body_bytes = payload_bytes * total_batches
    digest = W5_GOLDEN_HASHES.get((payload_bytes, rate))
    if not digest:
        h = hashlib.sha256()
        chunk = w5_batch_body(payload_bytes).encode("utf-8")
        for _ in range(total_batches):
            h.update(chunk)
        digest = h.hexdigest()
    return {
        "payload_bytes": payload_bytes,
        "rate": rate,
        "total_batches": total_batches,
        "total_body_bytes": total_body_bytes,
        "body_sha256": digest,
    }


class W5State:
    """W5 runner state machine managing FIFO queue, visibility, accounting, and goodput."""

    def __init__(self, payload_bytes: int, rate: int) -> None:
        self.payload_bytes = payload_bytes
        self.rate = rate
        self.total_batches = rate * W5_OFFERED_DURATION_S
        self.counts = {
            "offered": 0,
            "accepted": 0,
            "applied": 0,
            "verified": 0,
            "visible": 0,
            "rejected": 0,
            "late": 0,
            "lost": 0,
        }
        self.viewport = {
            "latest_seq": 0,
            "cumulative_body_bytes": 0,
            "first_80_chars": "",
        }
        self.queue: list[tuple[dict[str, Any], int]] = []
        self._hasher = hashlib.sha256()
        self.first_offered_ns = 0
        self.last_verified_ns = 0

    def offer_batch(self, batch: dict[str, Any], offered_ns: int) -> bool:
        self.counts["offered"] += 1
        if self.first_offered_ns == 0:
            self.first_offered_ns = offered_ns

        if len(self.queue) >= W5_QUEUE_CAPACITY:
            self.counts["rejected"] += 1
            return False

        self.counts["accepted"] += 1
        self.queue.append((batch, offered_ns))
        return True

    def apply_next(self, visible_ns: int) -> dict[str, Any] | None:
        if not self.queue:
            return None
        batch, offered_ns = self.queue.pop(0)

        latency_ns = max(0, visible_ns - offered_ns)
        if latency_ns > W5_LATE_THRESHOLD_NS:
            self.counts["late"] += 1

        body_str = batch["body"]
        body_bytes = body_str.encode("utf-8")
        if len(body_bytes) != self.payload_bytes:
            self.counts["lost"] += 1
            raise ValueError(f"batch body length mismatch: expected {self.payload_bytes}, got {len(body_bytes)}")

        self.counts["applied"] += 1
        self.counts["verified"] += 1
        self.counts["visible"] += 1
        self.last_verified_ns = visible_ns

        self._hasher.update(body_bytes)

        self.viewport["latest_seq"] = batch["seq"]
        self.viewport["cumulative_body_bytes"] += len(body_bytes)
        self.viewport["first_80_chars"] = body_str[:80]
        return batch

    def finalize(self, completion_ns: int) -> dict[str, Any]:
        if self.last_verified_ns == 0:
            self.last_verified_ns = completion_ns
        digest = self._hasher.hexdigest()
        elapsed_ns = max(1, completion_ns - self.first_offered_ns)
        goodput = (self.viewport["cumulative_body_bytes"]) / (elapsed_ns / 1e9)
        return {
            "payload_bytes": self.payload_bytes,
            "rate": self.rate,
            "counts": dict(self.counts),
            "viewport": dict(self.viewport),
            "body_sha256": digest,
            "elapsed_ns": elapsed_ns,
            "goodput_bytes_per_sec": goodput,
        }


# ---------------------------------------------------------------------------
# W6: Lifecycle and Sustained Responsiveness (BENCH-011 / B-781)
# ---------------------------------------------------------------------------

W6_SEED = 773
W6_TOTAL_ROWS = 10000
W6_COLUMNS = 8
W6_CYCLES = 100
W6_DRAIN_TIMEOUT_S = 10
W6_CYCLE_QUIESCE_S = 5
W6_FINAL_QUIESCE_S = 30
W6_BASELINE_QUIESCE_S = 30
W6_EXPORT_ROWS = 1000
W6_MIDDLE_ROW_INDEX = 500
W6_MIDDLE_ROW_ID = 6640


def w6_cell(row: int, col: int) -> Any:
    """Compute cell value for W6 10000x8 dataset with seed 773."""
    if col % 4 == 0:
        return mix_64(W6_SEED, row, col) % 1000
    elif col % 4 == 1:
        padding = 256 if row % 10 == 0 else 8
        return f"r{row}/c{col}/café/雪/{'x' * padding}"
    elif col % 4 == 2:
        return (row + col) % 2 == 0
    else:
        return (row // 7) % 100


def w6_row_bytes(row: int, columns: int = 8) -> bytes:
    """Compute canonical UTF-8 row bytes [id, [cells]]\\n."""
    cells = [w6_cell(row, col) for col in range(columns)]
    return json.dumps([row, cells], separators=(",", ":"), ensure_ascii=False).encode("utf-8") + b"\n"


def w6_sorted_matching_row_ids() -> list[int]:
    """Computes sorted matching row IDs for W6 (r % 10 == 0, sort col3 asc, col0 desc, id asc)."""
    matching = [r for r in range(W6_TOTAL_ROWS) if r % 10 == 0]

    def sort_key(r: int) -> tuple[int, int, int]:
        c3 = (r // 7) % 100
        c0 = mix_64(W6_SEED, r, 0) % 1000
        return (c3, -c0, r)

    matching.sort(key=sort_key)
    return matching


def w6_oracle() -> dict[str, Any]:
    """Independent W6 ground-truth oracle."""
    sorted_ids = w6_sorted_matching_row_ids()
    return {
        "parent_dataset_sha256": "c566faab4a16fa7bec9c7e32a552ec69f5790f8ef4b9f4abaff59b868eb341c8",
        "baseline_export_sha256": "b2cc9936d9b3efc085df6d30450c9b0af5bbe6134b6fb4519320a6fab2a6502b",
        "middle_row_id": W6_MIDDLE_ROW_ID,
        "cycle_0_export_sha256": "533a02f9cec8cf84612398efc4c0d7cd709ec33b305a5ccd54539b5bf468209c",
        "cycle_1_export_sha256": "784890d922196f29b0b70ac4dd31f82f525f1ef407c5131a9a47b25ad32e3680",
        "cycle_99_export_sha256": "6aa7bb65628679af385420ee888531aa262d718b2e0e285f10927b758ed8f9f2",
        "sorted_matching_rows": len(sorted_ids),
    }


class W6CycleView:
    """State for a single secondary view within a cycle."""

    def __init__(self, cycle: int) -> None:
        self.cycle = cycle
        self.sorted_rows = w6_sorted_matching_row_ids()
        self.overlays: dict[int, str] = {}
        self.selected_row: int | None = None
        self.viewport_top = 0
        self.export_digest = ""
        self.export_visible = ""

    def perform_jumps(self) -> list[int]:
        jumps = [0, 500, 960]
        self.viewport_top = jumps[2]
        return jumps

    def select_middle_row(self) -> int:
        row_id = self.sorted_rows[W6_MIDDLE_ROW_INDEX]
        self.selected_row = row_id
        return row_id

    def edit_middle_row(self, value: str) -> None:
        row_id = self.sorted_rows[W6_MIDDLE_ROW_INDEX]
        self.overlays[row_id] = value

    def verify_cell(self, row_id: int, col: int) -> Any:
        if col == 1 and row_id in self.overlays:
            return self.overlays[row_id]
        return w6_cell(row_id, col)

    def export(self) -> bytes:
        lines = []
        for row_id in self.sorted_rows:
            cells = [
                self.overlays[row_id] if col == 1 and row_id in self.overlays else w6_cell(row_id, col)
                for col in range(W6_COLUMNS)
            ]
            lines.append(
                json.dumps([row_id, cells], separators=(",", ":"), ensure_ascii=False).encode("utf-8") + b"\n"
            )
        all_bytes = b"".join(lines)
        self.export_digest = sha256_hex(all_bytes)
        self.export_visible = f"Exported {len(self.sorted_rows)}"
        return all_bytes


# ---------------------------------------------------------------------------
# W4: Canvas primitive rendering, pan/zoom, hit-test (BENCH-009 / B-778)
# ---------------------------------------------------------------------------

W4_SEED = 774
W4_PRIMITIVES_COUNT = 1000
W4_PAN_STEPS = 120
W4_ZOOM_STEPS = 60
W4_HIT_TESTS = 200
W4_MUTATIONS = 100

W4_TRACE_FP = "7e1ef041b8afd690"
W4_TRACE_SHA256 = "3d0cba6feb02ac5dac2079c250cb365bec164f4078ce78fcfa3d1169f11fe750"
W4_SCENE_SHA256 = "9ca927525a85a862c4f585871c4e203e421a4d33de70c5adb862636746159942"
W4_ORACLE_SHA256 = "7e3d11cdd018c8ae9d8e23bb6b669fe96ec65faf42601c048c22c572b7c88de3"


def _w4_next_lcg(s: int) -> int:
    return (s * 6364136223846793005 + 1442695040888963407) & 0xFFFFFFFFFFFFFFFF


def generate_w4_initial_scene(seed: int = W4_SEED, count: int = W4_PRIMITIVES_COUNT) -> list[dict[str, Any]]:
    """Generates the canonical initial W4 scene of 1,000 primitives from W4_SEED."""
    rng = seed
    primitives: list[dict[str, Any]] = []

    for id_ in range(count):
        rng = _w4_next_lcg(rng)
        kind_roll = rng % 10
        rng = _w4_next_lcg(rng)
        x = float((rng % 1800) + 10)
        rng = _w4_next_lcg(rng)
        y = float((rng % 1000) + 10)
        rng = _w4_next_lcg(rng)
        r = rng % 256
        rng = _w4_next_lcg(rng)
        g = rng % 256
        rng = _w4_next_lcg(rng)
        b = rng % 256
        a = 255

        if kind_roll < 6:
            rng = _w4_next_lcg(rng)
            w = float((rng % 150) + 10)
            rng = _w4_next_lcg(rng)
            h = float((rng % 100) + 10)
            rng = _w4_next_lcg(rng)
            stroke_w = float((rng % 4) + 1)
            primitives.append({
                "type": "Rect",
                "id": id_,
                "x": x,
                "y": y,
                "w": w,
                "h": h,
                "fill_rgba": [r, g, b, a],
                "stroke_rgba": [255 - r, 255 - g, 255 - b, 255],
                "stroke_width": stroke_w,
            })
        elif kind_roll < 8:
            rng = _w4_next_lcg(rng)
            dx = float((rng % 200) - 100)
            rng = _w4_next_lcg(rng)
            dy = float((rng % 200) - 100)
            rng = _w4_next_lcg(rng)
            width = float((rng % 5) + 1)
            primitives.append({
                "type": "Line",
                "id": id_,
                "x1": x,
                "y1": y,
                "x2": min(max(x + dx, 0.0), 1920.0),
                "y2": min(max(y + dy, 0.0), 1080.0),
                "color_rgba": [r, g, b, a],
                "width": width,
            })
        else:
            rng = _w4_next_lcg(rng)
            font_size = float((rng % 16) + 10)
            text = f"lbl_{id_}_{r}"
            primitives.append({
                "type": "Text",
                "id": id_,
                "x": x,
                "y": y,
                "text": text,
                "color_rgba": [r, g, b, a],
                "font_size": font_size,
            })

    return primitives


def generate_w4_trace() -> tuple[list[dict[str, Any]], bytes, str, str]:
    """Generates the canonical W4 action sequence, bytes, fingerprint, and SHA-256."""
    rng = W4_SEED
    actions: list[dict[str, Any]] = []

    # 1. Pan steps: 120 viewport translations
    for _ in range(W4_PAN_STEPS):
        rng = _w4_next_lcg(rng)
        dx = float((rng % 41) - 20)
        rng = _w4_next_lcg(rng)
        dy = float((rng % 41) - 20)
        actions.append({"action": "Pan", "dx": dx, "dy": dy})

    # 2. Zoom steps: 60 zoom changes
    for i in range(W4_ZOOM_STEPS):
        factor = 1.05 if i % 2 == 0 else 0.95
        actions.append({"action": "Zoom", "factor": factor})

    # 3. Hit-test probes: 200 queries
    for _ in range(W4_HIT_TESTS):
        rng = _w4_next_lcg(rng)
        x = float(rng % 1920)
        rng = _w4_next_lcg(rng)
        y = float(rng % 1080)
        actions.append({"action": "HitTest", "x": x, "y": y})

    # 4. Mutations: 100 dynamic mutations
    for _ in range(W4_MUTATIONS):
        rng = _w4_next_lcg(rng)
        id_ = rng % W4_PRIMITIVES_COUNT
        rng = _w4_next_lcg(rng)
        dx = float((rng % 11) - 5)
        rng = _w4_next_lcg(rng)
        dy = float((rng % 11) - 5)
        actions.append({"action": "Mutate", "id": id_, "dx": dx, "dy": dy})

    raw = json.dumps(actions, separators=(",", ":")).encode("utf-8")
    fp = f"{fnv1a_64(raw):016x}"
    sha = sha256_hex(raw)
    return actions, raw, fp, sha


class CanvasBenchmarkState:
    """In-memory reference engine for W4 canvas benchmarks."""

    def __init__(self, seed: int = W4_SEED, count: int = W4_PRIMITIVES_COUNT) -> None:
        self.primitives = generate_w4_initial_scene(seed, count)
        self.pan_x = 0.0
        self.pan_y = 0.0
        self.zoom = 1.0
        self.hit_test_results: list[int | None] = []

    def apply(self, action: dict[str, Any]) -> None:
        act = action.get("action")
        if act == "Pan":
            self.pan_x += float(action.get("dx", 0.0))
            self.pan_y += float(action.get("dy", 0.0))
        elif act == "Zoom":
            factor = float(action.get("factor", 1.0))
            self.zoom = min(max(self.zoom * factor, 0.1), 10.0)
        elif act == "HitTest":
            x = float(action.get("x", 0.0))
            y = float(action.get("y", 0.0))
            cx = (x - self.pan_x) / self.zoom
            cy = (y - self.pan_y) / self.zoom
            hit: int | None = None
            for p in reversed(self.primitives):
                ptype = p["type"]
                pid = p["id"]
                if ptype == "Rect":
                    if p["x"] <= cx <= p["x"] + p["w"] and p["y"] <= cy <= p["y"] + p["h"]:
                        hit = pid
                        break
                elif ptype == "Line":
                    x1, y1, x2, y2 = p["x1"], p["y1"], p["x2"], p["y2"]
                    l2 = (x2 - x1) ** 2 + (y2 - y1) ** 2
                    w = max(p["width"], 3.0) / 2.0
                    if l2 == 0.0:
                        if ((cx - x1) ** 2 + (cy - y1) ** 2) ** 0.5 <= w:
                            hit = pid
                            break
                    else:
                        t = max(0.0, min(1.0, ((cx - x1) * (x2 - x1) + (cy - y1) * (y2 - y1)) / l2))
                        px = x1 + t * (x2 - x1)
                        py = y1 + t * (y2 - y1)
                        if ((cx - px) ** 2 + (cy - py) ** 2) ** 0.5 <= w:
                            hit = pid
                            break
                elif ptype == "Text":
                    tw = len(p["text"]) * p["font_size"] * 0.6
                    th = p["font_size"]
                    if p["x"] <= cx <= p["x"] + tw and p["y"] <= cy <= p["y"] + th:
                        hit = pid
                        break
            self.hit_test_results.append(hit)
        elif act == "Mutate":
            id_ = action.get("id")
            dx = float(action.get("dx", 0.0))
            dy = float(action.get("dy", 0.0))
            for p in self.primitives:
                if p["id"] == id_:
                    if p["type"] in ("Rect", "Text"):
                        p["x"] += dx
                        p["y"] += dy
                    elif p["type"] == "Line":
                        p["x1"] += dx
                        p["y1"] += dy
                        p["x2"] += dx
                        p["y2"] += dy
                    break

    def scene_digest(self) -> str:
        serialized = json.dumps(self.primitives, separators=(",", ":")).encode("utf-8")
        return sha256_hex(serialized)

    def hit_test_digest(self) -> str:
        serialized = json.dumps(self.hit_test_results, separators=(",", ":")).encode("utf-8")
        return sha256_hex(serialized)


def w4_oracle() -> dict[str, Any]:
    """Computes the exact ground-truth W4 oracle by evaluating the trace."""
    actions, _, _, _ = generate_w4_trace()
    state = CanvasBenchmarkState()
    for act in actions:
        state.apply(act)

    hit_tests_matched = sum(1 for h in state.hit_test_results if h is not None)
    scene_sha256 = state.scene_digest()
    hit_test_sha256 = state.hit_test_digest()

    canonical_summary = f"{W4_SEED}:{W4_PRIMITIVES_COUNT}:{len(actions)}:{W4_HIT_TESTS}:{hit_tests_matched}:{scene_sha256}:{hit_test_sha256}"
    oracle_sha256 = sha256_hex(canonical_summary.encode("utf-8"))

    return {
        "seed": W4_SEED,
        "primitive_count": W4_PRIMITIVES_COUNT,
        "total_actions": len(actions),
        "hit_tests_total": W4_HIT_TESTS,
        "hit_tests_matched": hit_tests_matched,
        "final_pan_x": state.pan_x,
        "final_pan_y": state.pan_y,
        "final_zoom": state.zoom,
        "scene_sha256": scene_sha256,
        "hit_test_sha256": hit_test_sha256,
        "oracle_sha256": oracle_sha256,
    }
