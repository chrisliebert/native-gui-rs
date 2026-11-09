#!/usr/bin/env python3
"""Conformance tests for the W2-L large-grid contract (BENCH-012 / B-783).

Cross-checks ``scripts/benchmarks/adapters/common.py`` against the frozen
constants and ground-truth fixtures in
``docs/prds/competitive-task-benchmarks/contract-v1.json`` (the additive
``w2_large_grid`` section, BENCH-001/1.1.0). The Rust suite
(``crates/native-gui/tests/benchmark_contracts.rs``) recomputes the same canonical
trace fingerprint and export sentinel independently, so a divergence between
the Python and Rust generators fails one of the two suites.

No timing is taken here; this is fixtures and rules only. Run with::

    python tests/benchmarks/test_w2l_contract.py
"""

from __future__ import annotations

import importlib.util
import json
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True

REPO_ROOT = Path(__file__).resolve().parents[2]
COMMON = REPO_ROOT / "scripts" / "benchmarks" / "adapters" / "common.py"
CONTRACT = REPO_ROOT / "docs" / "prds" / "competitive-task-benchmarks" / "contract-v1.json"

SPEC = importlib.util.spec_from_file_location("bench_common", COMMON)
common = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
sys.modules["bench_common"] = common
SPEC.loader.exec_module(common)

with CONTRACT.open(encoding="utf-8") as handle:
    CONTRACT_DATA = json.load(handle)

W2L = CONTRACT_DATA["w2_large_grid"]
FIXTURE = W2L["fixtures"]["10000x8/resident"]

CANONICAL_ROWS = 10000
CANONICAL_COLUMNS = 8


class W2LContractConstants(unittest.TestCase):
    def test_section_amends_v1_without_changing_it(self) -> None:
        self.assertEqual(CONTRACT_DATA["contract_id"], "BENCH-001/1.0.0")
        self.assertEqual(W2L["contract_id"], "BENCH-001/1.1.0")
        self.assertEqual(W2L["amends"], "BENCH-001/1.0.0")
        self.assertEqual(W2L["owner"], "B-783")
        self.assertEqual(W2L["status"], "fixtures-feasibility-only-no-measurement")

    def test_axes_match_the_frozen_w2l_workload(self) -> None:
        frozen = CONTRACT_DATA["workloads"]["W2-L"]
        self.assertEqual(W2L["rows"], frozen["rows"])
        self.assertEqual(W2L["columns"], frozen["columns"])
        self.assertEqual(W2L["profiles"], frozen["profiles"])
        self.assertEqual(W2L["scroll_actions"], frozen["scroll_actions"])
        self.assertEqual(W2L["jump_actions"], frozen["jump_actions"])
        self.assertEqual(W2L["edits"], frozen["edits"])
        self.assertEqual(W2L["update_batches"], frozen["update_batches"])
        self.assertEqual(W2L["updates_per_batch"], frozen["updates_per_batch"])
        self.assertEqual(W2L["loaded_probes"], frozen["loaded_probes"])
        self.assertEqual(W2L["predicate_divisors"], frozen["predicate_divisors"])
        self.assertEqual(len(W2L["scenarios"]), 9)

    def test_python_generator_constants_match_the_contract(self) -> None:
        self.assertEqual(tuple(W2L["rows"]), common.W2L_ROWS)
        self.assertEqual(tuple(W2L["columns"]), common.W2L_COLUMNS)
        self.assertEqual(tuple(W2L["profiles"]), common.W2L_PROFILES)
        self.assertEqual(tuple(W2L["scenarios"]), common.W2L_SCENARIOS)
        self.assertEqual(W2L["scroll_actions"], common.W2L_SCROLL_ACTIONS)
        self.assertEqual(W2L["jump_actions"], common.W2L_JUMP_ACTIONS)
        self.assertEqual(W2L["edits"], common.W2L_EDITS)
        self.assertEqual(W2L["update_batches"], common.W2L_UPDATE_BATCHES)
        self.assertEqual(W2L["updates_per_batch"], common.W2L_UPDATES_PER_BATCH)
        self.assertEqual(W2L["loaded_probes"], common.W2L_LOADED_PROBES)
        self.assertEqual(W2L["edit_stride"], common.W2L_EDIT_STRIDE)
        self.assertEqual(W2L["update_stride"], common.W2L_UPDATE_STRIDE)
        self.assertEqual(W2L["band_width"], common.W2L_BAND_WIDTH)
        self.assertEqual(W2L["viewport_rows"], common.W2L_VIEWPORT_ROWS)
        self.assertEqual(tuple(W2L["predicate_divisors"]), common.W2L_PREDICATE_DIVISORS)
        self.assertEqual(W2L["empty_label"], common.W2L_EMPTY_LABEL)

    def test_the_frozen_feasibility_matrix_is_untouched(self) -> None:
        self.assertEqual(len(CONTRACT_DATA["grid_feasibility"]), 12)
        for row in CONTRACT_DATA["grid_feasibility"]:
            for framework in CONTRACT_DATA["frameworks"]:
                self.assertEqual(row[framework], "not-implemented")


