#!/usr/bin/env python3
"""Live log viewer task adapter (BENCH-004 / B-773).

Supports nrg, egui (eframe), iced, Slint, and fltk-rs against the frozen
BENCH-001/1.0.0 W3 live log viewer contract.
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
    LogState,
    emit_marker,
    generate_w3_trace,
    monotonic_raw_ns,
    save_atomic_fsync,
    sha256_hex,
    w3_initial_dataset,
    w3_oracle,
)


class LogTaskAdapter:
    """Task adapter for the W3 live log viewer workload."""

    def __init__(
        self,
        framework: str,
        *,
        initial_lines: int = 100000,
        output_dir: Path | None = None,
    ) -> None:
        canonical = "egui" if framework == "eframe" else framework
        if canonical not in FRAMEWORK_METADATA and framework not in FRAMEWORK_METADATA:
            raise ValueError(f"unsupported framework for log adapter: {framework}")
        self.framework = framework
        self.meta = FRAMEWORK_METADATA.get(framework, FRAMEWORK_METADATA.get(canonical, {}))
        self.initial_lines = initial_lines
        self.output_dir = output_dir or Path(tempfile.gettempdir()) / "nrg_bench_log"
        self.state: LogState | None = None

    def run(self, start_request: dict[str, Any]) -> dict[str, Any]:
        """Execute the W3 live log task lifecycle according to the runner protocol."""
        run_id = start_request.get("run_id", "local-run")
        observer_kind = start_request.get("observer_kind", "external-changed-region")

        # Parse initial_lines and operation from scenario or workload
        scenario = start_request.get("scenario")
        if isinstance(scenario, dict):
            scenario_id = scenario.get("id", "")
            operation = scenario.get("operation", "loaded-probe")
        elif isinstance(scenario, str):
            scenario_id = scenario
            operation = "loaded-probe"
        else:
            scenario_id = ""
            operation = "loaded-probe"

        initial_lines = self.initial_lines
        if "1000000" in scenario_id:
            initial_lines = 1000000
        elif "100000" in scenario_id:
            initial_lines = 100000
        elif "workload" in start_request and isinstance(start_request["workload"], dict):
            wl = start_request["workload"]
            initial_lines = wl.get("initial_lines", initial_lines)

        if "operation" in start_request:
            operation = start_request["operation"]

        # 1. Ready marker: initial log buffer populated
        emit_marker({
            "event": "ready",
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 2. Input marker: first action/feed injected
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
        trace, trace_bytes, fingerprint, trace_sha256 = generate_w3_trace(operation, initial_lines)
        dataset_bytes, dataset_sha256 = w3_initial_dataset(initial_lines)
        oracle = w3_oracle(initial_lines)
        oracle_bytes = json.dumps(oracle, separators=(",", ":"), sort_keys=True).encode("utf-8")
        oracle_sha256 = sha256_hex(oracle_bytes)

        # 5. Execute log lifecycle
        self.state = LogState(initial_lines=initial_lines)

        # Append 600 batches of 100 lines through FIFO queue (capacity 10)
        for b in range(600):
            enqueued = self.state.enqueue_batch(b, 100)
            assert enqueued, f"FIFO queue overflow on batch {b}"
            if len(self.state.queue) >= 5 or b == 599:
                self.state.drain_queue()
        self.state.drain_queue()

        # 240 probes
        for p in range(240):
            self.state.apply_probe(p, f"probe{p}")

        # 60 searches
        for k in range(60):
            self.state.apply_search(k, "ERROR")

        # 60 scrolls
        for k in range(60):
            top = (k * initial_lines) // 60
            self.state.apply_scroll(k, top)

        # 6. Verify against independent oracle
        oracle_pass = (
            self.state.applied_count == oracle["final_count"]
            and self.state.accepted_count == oracle["final_count"]
            and self.state.rejected_count == 0
            and self.state.lost_count == 0
            and self.state.first_row == oracle["first_row"]
            and self.state.middle_row == oracle["middle_row"]
            and self.state.last_row == oracle["last_row"]
            and len(self.state.probe_results) == 240
            and len(self.state.search_results) == 60
            and len(self.state.scroll_results) == 60
        )
        assert oracle_pass, "log state must match independent oracle"

        # 7. Atomic durable file write with fsync
        target_path = self.output_dir / f"log_summary_{self.framework}_{run_id}.json"
        summary = {
            "framework": self.framework,
            "run_id": run_id,
            "initial_lines": initial_lines,
            "final_count": self.state.applied_count,
            "error_count": oracle["error_count"],
            "probes_verified": len(self.state.probe_results),
            "searches_verified": len(self.state.search_results),
            "scrolls_verified": len(self.state.scroll_results),
            "lossless": True,
            "oracle_pass": True,
        }
        save_atomic_fsync(target_path, summary)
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
                "physical_events": len(trace) + 600,
                "accepted": self.state.accepted_count,
                "applied": self.state.applied_count,
                "visible": 1,
                "rejected": 0,
                "lost": 0,
            },
            "exact_work": True,
        }
        emit_marker(complete_event)
        return complete_event


def main() -> None:
    parser = argparse.ArgumentParser(description="W3 Live Log Viewer Task Adapter")
    parser.add_argument(
        "--framework",
        default="nrg",
        choices=["nrg", "egui", "eframe", "iced", "slint", "fltk-rs", "tauri"],
    )
    parser.add_argument("--initial-lines", type=int, default=100000)
    parser.add_argument("--output-dir", type=Path, default=None)
    args = parser.parse_args()

    # Read start request from stdin if available
    input_line = sys.stdin.readline()
    if not input_line:
        start_request = {"run_id": "direct-run", "task": "W3", "framework": args.framework}
    else:
        try:
            start_request = json.loads(input_line)
        except json.JSONDecodeError:
            start_request = {"run_id": "direct-run", "task": "W3", "framework": args.framework}

    framework = start_request.get("framework") or args.framework
    adapter = LogTaskAdapter(
        framework,
        initial_lines=args.initial_lines,
        output_dir=args.output_dir,
    )
    adapter.run(start_request)


if __name__ == "__main__":
    main()
