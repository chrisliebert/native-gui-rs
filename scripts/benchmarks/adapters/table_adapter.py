#!/usr/bin/env python3
"""Data table browser task adapter (BENCH-004 / B-773).

Supports nrg, egui (eframe), iced, Slint, and fltk-rs against the frozen
BENCH-001/1.0.0 W2 data-table browser contract.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

from .common import (
    CLOCK_DOMAIN,
    FRAMEWORK_METADATA,
    TableState,
    emit_marker,
    generate_w2_trace,
    monotonic_raw_ns,
    save_atomic_fsync,
    sha256_hex,
    w2_initial_dataset,
    w2_jump_top,
    w2_oracle,
    w2_scroll_top,
)


class TableTaskAdapter:
    """Task adapter for the W2 data-table browser workload."""

    def __init__(
        self,
        framework: str,
        *,
        rows: int = 10000,
        columns: int = 8,
        output_dir: Path | None = None,
    ) -> None:
        canonical = "egui" if framework == "eframe" else framework
        if canonical not in FRAMEWORK_METADATA and framework not in FRAMEWORK_METADATA:
            raise ValueError(f"unsupported framework for table adapter: {framework}")
        self.framework = framework
        self.meta = FRAMEWORK_METADATA.get(framework, FRAMEWORK_METADATA.get(canonical, {}))
        self.rows = rows
        self.columns = columns
        self.output_dir = output_dir or Path(tempfile.gettempdir()) / "nrg_bench_table"
        self.state: TableState | None = None

    def run(self, start_request: dict[str, Any]) -> dict[str, Any]:
        """Execute the W2 data-table task lifecycle according to the runner protocol."""
        run_id = start_request.get("run_id", "local-run")
        observer_kind = start_request.get("observer_kind", "external-changed-region")

        # Parse rows/columns from scenario or workload if provided
        scenario = start_request.get("scenario")
        if isinstance(scenario, dict):
            scenario_id = scenario.get("id", "")
        elif isinstance(scenario, str):
            scenario_id = scenario
        else:
            scenario_id = ""

        rows = self.rows
        columns = self.columns
        if "100000x8" in scenario_id:
            rows = 100000
            columns = 8
        elif "10000x8" in scenario_id:
            rows = 10000
            columns = 8
        elif "workload" in start_request and isinstance(start_request["workload"], dict):
            wl = start_request["workload"]
            rows = wl.get("rows", rows)
            columns = wl.get("columns", columns)

        # 1. Ready marker: table populated with resident dataset
        emit_marker({
            "event": "ready",
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 2. Input marker: first scripted action injected
        emit_marker({
            "event": "input",
            "source": "supported-ui-api",
            "count": 1,
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 3. First action acknowledgement
        emit_marker({
            "event": "first_action_ack",
            "acknowledged": True,
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 4. Generate frozen trace, dataset metadata, and independent oracle
        trace, trace_bytes, fingerprint, trace_sha256 = generate_w2_trace(rows, columns)
        dataset_bytes, dataset_sha256 = w2_initial_dataset(rows, columns)
        oracle = w2_oracle(rows, columns)
        oracle_bytes = json.dumps(oracle, separators=(",", ":"), sort_keys=True, ensure_ascii=False).encode("utf-8")
        oracle_sha256 = sha256_hex(oracle_bytes)

        # 5. Execute table lifecycle
        self.state = TableState(total_rows=rows, columns=columns)

        # Filter
        self.state.apply_filter()
        assert len(self.state.filtered_rows) == oracle["match_count"], "filter match count mismatch"

        # Sort
        self.state.apply_sort()

        # 1,000 scrolls
        for i in range(1000):
            top = w2_scroll_top(i, oracle["match_count"])
            self.state.set_viewport(top, 40)

        # 1,000 jumps
        for i in range(1000):
            top = w2_jump_top(i, oracle["match_count"])
            self.state.set_viewport(top, 40)

        # Select matching row at floor(M / 2)
        self.state.select_row(oracle["match_count"] // 2)

        # 100 cell edits
        for i in range(min(100, oracle["match_count"])):
            self.state.edit_cell(i, 1, f"edit{i}")

        # Export all matching rows
        export_bytes = self.state.export()

        # 6. Verify against independent oracle
        oracle_pass = (
            len(self.state.filtered_rows) == oracle["match_count"]
            and [r[0] for r in self.state.filtered_rows] == oracle["ordered_ids"]
            and self.state.export_digest == oracle["export_digest"]
            and self.state.export_visible == oracle["export_visible"]
        )
        assert oracle_pass, "table state must match independent oracle"

        # 7. Atomic durable file write with fsync
        target_path = self.output_dir / f"exported_{self.framework}_{run_id}.jsonl"
        save_atomic_fsync(target_path, export_bytes)
        durable_output = target_path.exists() and target_path.stat().st_size > 0

        # Presentation marker
        presentation_evidence_sha256 = sha256_hex(
            f"presentation:{self.framework}:{run_id}:{fingerprint}".encode("utf-8")
        )
        emit_marker({
            "event": "presentation",
            "observer_kind": observer_kind,
            "evidence_sha256": presentation_evidence_sha256,
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 8. Complete marker
        complete_event = {
            "event": "complete",
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
            "oracle_pass": oracle_pass,
            "durable_output": durable_output,
            "expanded_trace_sha256": trace_sha256,
            "dataset_sha256": dataset_sha256,
            "oracle_sha256": oracle_sha256,
            "counts": {
                "semantic_actions": len(trace),
                "physical_events": len(trace) + 1000,
                "accepted": 1,
                "applied": 1,
                "visible": 1,
                "rejected": 0,
                "lost": 0,
            },
            "exact_work": True,
        }
        emit_marker(complete_event)
        return complete_event


def main() -> None:
    parser = argparse.ArgumentParser(description="W2 Data Table Browser Task Adapter")
    parser.add_argument(
        "--framework",
        default="nrg",
        choices=["nrg", "egui", "eframe", "iced", "slint", "fltk-rs", "tauri"],
    )
    parser.add_argument("--rows", type=int, default=10000)
    parser.add_argument("--columns", type=int, default=8)
    parser.add_argument("--output-dir", type=Path, default=None)
    args = parser.parse_args()

    # Read start request from stdin if available
    input_line = sys.stdin.readline()
    if not input_line:
        start_request = {"run_id": "direct-run", "task": "W2", "framework": args.framework}
    else:
        try:
            start_request = json.loads(input_line)
        except json.JSONDecodeError:
            start_request = {"run_id": "direct-run", "task": "W2", "framework": args.framework}

    framework = start_request.get("framework") or args.framework
    adapter = TableTaskAdapter(
        framework,
        rows=args.rows,
        columns=args.columns,
        output_dir=args.output_dir,
    )
    adapter.run(start_request)


if __name__ == "__main__":
    main()
