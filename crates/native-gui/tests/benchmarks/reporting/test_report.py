#!/usr/bin/env python3
"""Synthetic BENCH-005 tests; python -B tests/benchmarks/reporting/test_report.py."""

from __future__ import annotations

import copy
import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[5]
SPEC = importlib.util.spec_from_file_location(
    "benchmark_report", ROOT / "scripts/benchmarks/reporting/report.py")
assert SPEC is not None and SPEC.loader is not None
report = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(report)
FIXTURE = json.loads((Path(__file__).parent / "fixture-v1.json").read_bytes())
CONTRACT = report.load_contract(ROOT / "docs/prds/competitive-task-benchmarks")


class SyntheticBundle:
    """Materialize only named, hashed synthetic artifacts in a temporary directory."""

    def __init__(self, root: Path, left: float = 80, right: float = 100,
                 kpi: str = "task", scenario: str = "W1", statistic: str = "median"):
        self.root = root
        self.manifest: dict[str, str] = {}
        for name in ("fixture", "trace", "oracle", "font", "tree",
                     "toolchain", "source", "dependency_lock", "checkpoint"):
            self.put(name, {"synthetic": True, "name": name})
        trace_count = 100 if scenario == "W6" else 240
        trace = report.w1_trace() if scenario == "W1" else b"".join(
            (json.dumps(["probe", index], separators=(",", ":")) + "\n").encode()
            for index in range(trace_count))
        (self.root / "trace").write_bytes(trace)
        self.manifest["trace"] = report.digest(trace)
        self.put("oracle-check", {
            "expected_sha256": self.manifest["oracle"],
            "actual_sha256": self.manifest["oracle"], "pass": True,
        })
        self.put("calibration", {
            "method": "external-changed-region", "error_ms": 0.1,
            "resolution_ms": 0.1, "overhead_fraction": 0.001,
            "warmup_launches": 1, "real_display": True,
        })
        self.put("ownership", {
            "verified": True,
            "processes": [{"pid": 1, "created": "synthetic-pid-creation", "role": "app"}],
            "services": [], "counter_semantics": "synthetic-private-bytes",
            "unresolved": [], "double_counted": [],
        })
        self.bundle = {
            "schema": "BENCH-005/report-input/1", "synthetic": True,
            "contract_id": report.CONTRACT_ID,
            "contract_hashes": copy.deepcopy(report.FROZEN_HASHES),
            "artifacts": self.manifest,
            "host": {
                "id": "synthetic-host", "cpu": "synthetic-cpu", "gpu": "synthetic-gpu",
                "ram_bytes": 8 * 1024**3, "architecture": "synthetic-arch",
                "emulation": "none", "os": "synthetic-os", "kernel": "synthetic-kernel",
                "driver": "synthetic-driver", "power": "synthetic-fixed",
                "display": "synthetic-display", "refresh_hz": 60, "scale": 1,
                "font": "font",
            },
            "sessions": [{
                "id": identity, "ordinal": ordinal,
                "started_utc": f"2026-10-03T{10 + ordinal}:00:00Z",
                "orders": [report.expanded_order(CONTRACT["frameworks"], block, ordinal)
                           for block in range(30)],
                "pair_orders": [report.expanded_order(["native-gui", "tauri"], block, ordinal)
                                for block in range(30)],
            } for ordinal, identity in enumerate(FIXTURE["sessions"])],
            "commands": {"build": "synthetic-no-execution",
                         "replay": "synthetic-no-execution",
                         "analyze": "python -B report.py --input bundle.json"},
            "cells": [],
        }
        comparator = "tauri" if scenario.split("/")[0] in {"W5", "W6"} else "eframe"
        for framework, value in (("native-gui", left), (comparator, right)):
            self.add_cell(framework, value, kpi, scenario, statistic)

    def put(self, name: str, value: object) -> None:
        data = report.canonical(value)
        (self.root / name).write_bytes(data)
        self.manifest[name] = report.digest(data)

    def add_cell(self, framework: str, value: float, kpi: str,
                 scenario: str, statistic: str) -> None:
        definition = next(k for k in CONTRACT["kpis"] if k["id"] == kpi)
        base = scenario.split("/")[0]
        self.put(f"admission-{framework}", {
            "framework": framework, "renderer": f"synthetic-{framework}",
            "source": "source", "dependency_lock": "dependency_lock",
            "reviewers": {
                "author": "synthetic-author", "common_core": "synthetic-core-review",
                "native_ui": "synthetic-ui-review", "licenses_versions": "synthetic-license",
                "resource_ownership": "synthetic-ownership",
                "independent_equivalence": "synthetic-independent",
            },
            "versions": {
                "repo_commit": "0" * 40, "framework_version": "synthetic-1.0.0",
                "backend_version": "synthetic-1", "renderer_version": "synthetic-1",
                "component": "minimal", "release_date": "2026-10-03",
                "official_docs": "https://example.invalid/docs",
                "license": "https://example.invalid/license",
            },
            "tauri": None,
        })
        cell = {
            "id": f"{framework}-{scenario.replace('/', '-')}-{kpi}", "framework": framework,
            "scenario": scenario, "kpi": kpi, "unit": definition["unit"],
            "endpoint": definition["endpoint"], "statistic": statistic,
            "config": {
                "workload": copy.deepcopy(CONTRACT["workloads"][base]),
                "geometry": copy.deepcopy(CONTRACT["geometry"]),
                "limits": copy.deepcopy(CONTRACT["limits"]),
                "sampling": copy.deepcopy(CONTRACT["sampling"]),
                "seed": CONTRACT["seeds"][base],
                "operation": "loaded-probe" if base == "W3" else "full-trace",
                "profile": "resident", "cache": "process-cold/warm-filesystem",
                "optimization": {"opt_level": 3, "lto": False, "codegen_units": 16,
                                 "jobs": 4, "incremental": False},
                "fixture": "fixture", "trace": "trace", "oracle": "oracle",
            },
            "renderer": f"synthetic-{framework}",
            "admitted_renderer": f"synthetic-{framework}",
            "provenance": {
                "repo_commit": "0" * 40, "tree": "tree", "source": "source",
                "dependency_lock": "dependency_lock", "toolchain": "toolchain",
                "framework_version": "synthetic-1.0.0", "backend_version": "synthetic-1",
                "renderer_version": "synthetic-1", "component": "minimal",
                "release_date": "2026-10-03", "official_docs": "https://example.invalid/docs",
                "license": "https://example.invalid/license",
                "admission": f"admission-{framework}", "tauri": None,
            },
            "attempts": [],
        }
        if framework == "tauri":
            for name in ("frontend", "plugins", "assets"):
                self.put(name, {"synthetic": True, "name": name})
            cell["provenance"]["tauri"] = {
                "frontend": "frontend", "plugins": "plugins", "assets": "assets",
                "cli": "synthetic-2", "webview": "synthetic-webview",
                "package_manager": "synthetic-npm-1",
            }
            admission = report.parse_json((self.root / f"admission-{framework}").read_bytes())
            admission["tauri"] = cell["provenance"]["tauri"]
            self.put(f"admission-{framework}", admission)
        sample_count = (240 if base == "W3" else 1000) if statistic.startswith("p") else 1
        if statistic == "slope":
            sample_count = 100
        for session in self.bundle["sessions"]:
            for block in range(30):
                run_id = f"{cell['id']}-{session['id']}-{block}"
                self.put(run_id, {"run_id": run_id, "session": session["id"],
                                  "host_id": self.bundle["host"]["id"],
                                  "config_sha256": report.digest(report.canonical(cell["config"])),
                                  "block": block, "framework": framework,
                                  "scenario": scenario, "kpi": kpi,
                                  "unit": definition["unit"], "endpoint": definition["endpoint"],
                                  "order_position": session[
                                      "pair_orders" if base in {"W5", "W6"} else "orders"
                                  ][block].index(framework),
                                  "runtime": {
                                      **{name: cell["provenance"][name] for name in (
                                          "framework_version", "backend_version", "renderer_version")},
                                      "renderer": cell["renderer"],
                                      "webview": cell["provenance"]["tauri"]["webview"]
                                      if framework == "tauri" else None,
                                  },
                                  "sample_ids": list(range(sample_count)),
                                  "samples": ([10000 + index * value for index in range(100)]
                                              if statistic == "slope" else [value] * sample_count),
                                  "summary": value, "peak_memory_bytes":
                                  max(1024, 10000 + max(0, 99 * value))
                                  if statistic == "slope" else max(1024, value) if kpi == "memory" else 1024,
                                  "disk_bytes": 1024})
                cell["attempts"].append({
                    "session": session["id"], "block": block, "run_id": run_id,
                    "status": "measured", "reason": None, "value": value,
                    "sample_count": sample_count, "counts": {
                        name: len((self.root / "trace").read_bytes().splitlines()) for name in
                        ("input", "accepted", "applied", "visible", "expected")},
                    "complete": True, "oracle_pass": True, "visible_pass": True,
                    "censored": False, "censor_boundary": None,
                    "started_utc": session["started_utc"],
                    "timestamps": {"start_ns": 1, "end_ns": 1 + round(
                        value * (1e9 if definition["unit"] == "s" else 1e6))
                        if value >= 0 else 100},
                    "raw": run_id, "oracle": "oracle-check", "checkpoint": "checkpoint",
                    "calibration": "calibration", "ownership": "ownership",
                    "loss": 0, "queue_peak": 0,
                })
        self.bundle["cells"].append(cell)

    def result(self) -> dict:
        return report.generate(self.bundle, self.root, CONTRACT,
                               report.digest(report.canonical(self.bundle)))

    def rows(self) -> list[dict]:
        return [row for row in self.result()["comparisons"]
                if row["comparator"] == self.bundle["cells"][1]["framework"]
                and row["scenario"] == self.bundle["cells"][0]["scenario"]
                and row["kpi"] == self.bundle["cells"][0]["kpi"]
                and row["statistic"] == self.bundle["cells"][0]["statistic"]
                and row["operation"] == self.bundle["cells"][0]["config"]["operation"]
                and row["profile"] == self.bundle["cells"][0]["config"]["profile"]
                and row["cache"] == self.bundle["cells"][0]["config"]["cache"]]


