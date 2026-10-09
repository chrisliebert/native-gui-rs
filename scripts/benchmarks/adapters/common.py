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
