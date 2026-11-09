#!/usr/bin/env python3
"""Conformance tests for the W5/W6 data-delivery and lifecycle contracts (BENCH-011 / B-781).

Cross-checks ``scripts/benchmarks/adapters/common.py``,
``scripts/benchmarks/adapters/delivery_adapter.py``, and
``scripts/benchmarks/adapters/lifecycle_adapter.py`` against the frozen
constants and ground-truth fixtures in
``docs/prds/competitive-task-benchmarks/contract-v1.json``.
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True

REPO_ROOT = Path(__file__).resolve().parents[2]
COMMON = REPO_ROOT / "scripts" / "benchmarks" / "adapters" / "common.py"
DELIVERY = REPO_ROOT / "scripts" / "benchmarks" / "adapters" / "delivery_adapter.py"
LIFECYCLE = REPO_ROOT / "scripts" / "benchmarks" / "adapters" / "lifecycle_adapter.py"
CONTRACT = REPO_ROOT / "docs" / "prds" / "competitive-task-benchmarks" / "contract-v1.json"

if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

SPEC_COMMON = importlib.util.spec_from_file_location("bench_common", COMMON)
bench_common = importlib.util.module_from_spec(SPEC_COMMON)
assert SPEC_COMMON.loader is not None
sys.modules["bench_common"] = bench_common
SPEC_COMMON.loader.exec_module(bench_common)

SPEC_DELIVERY = importlib.util.spec_from_file_location("bench_delivery", DELIVERY)
bench_delivery = importlib.util.module_from_spec(SPEC_DELIVERY)
assert SPEC_DELIVERY.loader is not None
sys.modules["bench_delivery"] = bench_delivery
SPEC_DELIVERY.loader.exec_module(bench_delivery)

SPEC_LIFECYCLE = importlib.util.spec_from_file_location("bench_lifecycle", LIFECYCLE)
bench_lifecycle = importlib.util.module_from_spec(SPEC_LIFECYCLE)
assert SPEC_LIFECYCLE.loader is not None
sys.modules["bench_lifecycle"] = bench_lifecycle
SPEC_LIFECYCLE.loader.exec_module(bench_lifecycle)

with CONTRACT.open(encoding="utf-8") as handle:
    CONTRACT_DATA = json.load(handle)

W5_CONFIG = CONTRACT_DATA["workloads"]["W5"]
W6_CONFIG = CONTRACT_DATA["workloads"]["W6"]


class W5ContractConformance(unittest.TestCase):
    def test_w5_contract_constants(self) -> None:
        self.assertEqual(tuple(W5_CONFIG["payload_bytes"]), bench_common.W5_PAYLOAD_SIZES)
        self.assertEqual(tuple(W5_CONFIG["rates_per_s"]), bench_common.W5_RATES_PER_S)
        self.assertEqual(W5_CONFIG["offered_s"], bench_common.W5_OFFERED_DURATION_S)
        self.assertEqual(W5_CONFIG["drain_s"], bench_common.W5_DRAIN_TIMEOUT_S)
        self.assertEqual(W5_CONFIG["queue_batches"], bench_common.W5_QUEUE_CAPACITY)

    def test_w5_batch_body_format(self) -> None:
        for p in (1024, 65536):
            body = bench_common.w5_batch_body(p)
            self.assertEqual(len(body), p)
            self.assertTrue(body.endswith("\n"))
            self.assertTrue(all(c == "x" for c in body[:-1]))

    def test_w5_golden_digests(self) -> None:
        for p in (1024, 65536):
            for r in (1, 10):
                oracle = bench_common.w5_oracle(p, r)
                total_batches = r * 60
                self.assertEqual(oracle["total_batches"], total_batches)
                self.assertEqual(oracle["total_body_bytes"], p * total_batches)

                # Verify against raw stream computation
                h = hashlib.sha256()
                batch = bench_common.w5_batch_body(p).encode("utf-8")
                for _ in range(total_batches):
                    h.update(batch)
                self.assertEqual(oracle["body_sha256"], h.hexdigest())

    def test_w5_fifo_queue_and_backpressure(self) -> None:
        state = bench_common.W5State(1024, 1)
        for i in range(10):
            accepted = state.offer_batch({"seq": i, "body": bench_common.w5_batch_body(1024)}, i * 1_000_000)
            self.assertTrue(accepted)
        self.assertEqual(len(state.queue), 10)
        self.assertEqual(state.counts["accepted"], 10)

        # 11th batch is rejected
        rejected = state.offer_batch({"seq": 10, "body": bench_common.w5_batch_body(1024)}, 10_000_000)
        self.assertFalse(rejected)
        self.assertEqual(state.counts["rejected"], 1)

        # Drain one batch
        batch = state.apply_next(12_000_000)
        self.assertIsNotNone(batch)
        assert batch is not None
        self.assertEqual(batch["seq"], 0)
        self.assertEqual(state.counts["applied"], 1)
        self.assertEqual(state.viewport["latest_seq"], 0)
        self.assertEqual(state.viewport["cumulative_body_bytes"], 1024)

    def test_w5_delivery_adapter_synthetic_run(self) -> None:
        adapter = bench_delivery.DeliveryTaskAdapter("native-gui", payload_bytes=1024, rate=1)
        out = adapter.run({"synthetic": True})
        self.assertTrue(out.get("oracle_pass"))
        self.assertEqual(out["counts"]["accepted"], 60)
        self.assertEqual(out["counts"]["applied"], 60)
        self.assertEqual(out["counts"]["rejected"], 0)
        self.assertEqual(
            out["body_sha256"],
            "28d89f900d18a7d89ac6b27d0be4401bbf2a55c9e9a2af1fcda3fc9d28292b07",
        )


class W6ContractConformance(unittest.TestCase):
    def test_w6_contract_constants(self) -> None:
        self.assertEqual(W6_CONFIG["rows"], bench_common.W6_TOTAL_ROWS)
        self.assertEqual(W6_CONFIG["columns"], bench_common.W6_COLUMNS)
        self.assertEqual(W6_CONFIG["cycles"], bench_common.W6_CYCLES)
        self.assertEqual(W6_CONFIG["drain_s"], bench_common.W6_DRAIN_TIMEOUT_S)
        self.assertEqual(W6_CONFIG["quiesce_s"], bench_common.W6_CYCLE_QUIESCE_S)
        self.assertEqual(W6_CONFIG["final_quiesce_s"], bench_common.W6_FINAL_QUIESCE_S)

    def test_w6_sorted_matching_rows_and_middle_id(self) -> None:
        sorted_ids = bench_common.w6_sorted_matching_row_ids()
        self.assertEqual(len(sorted_ids), bench_common.W6_EXPORT_ROWS)
        self.assertEqual(sorted_ids[bench_common.W6_MIDDLE_ROW_INDEX], bench_common.W6_MIDDLE_ROW_ID)
        self.assertEqual(sorted_ids[0], 0)
        self.assertEqual(sorted_ids[-1], 8390)

    def test_w6_golden_oracle_digests(self) -> None:
        oracle = bench_common.w6_oracle()
        base_view = bench_common.W6CycleView(0)
        base_view.export()
        self.assertEqual(base_view.export_digest, oracle["baseline_export_sha256"])

        # Cycle 0 edit
        c0_view = bench_common.W6CycleView(0)
        c0_view.edit_middle_row("cycle0")
        c0_view.export()
        self.assertEqual(c0_view.export_digest, oracle["cycle_0_export_sha256"])

        # Cycle 1 edit
        c1_view = bench_common.W6CycleView(1)
        c1_view.edit_middle_row("cycle1")
        c1_view.export()
        self.assertEqual(c1_view.export_digest, oracle["cycle_1_export_sha256"])

        # Cycle 99 edit
        c99_view = bench_common.W6CycleView(99)
        c99_view.edit_middle_row("cycle99")
        c99_view.export()
        self.assertEqual(c99_view.export_digest, oracle["cycle_99_export_sha256"])

    def test_w6_overlay_discard_between_cycles(self) -> None:
        c0_view = bench_common.W6CycleView(0)
        c0_view.edit_middle_row("cycle0")
        self.assertEqual(c0_view.verify_cell(bench_common.W6_MIDDLE_ROW_ID, 1), "cycle0")

        # Pristine view for cycle 1
        c1_view = bench_common.W6CycleView(1)
        # Should not retain cycle0 overlay
        raw_val = bench_common.w6_cell(bench_common.W6_MIDDLE_ROW_ID, 1)
        self.assertEqual(c1_view.verify_cell(bench_common.W6_MIDDLE_ROW_ID, 1), raw_val)

    def test_w6_lifecycle_adapter_synthetic_run(self) -> None:
        adapter = bench_lifecycle.LifecycleTaskAdapter("native-gui", cycles=5)
        out = adapter.run({"synthetic": True})
        self.assertTrue(out.get("oracle_pass"))
        self.assertEqual(out["cycles_completed"], 5)
        self.assertEqual(out["middle_row_id"], bench_common.W6_MIDDLE_ROW_ID)


if __name__ == "__main__":
    unittest.main()
