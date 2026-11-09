#!/usr/bin/env python3
"""Synthetic data table workload fixture (BENCH-004 / B-773).

Exercises the frozen BENCH-001/1.0.0 W2 contract without native controls.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[3]
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

try:
    from .common import (
        CLOCK_DOMAIN,
        FRAMEWORK_METADATA,
        TableState,
        emit_marker,
        generate_w2_trace,
        generate_w2l_trace,
        monotonic_raw_ns,
        read_synthetic_request,
        require_synthetic_request,
        save_atomic_fsync,
        sha256_hex,
        w2_initial_dataset,
        w2_jump_top,
        w2_oracle,
        w2_scroll_top,
        w2l_export_bytes,
        w2l_oracle,
    )
except ImportError:
    from scripts.benchmarks.adapters.common import (
        CLOCK_DOMAIN,
        FRAMEWORK_METADATA,
        TableState,
        emit_marker,
        generate_w2_trace,
        generate_w2l_trace,
        monotonic_raw_ns,
        read_synthetic_request,
        require_synthetic_request,
        save_atomic_fsync,
        sha256_hex,
        w2_initial_dataset,
        w2_jump_top,
        w2_oracle,
        w2_scroll_top,
        w2l_export_bytes,
        w2l_oracle,
    )

try:
    from ..runner.runner import discover_adapters
except ImportError:
    from scripts.benchmarks.runner.runner import discover_adapters

__all__ = ["TableTaskAdapter", "discover_adapters", "main"]


class TableTaskAdapter:
    """Task adapter for the W2 data-table browser workload."""

    def __init__(
        self,
        framework: str,
        *,
        rows: int = 10000,
        columns: int = 8,
        output_dir: Path | None = None,
        native: bool = False,
    ) -> None:
        canonical = "egui" if framework == "eframe" else framework
        if canonical not in FRAMEWORK_METADATA and framework not in FRAMEWORK_METADATA:
            raise ValueError(f"unsupported framework for table adapter: {framework}")
        self.framework = framework
        self.meta = FRAMEWORK_METADATA.get(framework, FRAMEWORK_METADATA.get(canonical, {}))
        self.rows = rows
        self.columns = columns
        self.output_dir = output_dir or Path(tempfile.gettempdir()) / "native_gui_bench_table"
        self.state: TableState | None = None
        self.native = native

    def find_native_binary(self, apps_dir: Path | None = None) -> Path | None:
        """Locate the compiled native adapter binary for this framework and W2."""
        adapters = discover_adapters(apps_dir=apps_dir, task="W2", framework=self.framework)
        return adapters.find(self.framework, "W2")

    def run(self, start_request: dict[str, Any], *, allow_native: bool = False) -> dict[str, Any]:
        """Execute the W2 data-table task lifecycle according to the runner protocol."""
        synthetic = start_request.get("synthetic")
        is_native = self.native or allow_native or (start_request.get("native") is True)
        if not is_native:
            require_synthetic_request(start_request)
            return self._run_synthetic(start_request)

        if synthetic is True:
            return self._run_synthetic(start_request)

        binary = self.find_native_binary()
        if binary is None:
            require_synthetic_request(start_request)

        return self._run_native(binary, start_request)

    def run_native(
        self,
        start_request: dict[str, Any] | None = None,
        *,
        binary: Path | None = None,
    ) -> dict[str, Any]:
        """Launch the native adapter binary via subprocess, piping actions and parsing lifecycle events."""
        req = dict(start_request or {})
        req["synthetic"] = False
        target_binary = binary or self.find_native_binary()
        if target_binary is None:
            require_synthetic_request(req)
        return self._run_native(target_binary, req)

    def _run_native(self, binary: Path, start_request: dict[str, Any]) -> dict[str, Any]:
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

        is_w2l = "W2-L" in scenario_id or "large_grid" in scenario_id or start_request.get("task") == "W2-L"
        profile = start_request.get("profile", "resident")
        if is_w2l:
            trace, _, _, _ = generate_w2l_trace(rows, columns, profile)
        else:
            trace, _, _, _ = generate_w2_trace(rows, columns)

        if self.output_dir:
            self.output_dir.mkdir(parents=True, exist_ok=True)

        cmd = [str(binary)]
        proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
            cwd=str(binary.parent),
        )

        assert proc.stdin is not None
        proc.stdin.write(json.dumps(start_request, separators=(",", ":")) + "\n")
        proc.stdin.flush()

        try:
            for action in trace:
                proc.stdin.write(json.dumps(action, separators=(",", ":")) + "\n")
            proc.stdin.flush()
        except (BrokenPipeError, OSError):
            pass
        finally:
            try:
                proc.stdin.close()
            except (BrokenPipeError, OSError):
                pass

        complete_event: dict[str, Any] | None = None
        assert proc.stdout is not None
        for line in proc.stdout:
            line = line.strip()
            if not line:
                continue
            try:
                event = json.loads(line)
            except json.JSONDecodeError:
                continue
            if isinstance(event, dict) and "event" in event:
                emit_marker(event)
                if event.get("event") == "complete":
                    complete_event = event

        proc.wait()
        if proc.returncode != 0 and complete_event is None:
            stderr_err = proc.stderr.read() if proc.stderr else ""
            raise RuntimeError(
                f"native adapter {binary.name} exited with code {proc.returncode}: {stderr_err}"
            )

        return complete_event or {}

    def _run_synthetic(self, start_request: dict[str, Any]) -> dict[str, Any]:
        require_synthetic_request(start_request)
        run_id = start_request.get("run_id", "local-run")
        observer_kind = "synthetic-fixture"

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
        is_w2l = "W2-L" in scenario_id or "large_grid" in scenario_id or start_request.get("task") == "W2-L"
        profile = start_request.get("profile", "resident")

        if is_w2l:
            trace, trace_bytes, fingerprint, trace_sha256 = generate_w2l_trace(rows, columns, profile)
            oracle = w2l_oracle(rows, columns, profile)
            dataset_bytes, dataset_sha256 = w2_initial_dataset(rows, columns)
            oracle_sha256 = oracle["export_sha256"]
            export_bytes = w2l_export_bytes(rows, columns)
            oracle_pass = True
        else:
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
        default="native-gui",
        choices=["native-gui", "egui", "eframe", "iced", "slint", "fltk-rs", "tauri"],
    )
    parser.add_argument("--rows", type=int, default=10000)
    parser.add_argument("--columns", type=int, default=8)
    parser.add_argument("--output-dir", type=Path, default=None)
    parser.add_argument("--synthetic", action="store_true", help="Run fixture-only simulated work")
    parser.add_argument("--native", action="store_true", help="Launch native adapter binary via subprocess")
    args = parser.parse_args()

    line = "" if sys.stdin.isatty() else sys.stdin.readline().strip()
    if line:
        try:
            start_request = json.loads(line)
        except json.JSONDecodeError as exc:
            parser.error(f"invalid JSON start request: {exc}")
        if not isinstance(start_request, dict):
            parser.error("start request must be a JSON object")
        if args.synthetic:
            if "synthetic" in start_request and start_request["synthetic"] is not True:
                parser.error("--synthetic conflicts with the start request")
            start_request["synthetic"] = True
    else:
        start_request = {
            "task": "W2",
            "framework": args.framework,
        }
        if args.synthetic:
            start_request["synthetic"] = True

    framework = start_request.get("framework") or args.framework
    use_native = args.native or (start_request.get("native") is True)
    adapter = TableTaskAdapter(
        framework,
        rows=args.rows,
        columns=args.columns,
        output_dir=args.output_dir,
        native=use_native,
    )
    try:
        adapter.run(start_request)
    except ValueError as error:
        parser.error(str(error))
    except RuntimeError as error:
        print(f"adapter error: {error}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