class StatisticsTests(unittest.TestCase):
    def setUp(self) -> None:
        self.kpi = next(k for k in CONTRACT["kpis"] if k["id"] == "task")

    def test_positive_negative_tie_and_duration_ratio(self) -> None:
        for left, right, delta, percent, benefit, speedup in (
                (80, 100, -20, -20, 20, 1.25),
                (120, 100, 20, 20, -20, 100 / 120),
                (100, 100, 0, 0, 0, 1)):
            result = report.metrics(left, right, self.kpi)
            self.assertEqual(result["absolute_delta"], delta)
            self.assertEqual(result["signed_percent_delta"], percent)
            self.assertEqual(result["benefit"], benefit)
            self.assertEqual(result["speedup"], speedup)

    def test_zero_denominators_and_throughput_are_not_duration_ratios(self) -> None:
        self.assertIsNone(report.metrics(10, 0, self.kpi)["signed_percent_delta"])
        self.assertIsNone(report.metrics(0, 10, self.kpi)["speedup"])
        kpi = next(k for k in CONTRACT["kpis"] if k["id"] == "throughput")
        result = report.metrics(120, 100, kpi)
        self.assertEqual(result["benefit"], 20)
        self.assertIsNone(result["speedup"])

    def test_whole_pair_resampling_preserves_correlation(self) -> None:
        pairs = [(float(i + 10), float(i + 30)) for i in range(30)]
        result = report.paired_statistics(pairs, self.kpi, CONTRACT["sampling"])
        self.assertEqual(result["intervals"]["absolute_delta"], [-20, -20])
        self.assertEqual(result["intervals"]["benefit"], [20, 20])
        self.assertEqual(result["paired_blocks"], 30)
        self.assertEqual(result, report.paired_statistics(pairs, self.kpi, CONTRACT["sampling"]))

    def test_exact_sign_enumeration_add_one_and_ties(self) -> None:
        result = report.paired_statistics([(1, 2), (1, 2)], self.kpi, CONTRACT["sampling"])
        self.assertEqual(result["p_value"], 3 / 5)
        self.assertEqual(result["randomization"], "exact-sign-enumeration/add-one")
        tied = report.paired_statistics([(1, 1)] * 30, self.kpi, CONTRACT["sampling"])
        self.assertEqual(tied["p_value"], 1)

    def test_holm_full_membership_and_monotonic_adjustment(self) -> None:
        values = {"effect": 0.002, **{f"missing-{i}": 1.0 for i in range(29)}}
        self.assertFalse(report.holm(values, 0.05)["effect"]["reject"])
        self.assertTrue(report.holm({"effect": 0.002}, 0.05)["effect"]["reject"])
        corrected = report.holm({"a": 0.01, "b": 0.015, "c": 0.9}, 0.05)
        self.assertEqual(corrected["a"]["adjusted_p"], 0.03)
        self.assertEqual(corrected["b"]["adjusted_p"], 0.03)

    def test_practical_relative_and_absolute_thresholds(self) -> None:
        for left, right, expected in ((80, 100, "win"), (120, 100, "loss"),
                                      (100, 100, "practical-equivalence"),
                                      (99, 100, "practical-equivalence"),
                                      (1, 2, "practical-equivalence"),
                                      (95, 100, "practical-equivalence")):
            with self.subTest(left=left):
                result = report.paired_statistics([(left, right)] * 30, self.kpi, CONTRACT["sampling"])
                self.assertEqual(report.practical(result, self.kpi), expected)
        result = report.paired_statistics([(1, 0)] * 30, self.kpi, CONTRACT["sampling"])
        self.assertEqual(report.practical(result, self.kpi), "inconclusive")

    def test_nearest_rank_launch_tails(self) -> None:
        self.assertEqual(report.nearest_rank(list(range(1000)), 0.95), 949)
        self.assertEqual(report.nearest_rank(list(range(1000)), 0.99), 989)
        with self.assertRaises(report.ValidationError):
            report.nearest_rank([], 0.95)

    def test_relative_only_gate_and_lifecycle_curve(self) -> None:
        kpi = next(k for k in CONTRACT["kpis"] if k["id"] == "throughput")
        result = report.paired_statistics([(120, 100)] * 30, kpi, CONTRACT["sampling"])
        self.assertEqual(report.practical(result, kpi), "win")
        result["intervals"]["relative_benefit"] = [-0.06, 0.02]
        self.assertEqual(report.practical(result, kpi), "inconclusive")
        self.assertEqual(report.lifecycle_slope([1000 + 3 * i for i in range(100)]), 3)
        self.assertEqual(report.lifecycle_slope([1000 - 3 * i for i in range(100)]), -3)
        with self.assertRaises(report.ValidationError):
            report.lifecycle_slope([1000] * 99)


class ReportingTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.fixture = SyntheticBundle(Path(self.temp.name))

    def test_complete_synthetic_report_is_stable_and_never_publishable(self) -> None:
        first = self.fixture.result()
        second = self.fixture.result()
        self.assertEqual(report.canonical(first), report.canonical(second))
        self.assertEqual(report.markdown(first), report.markdown(second))
        self.assertIsNone(first["winner"])
        self.assertFalse(first["publishable"])
        self.assertTrue(all(not row["claim"] for row in first["comparisons"]))
        rows = [r for r in first["comparisons"] if r["statistics"]]
        self.assertEqual(len(rows), 2)
        self.assertTrue(all(row["verdict"] == "win" for row in rows))
        for session in FIXTURE["sessions"]:
            self.assertEqual(sum(row["family"] == "primary" and row["session"] == session
                                 for row in first["comparisons"]), 30)
        self.assertEqual(len(first["feasibility"]), 156)
        self.assertIn(b"missing artifact; no evidence inferred", report.markdown(first))

    def test_missing_invalid_censored_unsupported_attempts_remain_visible(self) -> None:
        attempts = self.fixture.bundle["cells"][0]["attempts"]
        for status in ("failed", "invalid", "unsupported", "not-run", "not-implemented"):
            with self.subTest(status=status):
                original = copy.deepcopy(attempts[0])
                raw_original = report.parse_json(
                    (self.fixture.root / attempts[0]["raw"]).read_bytes())
                attempts[0].update(status=status, reason="synthetic explicit gap", value=None)
                if status == "failed":
                    attempts[0].update(censored=True, censor_boundary=300000)
                self.fixture.put(attempts[0]["raw"], {name: attempts[0][name] for name in
                    ("run_id", "session", "block", "status", "reason",
                     "censored", "censor_boundary")})
                result = self.fixture.result()
                self.assertEqual(result["cells"][1]["counts"].get(status, 0), 1)
                self.assertTrue(any("non-measured" in reason for reason in self.fixture.rows()[0]["reasons"]))
                self.assertIsNone(self.fixture.rows()[0]["statistics"])
                attempts[0] = original
                self.fixture.put(original["raw"], raw_original)
        attempts.pop()
        result = self.fixture.result()
        self.assertEqual(result["cells"][1]["missing_count"], 1)
        self.assertIsNone(self.fixture.rows()[1]["statistics"])

    def test_failed_values_cannot_be_censor_boundaries_or_zeros(self) -> None:
        attempt = self.fixture.bundle["cells"][0]["attempts"][0]
        attempt.update(status="failed", reason="timeout", censored=True,
                       censor_boundary=300000, value=0)
        row = self.fixture.rows()[0]
        self.assertTrue(any("must be null" in reason for reason in row["reasons"]))
        self.assertIsNone(row["statistics"])

    def test_unit_endpoint_renderer_contract_and_unequal_work_rejection(self) -> None:
        cell = self.fixture.bundle["cells"][0]
        for field, value, message in (
                ("unit", "s", "unit/endpoint"), ("endpoint", "model-update", "unit/endpoint"),
                ("renderer", "fallback", "renderer")):
            with self.subTest(field=field):
                original = cell[field]
                cell[field] = value
                self.assertTrue(any(message in reason for reason in self.fixture.rows()[0]["reasons"]))
                cell[field] = original
        cell["config"]["geometry"]["width"] = 42
        self.assertIsNone(self.fixture.rows()[0]["statistics"])
        cell["config"]["geometry"] = copy.deepcopy(CONTRACT["geometry"])
        self.fixture.bundle["contract_id"] = "BENCH-001/0"
        self.assertIsNone(self.fixture.rows()[0]["statistics"])

    def test_checksum_missing_provenance_and_nonfinite_samples(self) -> None:
        (self.fixture.root / "source").write_bytes(b"tampered")
        result = self.fixture.result()
        self.assertTrue(any("SHA-256 mismatch" in issue for issue in result["global_issues"]))
        self.assertTrue(all(row["statistics"] is None for row in result["comparisons"]))
        self.fixture.put("source", {"synthetic": True, "name": "source"})
        cell = self.fixture.bundle["cells"][0]
        del cell["provenance"]["framework_version"]
        self.assertTrue(any("schema keys" in reason for reason in self.fixture.rows()[0]["reasons"]))
        cell["provenance"]["framework_version"] = "synthetic-1"
        cell["attempts"][0]["value"] = float("nan")
        # generate directly so JSON serialization is not the rejection mechanism.
        result = report.generate(self.fixture.bundle, self.fixture.root, CONTRACT, "synthetic")
        rows = [r for r in result["comparisons"] if r["scenario"] == "W1" and r["kpi"] == "task"
                and r["comparator"] == "eframe"]
        self.assertTrue(any("finite nonnegative" in reason for reason in rows[0]["reasons"]))

    def test_inadequate_blocks_duplicates_and_session_order(self) -> None:
        cell = self.fixture.bundle["cells"][0]
        cell["attempts"][1]["block"] = 0
        raw = report.parse_json((self.fixture.root / cell["attempts"][1]["raw"]).read_bytes())
        raw["block"] = 0
        self.fixture.put(cell["attempts"][1]["raw"], raw)
        self.assertTrue(any("duplicate" in reason for reason in self.fixture.rows()[0]["reasons"]))
        self.fixture.bundle["sessions"][0]["orders"][0].reverse()
        self.assertTrue(any("orders mismatch" in reason for reason in self.fixture.rows()[0]["reasons"]))

    def test_calibration_and_unattributable_services_suppress_claims(self) -> None:
        for field, value, message in (
                ("error_ms", 2, "error exceeds"), ("overhead_fraction", 0.02, "overhead"),
                ("method", "requestAnimationFrame", "observation"),
                ("real_display", False, "observation"), ("resolution_ms", 20, "resolution")):
            with self.subTest(field=field):
                data = report.parse_json((self.fixture.root / "calibration").read_bytes())
                original = data[field]
                data[field] = value
                self.fixture.put("calibration", data)
                self.assertTrue(any(message in reason for reason in self.fixture.rows()[0]["reasons"]))
                data[field] = original
                self.fixture.put("calibration", data)
        ownership = report.parse_json((self.fixture.root / "ownership").read_bytes())
        ownership["unresolved"] = ["synthetic-webview-service"]
        self.fixture.put("ownership", ownership)
        self.assertTrue(any("attribution" in reason for reason in self.fixture.rows()[0]["reasons"]))

    def test_raw_summary_counts_oracle_and_unknown_keys(self) -> None:
        attempt = self.fixture.bundle["cells"][0]["attempts"][0]
        for field, value, message in (("value", 81, "summary not derived"),
                                      ("sample_count", 9, "sample count mismatch"),
                                      ("loss", 1, "lost work")):
            original = attempt[field]
            attempt[field] = value
            self.assertTrue(any(message in reason for reason in self.fixture.rows()[0]["reasons"]))
            attempt[field] = original
        attempt["counts"]["applied"] = 0
        self.assertIsNone(self.fixture.rows()[0]["statistics"])
        attempt["counts"]["applied"] = 1065
        attempt["unknown"] = "reject"
        self.assertTrue(any("unknown=" in reason for reason in self.fixture.rows()[0]["reasons"]))

    def test_exploratory_family_does_not_enter_primary_holm(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        fixture = SyntheticBundle(Path(temp.name), kpi="memory")
        rows = fixture.rows()
        self.assertTrue(all(row["family"] == "exploratory" for row in rows))
        self.assertTrue(all("holm" not in row and not row["claim"] for row in rows))
        self.assertTrue(all(row["verdict"] == "inconclusive" for row in rows))

    def test_tail_policy_and_repeated_session_gate(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        fixture = SyntheticBundle(Path(temp.name), kpi="visible_latency",
                                  scenario="W3/100000", statistic="p95")
        cell = fixture.bundle["cells"][0]
        attempt = cell["attempts"][0]
        raw = report.parse_json((fixture.root / attempt["raw"]).read_bytes())
        raw["samples"] = raw["samples"][:240]
        raw["sample_ids"] = raw["sample_ids"][:240]
        fixture.put(attempt["raw"], raw)
        attempt["sample_count"] = 240
        self.assertTrue(any("tail is exploratory" in reason for reason in fixture.rows()[0]["reasons"]))
        self.assertFalse(any(row["claim"] for row in fixture.rows()))

    def test_cli_and_json_parser_fail_closed(self) -> None:
        for data in (b'{"x":1,"x":2}', b'{"x":NaN}'):
            with self.assertRaises(report.ValidationError):
                report.parse_json(data)
        input_path = self.fixture.root / "bundle.json"
        input_path.write_bytes(report.canonical(self.fixture.bundle))
        json_path = self.fixture.root / "report.json"
        md_path = self.fixture.root / "report.md"
        args = ["--input", str(input_path), "--json", str(json_path),
                "--markdown", str(md_path)]
        self.assertEqual(report.main(args), 0)
        self.assertEqual(json_path.read_bytes(), report.canonical(self.fixture.result()))
        self.assertEqual(md_path.read_bytes(), report.markdown(self.fixture.result()))
        self.assertEqual(report.main(args), 2)
        self.assertEqual(report.main(["--input", str(input_path),
                                      "--json", str(input_path), "--markdown", str(md_path)]), 2)

    def test_frozen_fixture_specification_and_w1_trace(self) -> None:
        self.assertEqual(report.digest((Path(__file__).parent / "fixture-v1.json").read_bytes()),
                         "265dd96e62affaf853b600f7aa0a13bb752d65d9f40a6e0d6451cbec3206a208")
        data = report.w1_trace()
        self.assertEqual(len(data.splitlines()), 1065)
        fingerprint = 14695981039346656037
        for byte in data:
            fingerprint = ((fingerprint ^ byte) * 1099511628211) & ((1 << 64) - 1)
        self.assertEqual(f"{fingerprint:016x}", "742fc84974d9cfeb")
        self.fixture.put("trace", [["invalid trace"]])
        self.assertTrue(any("trace" in reason for reason in self.fixture.rows()[0]["reasons"]))

    def test_generated_negative_tie_and_zero_reports(self) -> None:
        for left, right, expected in ((120, 100, "loss"), (100, 100, "practical-equivalence"),
                                      (10, 0, "inconclusive"), (0, 100, "win")):
            with self.subTest(left=left, right=right):
                with tempfile.TemporaryDirectory() as directory:
                    fixture = SyntheticBundle(Path(directory), left, right)
                    rows = fixture.rows()
                    self.assertTrue(all(row["verdict"] == expected for row in rows))
                    if right == 0:
                        self.assertIsNone(rows[0]["statistics"]["signed_percent_delta"])
                        self.assertIsNone(rows[0]["statistics"]["intervals"]["signed_percent_delta"])
                    if left == 0:
                        self.assertIsNone(rows[0]["statistics"]["speedup"])

    def test_repeat_session_conflict_suppresses_win(self) -> None:
        cell = self.fixture.bundle["cells"][0]
        for attempt in cell["attempts"][30:]:
            raw = report.parse_json((self.fixture.root / attempt["raw"]).read_bytes())
            raw.update(samples=[120], summary=120)
            self.fixture.put(attempt["raw"], raw)
            attempt["value"] = 120
            attempt["timestamps"]["end_ns"] = 120000001
        rows = self.fixture.rows()
        self.assertEqual([row["practical"] for row in rows], ["win", "loss"])
        self.assertTrue(all(row["verdict"] == "inconclusive" for row in rows))

    def test_operation_tracks_never_enter_headline_family_retrospectively(self) -> None:
        for cell in self.fixture.bundle["cells"]:
            cell["config"]["operation"] = "partial-trace"
            for attempt in cell["attempts"]:
                raw = report.parse_json((self.fixture.root / attempt["raw"]).read_bytes())
                raw["config_sha256"] = report.digest(report.canonical(cell["config"]))
                self.fixture.put(attempt["raw"], raw)
        rows = self.fixture.rows()
        self.assertTrue(all(row["family"] == "exploratory" for row in rows))
        self.assertTrue(all(row["verdict"] == "inconclusive" for row in rows))
        self.assertTrue(all("holm" not in row for row in rows))

    def test_failed_unknown_session_and_extra_attempt_cannot_disappear(self) -> None:
        extra = copy.deepcopy(self.fixture.bundle["cells"][0]["attempts"][0])
        extra.update(session="undeclared-session", run_id="extra", status="failed",
                     reason="synthetic failure", value=None)
        self.fixture.put("extra-raw", {name: extra[name] for name in (
            "run_id", "session", "block", "status", "reason", "censored", "censor_boundary")})
        extra["raw"] = "extra-raw"
        self.fixture.bundle["cells"][0]["attempts"].append(extra)
        result = self.fixture.result()
        self.assertTrue(all(row["statistics"] is None for row in self.fixture.rows()))
        self.assertEqual(result["cells"][1]["counts"]["failed"], 1)
        self.assertEqual(len(result["cells"][1]["attempts"]), 61)

    def test_shipping_is_exact_and_has_no_significance_claim(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            fixture = SyntheticBundle(Path(directory), 1000, 1200, "shipping",
                                      statistic="exact")
            rows = fixture.rows()
            self.assertTrue(all(row["verdict"] == "descriptive" for row in rows))
            self.assertTrue(all(row["statistics"]["p_value"] is None for row in rows))
            self.assertTrue(all(row["statistics"]["speedup"] is None for row in rows))

    def test_tauri_and_negative_lifecycle_curve_remain_exploratory(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            fixture = SyntheticBundle(Path(directory), -3, 2, "lifecycle_slope",
                                      "W6", "slope")
            rows = fixture.rows()
            self.assertTrue(all(row["statistics"]["absolute_delta"] == -5 for row in rows))
            self.assertTrue(all(row["verdict"] == "exploratory" for row in rows))
            fixture.bundle["cells"][1]["provenance"]["tauri"]["webview"] = ""
            self.assertTrue(any("webview" in reason for reason in fixture.rows()[0]["reasons"]))

    def test_artifact_escape_and_missing_hash_remain_visible(self) -> None:
        self.fixture.bundle["artifacts"]["../escape"] = "0" * 64
        result = self.fixture.result()
        self.assertTrue(any("escapes bundle" in reason for reason in result["global_issues"]))
        del self.fixture.bundle["artifacts"]["../escape"]
        del self.fixture.bundle["artifacts"]["fixture"]
        self.assertTrue(any("immutable manifest" in reason for reason in self.fixture.rows()[0]["reasons"]))

    def test_host_runtime_order_and_configuration_mismatches(self) -> None:
        attempt = self.fixture.bundle["cells"][0]["attempts"][0]
        original = report.parse_json((self.fixture.root / attempt["raw"]).read_bytes())
        for key, value, message in (
                ("host_id", "other-host", "host identity"),
                ("runtime", {}, "runtime/renderer"),
                ("order_position", -1, "launch order"),
                ("config_sha256", "0" * 64, "configuration/fixture")):
            with self.subTest(key=key):
                raw = copy.deepcopy(original)
                raw[key] = value
                self.fixture.put(attempt["raw"], raw)
                self.assertTrue(any(message in reason for reason in self.fixture.rows()[0]["reasons"]))
        self.fixture.put(attempt["raw"], original)
        cell = self.fixture.bundle["cells"][0]
        cell["provenance"]["framework_version"] = "unadmitted"
        self.assertTrue(any("versions differ" in reason for reason in self.fixture.rows()[0]["reasons"]))

    def test_limits_incomplete_counts_and_censor_boundary_rejection(self) -> None:
        attempt = self.fixture.bundle["cells"][0]["attempts"][0]
        attempt["value"] = 300001
        self.assertTrue(any("frozen ceiling" in reason for reason in self.fixture.rows()[0]["reasons"]))
        attempt.update(value=80)
        attempt["counts"]["expected"] = 1000
        self.assertTrue(any("incomplete" in reason for reason in self.fixture.rows()[0]["reasons"]))
        for name in attempt["counts"]:
            attempt["counts"][name] = 1000
        self.assertTrue(any("expanded trace" in reason for reason in self.fixture.rows()[0]["reasons"]))
        for name in attempt["counts"]:
            attempt["counts"][name] = 1065
        attempt.update(status="failed", reason="timeout", value=None, censored=True,
                       censor_boundary=-1)
        self.assertTrue(any("censor boundary" in reason for reason in self.fixture.rows()[0]["reasons"]))


if __name__ == "__main__":
    unittest.main()
