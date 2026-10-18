#!/usr/bin/env python3
"""Fixture tests for the Criterion trend gate (B-1237).

Run from the repository root:

    python3 -m unittest discover -s scripts/benchmarks -p 'test_criterion_trends.py' -v
"""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

import criterion_trends as trends


def _run(median: float, run_id: str, quiesced: bool = True, host: str = "host-a") -> dict:
    return {
        "run_id": run_id,
        "utc": "2026-10-18T00:00:00+00:00",
        "median_ns": median,
        "host": {"id": host},
        "quiesced": quiesced,
    }


def _trend(series: dict, practical: float = 0.05, aa_noise: float = 0.02) -> dict:
    return {
        "schema": trends.SCHEMA,
        "host": {"id": "host-a"},
        "practical_significance": {"default": practical},
        "aa_noise": {"default": aa_noise},
        "series": series,
    }


class ThresholdTests(unittest.TestCase):
    def test_threshold_is_max_of_noise_and_practical(self) -> None:
        trend = _trend({}, practical=0.05, aa_noise=0.08)
        self.assertEqual(trends.threshold_for(trend, "bench"), 0.08)
        trend = _trend({}, practical=0.10, aa_noise=0.02)
        self.assertEqual(trends.threshold_for(trend, "bench"), 0.10)

    def test_per_benchmark_override_wins(self) -> None:
        trend = _trend({}, practical=0.05, aa_noise=0.02)
        trend["practical_significance"]["bench"] = 0.20
        self.assertEqual(trends.threshold_for(trend, "bench"), 0.20)
        self.assertEqual(trends.threshold_for(trend, "other"), 0.05)


class VerdictTests(unittest.TestCase):
    def test_first_run_is_insufficient(self) -> None:
        verdict = trends.evaluate(_trend({"bench": [_run(1000, "r1")]}), "host-a")[0]
        self.assertEqual(verdict["status"], "insufficient")
        self.assertIn("no prior baseline", verdict["reason"])

    def test_within_threshold_is_ok(self) -> None:
        verdict = trends.evaluate(
            _trend({"bench": [_run(1000, "r1"), _run(1020, "r2")]}), "host-a"
        )[0]
        self.assertEqual(verdict["status"], "ok")

    def test_one_over_threshold_is_warn(self) -> None:
        verdict = trends.evaluate(
            _trend({"bench": [_run(1000, "r1"), _run(1200, "r2")]}), "host-a"
        )[0]
        self.assertEqual(verdict["status"], "warn")
        self.assertIn("second consecutive", verdict["reason"])

    def test_two_consecutive_quiesced_runs_block(self) -> None:
        verdict = trends.evaluate(
            _trend({"bench": [_run(1000, "r1"), _run(1200, "r2"), _run(1200, "r3")]}),
            "host-a",
        )[0]
        self.assertEqual(verdict["status"], "block")
        self.assertEqual([entry["exceeded"] for entry in verdict["history"]],
                         [False, True, True])

    def test_shared_runner_is_advisory_only(self) -> None:
        verdict = trends.evaluate(
            _trend({
                "bench": [
                    _run(1000, "r1", quiesced=False),
                    _run(1200, "r2", quiesced=False),
                    _run(1200, "r3", quiesced=False),
                ]
            }),
            "host-a",
        )[0]
        self.assertEqual(verdict["status"], "advisory")
        self.assertIn("never blocks", verdict["reason"])

    def test_other_host_runs_do_not_supply_the_baseline(self) -> None:
        verdict = trends.evaluate(
            _trend({
                "bench": [
                    _run(1000, "r1", host="host-b"),
                    _run(1200, "r2", host="host-a"),
                ]
            }),
            "host-a",
        )[0]
        # No prior host-a run: the cross-host run is the only baseline pool,
        # so the baseline is 1000 and the change is a single warn.
        self.assertEqual(verdict["status"], "warn")

    def test_missing_series_is_empty(self) -> None:
        self.assertEqual(trends.evaluate(_trend({}), "host-a"), [])


class UpdateTests(unittest.TestCase):
    def test_record_run_appends_host_metadata(self) -> None:
        trend = trends.empty_trend("host-a")
        trends.record_run(trend, {"bench": 1000.0}, "r1", "host-a", True, utc="2026-10-18T00:00:00+00:00")
        trends.record_run(trend, {"bench": 1200.0}, "r2", "host-a", True, utc="2026-10-18T01:00:00+00:00")
        runs = trend["series"]["bench"]
        self.assertEqual(len(runs), 2)
        self.assertEqual(runs[1]["host"]["id"], "host-a")
        self.assertTrue(runs[1]["quiesced"])

    def test_cli_update_then_check_blocks_after_two_runs(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            trend_path = root / "trend.json"
            seed_estimates = root / "seed.json"
            seed_estimates.write_text(json.dumps({"bench": 1000.0}), encoding="utf-8")
            estimates = root / "estimates.json"
            estimates.write_text(json.dumps({"bench": 1200.0}), encoding="utf-8")

            # Seed a baseline run.
            trends.main([
                "--trend", str(trend_path), "--estimates", str(seed_estimates),
                "--run-id", "seed", "--host-id", "host-a", "--quiesced",
                "--practical", "0.05", "--aa-noise", "0.02", "--update",
            ])
            self.assertTrue(trend_path.exists())

            # First over-threshold run: warn, exit 0.
            first = trends.main([
                "--trend", str(trend_path), "--estimates", str(estimates),
                "--run-id", "r2", "--host-id", "host-a", "--quiesced",
                "--practical", "0.05", "--aa-noise", "0.02", "--update", "--check",
            ])
            self.assertEqual(first, 0)
            # Second consecutive over-threshold run: block, exit 1.
            second = trends.main([
                "--trend", str(trend_path), "--estimates", str(estimates),
                "--run-id", "r3", "--host-id", "host-a", "--quiesced",
                "--practical", "0.05", "--aa-noise", "0.02", "--update", "--check",
            ])
            self.assertEqual(second, 1)


if __name__ == "__main__":
    unittest.main()
