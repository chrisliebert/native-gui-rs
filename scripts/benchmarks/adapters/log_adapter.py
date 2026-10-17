#!/usr/bin/env python3
"""Synthetic live log workload fixture (BENCH-004 / B-773).

Exercises the frozen BENCH-001/1.0.0 W3 contract without native controls.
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

from .common import (
    CLOCK_DOMAIN,
    FRAMEWORK_METADATA,
    LogState,
    emit_marker,
    generate_w3_trace,
    monotonic_raw_ns,
    read_synthetic_request,
    require_synthetic_request,
    save_atomic_fsync,
    sha256_hex,
    w3_initial_dataset,
    w3_oracle,
)

try:
    from ..runner.runner import discover_adapters
except ImportError:
    from scripts.benchmarks.runner.runner import discover_adapters

__all__ = ["LogTaskAdapter", "discover_adapters", "main"]


class LogTaskAdapter:
    """Task adapter for the W3 live log viewer workload."""

    def __init__(
        self,
        framework: str,
        *,
        initial_lines: int = 100000,
        output_dir: Path | None = None,
        native: bool = False,
    ) -> None:
        canonical = "egui" if framework == "eframe" else framework
        if canonical not in FRAMEWORK_METADATA and framework not in FRAMEWORK_METADATA:
            raise ValueError(f"unsupported framework for log adapter: {framework}")
        self.framework = framework
        self.meta = FRAMEWORK_METADATA.get(framework, FRAMEWORK_METADATA.get(canonical, {}))
        self.initial_lines = initial_lines
        self.output_dir = output_dir or Path(tempfile.gettempdir()) / "native_gui_bench_log"
        self.state: LogState | None = None
        self.native = native

    def find_native_binary(self, apps_dir: Path | None = None) -> Path | None:
        """Locate the compiled native adapter binary for this framework and W3."""
        adapters = discover_adapters(apps_dir=apps_dir, task="W3", framework=self.framework)
        return adapters.find(self.framework, "W3")

    def run(self, start_request: dict[str, Any], *, allow_native: bool = False) -> dict[str, Any]:
        """Execute the W3 live log task lifecycle according to the runner protocol."""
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

        trace, _, _, _ = generate_w3_trace(operation, initial_lines)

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
        default="native-gui",
        choices=["native-gui", "egui", "eframe", "iced", "slint", "fltk-rs", "tauri"],
    )
    parser.add_argument("--initial-lines", type=int, default=100000)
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
            "task": "W3",
            "framework": args.framework,
        }
        if args.synthetic:
            start_request["synthetic"] = True

    framework = start_request.get("framework") or args.framework
    use_native = args.native or (start_request.get("native") is True)
    adapter = LogTaskAdapter(
        framework,
        initial_lines=args.initial_lines,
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
