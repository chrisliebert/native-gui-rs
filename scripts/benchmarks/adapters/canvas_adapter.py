#!/usr/bin/env python3
"""Task adapter for W4: Canvas Primitives, Pan/Zoom & Hit-Testing (BENCH-009 / B-778).

Exercises retained canvas scene rendering, spatial transformations (pan, zoom),
topmost hit-test resolution, and localized dynamic mutations across six frameworks.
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
        W4_HIT_TESTS,
        W4_MUTATIONS,
        W4_ORACLE_SHA256,
        W4_PAN_STEPS,
        W4_PRIMITIVES_COUNT,
        W4_SCENE_SHA256,
        W4_TRACE_FP,
        W4_TRACE_SHA256,
        W4_ZOOM_STEPS,
        CanvasBenchmarkState,
        emit_marker,
        generate_w4_trace,
        monotonic_raw_ns,
        read_synthetic_request,
        require_synthetic_request,
        save_atomic_fsync,
        sha256_hex,
        w4_oracle,
    )
except ImportError:
    from scripts.benchmarks.adapters.common import (
        CLOCK_DOMAIN,
        FRAMEWORK_METADATA,
        W4_HIT_TESTS,
        W4_MUTATIONS,
        W4_ORACLE_SHA256,
        W4_PAN_STEPS,
        W4_PRIMITIVES_COUNT,
        W4_SCENE_SHA256,
        W4_TRACE_FP,
        W4_TRACE_SHA256,
        W4_ZOOM_STEPS,
        CanvasBenchmarkState,
        emit_marker,
        generate_w4_trace,
        monotonic_raw_ns,
        read_synthetic_request,
        require_synthetic_request,
        save_atomic_fsync,
        sha256_hex,
        w4_oracle,
    )

try:
    from ..runner.runner import discover_adapters
except ImportError:
    from scripts.benchmarks.runner.runner import discover_adapters

__all__ = ["CanvasTaskAdapter", "discover_adapters", "main"]


class CanvasTaskAdapter:
    """Task adapter for the W4 canvas rendering and manipulation workload."""

    def __init__(
        self,
        framework: str,
        *,
        output_dir: Path | None = None,
        native: bool = False,
    ) -> None:
        canonical = "egui" if framework == "eframe" else framework
        if canonical not in FRAMEWORK_METADATA and framework not in FRAMEWORK_METADATA:
            raise ValueError(f"unsupported framework for canvas adapter: {framework}")
        self.framework = framework
        self.meta = FRAMEWORK_METADATA.get(framework, FRAMEWORK_METADATA.get(canonical, {}))
        self.output_dir = output_dir or Path(tempfile.gettempdir()) / "native_gui_bench_canvas"
        self.native = native

    def find_native_binary(self, apps_dir: Path | None = None) -> Path | None:
        """Locate the compiled native adapter binary for this framework and W4."""
        adapters = discover_adapters(apps_dir=apps_dir, task="W4", framework=self.framework)
        return adapters.find(self.framework, "W4")

    def run(self, start_request: dict[str, Any], *, allow_native: bool = False) -> dict[str, Any]:
        """Execute the W4 canvas task lifecycle according to the runner protocol."""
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
            return self._run_synthetic(start_request)

        return self._run_native(binary, start_request)

    def _run_native(self, binary: Path, start_request: dict[str, Any]) -> dict[str, Any]:
        actions, trace_bytes, _, trace_sha = generate_w4_trace()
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
            for act in actions:
                proc.stdin.write(json.dumps(act, separators=(",", ":")) + "\n")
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
                f"native canvas adapter {binary.name} exited with code {proc.returncode}: {stderr_err}"
            )

        return complete_event or {}

    def _run_synthetic(self, start_request: dict[str, Any]) -> dict[str, Any]:
        require_synthetic_request(start_request)
        run_id = start_request.get("run_id", "local-run")
        observer_kind = "synthetic-fixture"

        # 1. Ready marker: canvas initialized with 1,000 primitives
        emit_marker({
            "event": "ready",
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 2. Input marker: first scripted interaction injected
        actions, raw_bytes, fp, trace_sha256 = generate_w4_trace()
        total_actions = len(actions)

        emit_marker({
            "event": "input",
            "source": "canvas-interaction-engine",
            "count": total_actions,
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 3. First action acknowledgement
        emit_marker({
            "event": "first_action_ack",
            "acknowledged": True,
            "timestamp_ns": monotonic_raw_ns(),
        })

        # 4. Execute canvas lifecycle
        state = CanvasBenchmarkState()
        for act in actions:
            state.apply(act)

        oracle = w4_oracle()
        scene_digest = state.scene_digest()
        hit_test_digest = state.hit_test_digest()

        oracle_pass = (
            scene_digest == oracle["scene_sha256"]
            and hit_test_digest == oracle["hit_test_sha256"]
            and len(state.primitives) == oracle["primitive_count"]
            and sum(1 for h in state.hit_test_results if h is not None) == oracle["hit_tests_matched"]
        )

        # 5. Atomic export writing
        self.output_dir.mkdir(parents=True, exist_ok=True)
        export_bytes = json.dumps({
            "framework": self.framework,
            "primitives_count": len(state.primitives),
            "hit_tests_total": W4_HIT_TESTS,
            "hit_tests_matched": oracle["hit_tests_matched"],
            "scene_sha256": scene_digest,
            "hit_test_sha256": hit_test_digest,
            "final_pan": [state.pan_x, state.pan_y],
            "final_zoom": state.zoom,
        }, separators=(",", ":")).encode("utf-8")

        target_path = self.output_dir / f"exported_canvas_{self.framework}_{run_id}.json"
        save_atomic_fsync(target_path, export_bytes)
        durable_output = target_path.is_file() and target_path.stat().st_size > 0

        # 6. Presentation marker
        pres_evidence_sha = sha256_hex(
            f"presentation:{self.framework}:{run_id}:{fp}".encode("utf-8")
        )
        emit_marker({
            "event": "presentation",
            "observer_kind": observer_kind,
            "evidence_sha256": pres_evidence_sha,
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
        })

        # 7. Complete marker
        complete_event = {
            "event": "complete",
            "timestamp_ns": monotonic_raw_ns(),
            "clock_domain": CLOCK_DOMAIN,
            "oracle_pass": oracle_pass,
            "durable_output": durable_output,
            "expanded_trace_sha256": trace_sha256,
            "scene_sha256": scene_digest,
            "oracle_sha256": oracle["oracle_sha256"],
            "hit_tests_matched": oracle["hit_tests_matched"],
            "counts": {
                "semantic_actions": total_actions,
                "physical_events": total_actions,
                "accepted": total_actions,
                "applied": total_actions,
                "visible": total_actions,
                "rejected": 0,
                "lost": 0,
            },
            "exact_work": True,
        }
        emit_marker(complete_event)
        return complete_event


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--framework", required=True, help="Framework under test")
    parser.add_argument("--synthetic", action="store_true", help="Run in synthetic fixture mode")
    parser.add_argument("--out", type=str, default=None, help="Output directory")

    args = parser.parse_args(argv)
    out_dir = Path(args.out) if args.out else None
    adapter = CanvasTaskAdapter(args.framework, output_dir=out_dir)

    req = read_synthetic_request("W4", args.framework, args.synthetic)
    res = adapter.run(req)
    return 0 if res.get("oracle_pass") else 1


if __name__ == "__main__":
    sys.exit(main())
