#!/usr/bin/env python3
"""Tests for large-grid proof bundles and claim validation (BENCH-014).

Verifies the immutable proof bundle generator, evidence manifest integrity checks,
and claim admission invariants:
1. Manifest integrity: missing or tampered files trigger failure.
2. No conflation: resident and lazy profiles cannot be mixed.
3. No uncalibrated speed claims: screenshots/in-app timers cannot assert speed/latency
   without an explicit calibrated optical observer.
4. Golden oracle congruence: bundle oracle results must match contract fixtures.
5. Failed cells stay failed: a failed cell cannot be claimed as a win.
"""

from __future__ import annotations

import json
import shutil
import tempfile
import unittest
from pathlib import Path

from scripts.benchmarks.publish.generate_grid_proof_bundle import (
    GridProofError,
    generate_grid_proof_bundle,
    validate_grid_proof_bundle,
)


class GridProofBundleTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temp_dir = tempfile.mkdtemp(prefix="test_grid_proof_")
        self.bundle_dir = Path(self.temp_dir) / "test_bundle"

    def tearDown(self) -> None:
        shutil.rmtree(self.temp_dir, ignore_errors=True)

    def test_generate_and_verify_resident_bundle(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="resident",
            frameworks=["native-gui", "egui"],
            output_dir=self.bundle_dir,
        )
        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertTrue(res["valid"])
        self.assertEqual(res["scale"], "10000x8")
        self.assertEqual(res["profile"], "resident")
        self.assertEqual(res["errors"], [])
        self.assertGreaterEqual(res["checked_artifacts"], 4)
        self.assertEqual(res["verified_claims"], 4)

    def test_generate_and_verify_lazy_bundle(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="lazy",
            frameworks=["native-gui", "slint"],
            output_dir=self.bundle_dir,
        )
        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertTrue(res["valid"])
        self.assertEqual(res["profile"], "lazy")
        self.assertEqual(res["errors"], [])

    def test_reject_missing_raw_artifact(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="resident",
            frameworks=["native-gui"],
            output_dir=self.bundle_dir,
        )
        # Delete trace file
        trace_file = self.bundle_dir / "raw" / "canonical_trace.json"
        self.assertTrue(trace_file.exists())
        trace_file.unlink()

        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertFalse(res["valid"])
        self.assertTrue(any("missing raw artifact" in e for e in res["errors"]))

    def test_reject_tampered_artifact(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="resident",
            frameworks=["native-gui"],
            output_dir=self.bundle_dir,
        )
        trace_file = self.bundle_dir / "raw" / "canonical_trace.json"
        trace_file.write_bytes(trace_file.read_bytes() + b"\n")

        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertFalse(res["valid"])
        self.assertTrue(any("artifact hash mismatch" in e for e in res["errors"]))

    def test_reject_profile_conflation(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="resident",
            frameworks=["native-gui"],
            output_dir=self.bundle_dir,
        )
        # Tamper manifest to claim lazy profile on a resident bundle
        manifest_path = self.bundle_dir / "manifest.json"
        manifest_data = json.loads(manifest_path.read_text(encoding="utf-8"))
        manifest_data["claims"][0]["profile"] = "lazy"
        manifest_path.write_text(json.dumps(manifest_data, indent=2), encoding="utf-8")

        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertFalse(res["valid"])
        self.assertTrue(any("conflates profile" in e for e in res["errors"]))

    def test_reject_uncalibrated_speed_claim(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="resident",
            frameworks=["native-gui"],
            output_dir=self.bundle_dir,
        )
        # Inject an uncalibrated latency claim (screenshots-as-speed-proof rejection)
        manifest_path = self.bundle_dir / "manifest.json"
        manifest_data = json.loads(manifest_path.read_text(encoding="utf-8"))
        manifest_data["claims"].append({
            "claim_id": "test:uncalibrated-speed",
            "framework": "native-gui",
            "metric": "input_to_photon_latency_ms",
            "scale": "10000x8",
            "profile": "resident",
            "value": 16.6,
            "interval": "p50",
            "outcome": "win",
            "raw_artifact": "measurements.json",
            "calibrated_observer": False,
        })
        manifest_path.write_text(json.dumps(manifest_data, indent=2), encoding="utf-8")

        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertFalse(res["valid"])
        self.assertTrue(any("without calibrated observer" in e for e in res["errors"]))

    def test_reject_failed_native_gui_cell_as_win(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="resident",
            frameworks=["native-gui"],
            output_dir=self.bundle_dir,
        )
        manifest_path = self.bundle_dir / "manifest.json"
        manifest_data = json.loads(manifest_path.read_text(encoding="utf-8"))
        # Set value to FAIL but outcome to win
        manifest_data["claims"][0]["value"] = "FAIL"
        manifest_data["claims"][0]["outcome"] = "win"
        manifest_path.write_text(json.dumps(manifest_data, indent=2), encoding="utf-8")

        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertFalse(res["valid"])
        self.assertTrue(any("failed native-gui cell claimed as win" in e for e in res["errors"]))

    def test_reject_oracle_hash_tampering(self) -> None:
        generate_grid_proof_bundle(
            rows=10000,
            columns=8,
            profile="resident",
            frameworks=["native-gui"],
            output_dir=self.bundle_dir,
        )
        bundle_json_path = self.bundle_dir / "bundle.json"
        bundle_data = json.loads(bundle_json_path.read_text(encoding="utf-8"))
        bundle_data["oracle_results"]["export_sha256"] = "0" * 64
        bundle_json_path.write_text(json.dumps(bundle_data, indent=2), encoding="utf-8")

        res = validate_grid_proof_bundle(self.bundle_dir)
        self.assertFalse(res["valid"])
        self.assertTrue(any("oracle export_sha256 mismatch" in e for e in res["errors"]))


if __name__ == "__main__":
    unittest.main(verbosity=2)