class W2LGroundTruthFixtures(unittest.TestCase):
    def test_canonical_trace_fingerprint_matches_the_fixture(self) -> None:
        records, raw, fingerprint, digest = common.generate_w2l_trace(
            CANONICAL_ROWS, CANONICAL_COLUMNS, "resident"
        )
        self.assertEqual(len(records), FIXTURE["trace_records"])
        self.assertEqual(fingerprint, FIXTURE["trace_fingerprint"])
        self.assertEqual(digest, FIXTURE["trace_sha256"])
        self.assertTrue(raw.endswith(b"\n"))

    def test_canonical_export_digest_matches_the_fixture(self) -> None:
        oracle = common.w2l_oracle(CANONICAL_ROWS, CANONICAL_COLUMNS, "resident")
        self.assertEqual(oracle["export_bytes"], FIXTURE["export_bytes"])
        self.assertEqual(oracle["export_fingerprint"], FIXTURE["export_fingerprint"])
        self.assertEqual(oracle["export_sha256"], FIXTURE["export_sha256"])

    def test_fingerprint_is_the_shared_fnv1a_convention(self) -> None:
        self.assertEqual(common.fnv1a_64(b""), 14695981039346656037)
        example = b"abc"
        self.assertEqual(
            common.fnv1a_64(example), common.fnv1a_64(bytearray(example))
        )


class W2LOperationOracles(unittest.TestCase):
    def test_scroll_and_jump_tops_stay_in_band(self) -> None:
        for rows in common.W2L_ROWS:
            tops = [common.w2l_scroll_top(i, rows) for i in range(common.W2L_SCROLL_ACTIONS)]
            self.assertTrue(all(top + common.W2L_VIEWPORT_ROWS <= rows for top in tops))
            self.assertTrue(all(b >= a for a, b in zip(tops, tops[1:])))
            self.assertEqual(tops[0], 0)
            self.assertEqual(tops[-1], rows - common.W2L_VIEWPORT_ROWS)
            for i in range(common.W2L_JUMP_ACTIONS):
                self.assertLessEqual(
                    common.w2l_jump_top(i, rows) + common.W2L_VIEWPORT_ROWS, rows
                )
            self.assertEqual(
                common.w2l_jump_top(2, rows) + common.W2L_VIEWPORT_ROWS, rows
            )

    def test_band_starts_are_aligned_and_in_range(self) -> None:
        for columns in common.W2L_COLUMNS:
            for i in range(common.W2L_JUMP_ACTIONS):
                start = common.w2l_band_start(i, columns)
                self.assertEqual(start % common.W2L_BAND_WIDTH, 0)
                self.assertLessEqual(start + common.W2L_BAND_WIDTH, columns)

    def test_edit_rows_are_distinct_and_updates_are_last_write_wins(self) -> None:
        for rows in common.W2L_ROWS:
            edits = [common.w2l_edit_row(i, rows) for i in range(common.W2L_EDITS)]
            self.assertEqual(len(set(edits)), common.W2L_EDITS)
            winners = common.w2l_last_write_wins(rows)
            total = common.w2l_update_sequence()
            self.assertEqual(len(winners), min(total, rows))
            for row, winner in winners.items():
                self.assertEqual(common.w2l_update_row(winner, rows), row)
                self.assertGreaterEqual(winner + rows, total)

    def test_filter_predicates_match_the_declared_counts(self) -> None:
        for rows in common.W2L_ROWS:
            matches = {
                str(divisor): len(common.w2l_predicate_matches(rows, divisor))
                for divisor in common.W2L_PREDICATE_DIVISORS
            }
            self.assertEqual(matches["0"], 0)
            self.assertEqual(matches["100"], rows // 100)
            self.assertEqual(matches["10"], rows // 10)
            self.assertEqual(matches["1"], rows)


class W2LAdmissionRules(unittest.TestCase):
    def test_rejection_cases_are_named_and_patched(self) -> None:
        cases = W2L["rejections"]
        self.assertGreaterEqual(len(cases), 8)
        names = [case["name"] for case in cases]
        self.assertEqual(len(set(names)), len(names))
        self.assertIn("lazy-row-count-only", names)
        for case in cases:
            self.assertTrue(case["patch"], case["name"])

    def test_row_count_alone_is_not_proof(self) -> None:
        self.assertTrue(W2L["admission"]["lazy_row_count_is_not_proof"])
        self.assertIn("realized_cell_counts", W2L["admission"]["required_evidence"])

    def test_per_cell_limits_are_frozen(self) -> None:
        limits = W2L["cell_limits"]
        self.assertEqual(limits["max_cell_utf8_bytes"], 1024)
        self.assertEqual(limits["max_columns"], 32)
        self.assertEqual(limits["max_rows_required"], 1000000)
        self.assertEqual(limits["lazy_cache_rows"], 4096)
        self.assertEqual(limits["lazy_cache_bytes"], 16 * 1024 * 1024)
        self.assertEqual(limits["scroll_extent_max_rows_at_24px"], 2**31 // 24)


class W2LSixFrameworkAdapters(unittest.TestCase):
    def test_all_six_frameworks_conform_to_w2l_resident_and_lazy(self) -> None:
        from scripts.benchmarks.adapters.table_adapter import TableTaskAdapter

        frameworks = ["native-gui", "egui", "iced", "slint", "fltk-rs", "tauri"]
        for fw in frameworks:
            for profile in ("resident", "lazy"):
                adapter = TableTaskAdapter(fw, rows=10000, columns=8)
                result = adapter.run({
                    "synthetic": True,
                    "task": "W2-L",
                    "profile": profile,
                    "run_id": f"conformance-{fw}-{profile}",
                })
                self.assertTrue(result.get("oracle_pass"), f"{fw}/{profile} oracle pass")
                self.assertTrue(result.get("durable_output"), f"{fw}/{profile} durable output")
                self.assertEqual(
                    result.get("expanded_trace_sha256"),
                    FIXTURE["trace_sha256"],
                    f"{fw}/{profile} trace sha256",
                )
                self.assertEqual(
                    result.get("oracle_sha256"),
                    FIXTURE["export_sha256"],
                    f"{fw}/{profile} oracle export sha256",
                )
                self.assertEqual(result.get("counts", {}).get("semantic_actions"), 4620)


if __name__ == "__main__":
    unittest.main(verbosity=2)
