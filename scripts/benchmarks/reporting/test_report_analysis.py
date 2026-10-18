#!/usr/bin/env python3
"""Fixture tests for the BENCH-001 1.1.0 analysis additions (B-1235).

Run from the repository root:

    python3 -m unittest discover -s scripts/benchmarks/reporting -p 'test_*.py' -v
"""

from __future__ import annotations

import json
import math
import tempfile
import unittest
from pathlib import Path

import report

REAL_ROOT = Path(__file__).resolve().parents[3]
CONTRACT_DIR = REAL_ROOT / "docs/prds/competitive-task-benchmarks"
CONTRACT_PATH = CONTRACT_DIR / "contract-v1.json"

HOST = {
    "id": "fixture-host",
    "cpu": "fixture-cpu",
    "gpu": "fixture-gpu",
    "ram_bytes": 16 * 1024**3,
    "architecture": "x86_64",
    "emulation": "none",
    "os": "Linux",
    "kernel": "fixture-kernel",
    "driver": "fixture-driver",
    "power": "ac",
    "display": "x11",
    "refresh_hz": 60,
    "scale": 1.0,
    "font": "fixture-font",
}


def _contract() -> dict:
    return json.loads(CONTRACT_PATH.read_text(encoding="utf-8"))


class PreregistrationTests(unittest.TestCase):
    def test_payload_is_exactly_the_hash_scope_without_the_pin(self) -> None:
        contract = _contract()
        section = contract[report.PREREGISTRATION_KEY]
        payload = report.preregistration_payload(contract)
        self.assertEqual(list(payload), section["hash_scope"])
        self.assertNotIn("manifest_sha256", payload)
        self.assertNotIn(report.PREREGISTRATION_KEY, payload)

    def test_real_contract_hash_matches_the_pin(self) -> None:
        contract = _contract()
        expected = contract[report.PREREGISTRATION_KEY]["manifest_sha256"]
        self.assertEqual(report.verify_preregistration(contract), expected)

    def test_tampering_a_scoped_field_changes_the_hash(self) -> None:
        contract = _contract()
        baseline = report.preregistration_sha256(contract)
        contract[report.PREREGISTRATION_KEY]["sessions"] += 1
        self.assertNotEqual(report.preregistration_sha256(contract), baseline)
        with self.assertRaises(report.ValidationError):
            report.verify_preregistration(contract)

    def test_missing_section_is_rejected(self) -> None:
        contract = _contract()
        del contract[report.PREREGISTRATION_KEY]
        with self.assertRaises(report.ValidationError):
            report.preregistration_payload(contract)

    def test_frozen_contract_pins_match_the_checkout(self) -> None:
        report.load_contract(CONTRACT_DIR)


class MdeTests(unittest.TestCase):
    def test_known_pairs(self) -> None:
        result = report.paired_mde([(10.0, 9.0), (12.0, 10.0), (11.0, 10.0)])
        self.assertEqual(result["blocks"], 3)
        self.assertAlmostEqual(result["sd"], math.sqrt(1 / 3), places=9)
        self.assertAlmostEqual(result["multiplier"], 2.8015852181129683, places=9)
        self.assertAlmostEqual(result["absolute"], 0.93386172, places=6)
        self.assertIsNone(result["relative"])
        self.assertIsNone(result["reason"])

    def test_fewer_than_two_blocks(self) -> None:
        result = report.paired_mde([(10.0, 9.0)])
        self.assertIsNone(result["absolute"])
        self.assertEqual(result["reason"], "fewer than 2 paired blocks")

    def test_zero_variance_has_no_finite_mde(self) -> None:
        result = report.paired_mde([(5.0, 4.0), (6.0, 5.0)])
        self.assertEqual(result["sd"], 0.0)
        self.assertIsNone(result["absolute"])
        self.assertEqual(result["reason"], "zero standard deviation: no finite MDE")


class AaNoiseTests(unittest.TestCase):
    def test_insufficient_pairs_yield_no_floor(self) -> None:
        result = report.aa_noise([(1000.0, 1000.0 + index) for index in range(19)])
        self.assertEqual(result["status"], "insufficient-pairs")
        self.assertEqual(result["pairs"], 19)
        self.assertIsNone(result["relative_p95"])
        self.assertIn("no A/A noise floor", result["reason"])

    def test_nearest_rank_p95_and_absolute_p95(self) -> None:
        pairs = [(1000.0, 1000.0 + index) for index in range(20)]
        result = report.aa_noise(pairs)
        self.assertEqual(result["status"], "measured")
        self.assertEqual(result["pairs"], 20)
        self.assertAlmostEqual(result["relative_p95"], 18 / 1009, places=12)
        self.assertEqual(result["absolute_p95"], 18.0)
        self.assertEqual(result["relative_max"], 19 / 1009.5)

    def test_nonpositive_midpoint_is_skipped(self) -> None:
        pairs = [(1000.0, 1000.0 + index) for index in range(20)]
        pairs.append((0.0, 0.0))
        result = report.aa_noise(pairs)
        self.assertEqual(result["skipped_pairs"], 1)
        self.assertEqual(result["pairs"], 20)

    def test_synthetic_calibration_artifact(self) -> None:
        payload = {
            "schema": report.AA_SCHEMA,
            "synthetic": True,
            "host": HOST,
            "conditions": "fixture pairs, not host evidence",
            "pairs": [
                {"block": index, "framework": "native-gui",
                 "first": 1000.0, "second": 1000.0 + index}
                for index in range(20)
            ],
        }
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "aa.json"
            path.write_text(json.dumps(payload), encoding="utf-8")
            result = report.load_aa_calibration(path, HOST)
        self.assertEqual(result["status"], "synthetic-fixture")
        self.assertEqual(result["pairs"], 20)
        self.assertEqual(len(result["input_sha256"]), 64)
        self.assertIn("not host evidence", result["reason"])

    def test_calibration_host_must_match(self) -> None:
        payload = {
            "schema": report.AA_SCHEMA,
            "synthetic": True,
            "host": {**HOST, "id": "different-host"},
            "conditions": "fixture",
            "pairs": [],
        }
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "aa.json"
            path.write_text(json.dumps(payload), encoding="utf-8")
            with self.assertRaises(report.ValidationError):
                report.load_aa_calibration(path, HOST)


if __name__ == "__main__":
    unittest.main()
