#!/usr/bin/env python3
"""Task adapter for W5: Worker-to-Visible Delivery (BENCH-011 / B-781).

Exercises worker-to-visible data delivery with 6 independent cells:
payload (1024, 65536, 1048576 bytes) x rate (1, 10 batches/s) over 60 s.
"""

from __future__ import annotations

import argparse
import json
import os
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
        W5_DRAIN_TIMEOUT_S,
        W5_OFFERED_DURATION_S,
        W5_PAYLOAD_SIZES,
        W5_QUEUE_CAPACITY,
        W5_RATES_PER_S,
        W5State,
        emit_marker,
        monotonic_raw_ns,
        read_synthetic_request,
        require_synthetic_request,
        w5_batch_body,
        w5_oracle,
    )
except ImportError:
    from scripts.benchmarks.adapters.common import (
        CLOCK_DOMAIN,
        FRAMEWORK_METADATA,
        W5_DRAIN_TIMEOUT_S,
        W5_OFFERED_DURATION_S,
        W5_PAYLOAD_SIZES,
        W5_QUEUE_CAPACITY,
        W5_RATES_PER_S,
        W5State,
        emit_marker,
        monotonic_raw_ns,
        read_synthetic_request,
        require_synthetic_request,
        w5_batch_body,
        w5_oracle,
    )

try:
    from ..runner.runner import discover_adapters
except ImportError:
    from scripts.benchmarks.runner.runner import discover_adapters

__all__ = ["DeliveryTaskAdapter", "discover_adapters", "main"]


class DeliveryTaskAdapter:
    """Task adapter for the W5 worker-to-visible payload sweep workload."""

    def __init__(
        self,
        framework: str,
        *,
        payload_bytes: int = 1024,
        rate: int = 1,
        output_dir: Path | None = None,
        native: bool = False,
    ) -> None:
        canonical = "egui" if framework == "eframe" else framework
        if canonical not in FRAMEWORK_METADATA and framework not in FRAMEWORK_METADATA:
            raise ValueError(f"unsupported framework for delivery adapter: {framework}")
        self.framework = framework
        self.meta = FRAMEWORK_METADATA.get(framework, FRAMEWORK_METADATA.get(canonical, {}))
        self.payload_bytes = payload_bytes
        self.rate = rate
        self.output_dir = output_dir or Path(tempfile.gettempdir()) / "native_gui_bench_delivery"
        self.native = native

    def find_native_binary(self, apps_dir: Path | None = None) -> Path | None:
        """Locate the compiled native adapter binary for this framework and W5."""
        adapters = discover_adapters(apps_dir=apps_dir, task="W5", framework=self.framework)
        return adapters.find(self.framework, "W5")

    def run(self, start_request: dict[str, Any], *, allow_native: bool = False) -> dict[str, Any]:
        """Execute the W5 delivery task lifecycle according to the runner protocol."""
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

        return self._run_synthetic(start_request)

    def _run_synthetic(self, start_request: dict[str, Any]) -> dict[str, Any]:
        """Simulate W5 enqueue, FIFO buffer, visibility, and goodput without GPU display."""
        require_synthetic_request(start_request)

        payload_bytes = int(start_request.get("payload_bytes", self.payload_bytes))
        rate = int(start_request.get("rate", self.rate))
        oracle = w5_oracle(payload_bytes, rate)

        state = W5State(payload_bytes, rate)
        body = w5_batch_body(payload_bytes)

        t_ready = monotonic_raw_ns()
        emit_marker({"event": "ready", "clock_domain": CLOCK_DOMAIN, "timestamp_ns": t_ready})

        t_input = monotonic_raw_ns()
        emit_marker(
            {
                "event": "input",
                "source": "worker-task-feed",
                "count": oracle["total_batches"],
                "clock_domain": CLOCK_DOMAIN,
                "timestamp_ns": t_input,
            }
        )

        t_ack = monotonic_raw_ns()
        emit_marker({"event": "first_action_ack", "acknowledged": True, "timestamp_ns": t_ack})

        # Process all scheduled batches in lock-step
        interval_ns = int(1e9 / rate)
        for i in range(oracle["total_batches"]):
            offered_ns = t_input + (i * interval_ns)
            batch = {"seq": i, "body": body}
            accepted = state.offer_batch(batch, offered_ns)
            if accepted:
                visible_ns = offered_ns + 5_000_000  # 5 ms synthetic visibility latency
                state.apply_next(visible_ns)

        t_pres = monotonic_raw_ns()
        emit_marker(
            {
                "event": "presentation",
                "observer_kind": "synthetic-fixture",
                "evidence_sha256": oracle["body_sha256"][:16],
                "clock_domain": CLOCK_DOMAIN,
                "timestamp_ns": t_pres,
            }
        )

        t_complete = monotonic_raw_ns()
        res = state.finalize(t_complete)
        oracle_pass = (res["body_sha256"] == oracle["body_sha256"])

        out = {
            "event": "complete",
            "timestamp_ns": t_complete,
            "clock_domain": CLOCK_DOMAIN,
            "oracle_pass": oracle_pass,
            "durable_output": True,
            "counts": res["counts"],
            "viewport": res["viewport"],
            "body_sha256": res["body_sha256"],
            "oracle_sha256": oracle["body_sha256"],
            "goodput_bytes_per_sec": res["goodput_bytes_per_sec"],
            "exact_work": oracle_pass,
        }
        emit_marker(out)
        return out


def main() -> int:
    parser = argparse.ArgumentParser(description="W5 Worker-to-Visible Delivery task adapter.")
    parser.add_argument("--framework", default="native-gui", help="Framework under test")
    parser.add_argument("--payload-bytes", type=int, default=1024, help="Batch payload in bytes")
    parser.add_argument("--rate", type=int, default=1, help="Batches per second")
    parser.add_argument("--synthetic", action="store_true", help="Run synthetic fixture mode")
    parser.add_argument("--native", action="store_true", help="Launch native binary")
    parser.add_argument("--json", action="store_true", help="Print result as JSON")
    args = parser.parse_args()

    adapter = DeliveryTaskAdapter(
        args.framework,
        payload_bytes=args.payload_bytes,
        rate=args.rate,
        native=args.native,
    )
    req = read_synthetic_request() if not sys.stdin.isatty() else {}
    if args.synthetic:
        req["synthetic"] = True
    if args.payload_bytes:
        req["payload_bytes"] = args.payload_bytes
    if args.rate:
        req["rate"] = args.rate

    try:
        res = adapter.run(req, allow_native=args.native)
        if args.json:
            print(json.dumps(res, indent=2))
        return 0 if res.get("oracle_pass") else 1
    except Exception as exc:
        sys.stderr.write(f"delivery_adapter error: {exc}\n")
        return 2


if __name__ == "__main__":
    sys.exit(main())
