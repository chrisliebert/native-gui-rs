#!/usr/bin/env python3
"""Conformance tests for the W4 canvas task contract (BENCH-009 / B-778).

Validates:
1. Frozen workload constants (W4_SEED=774, 1000 primitives, 120 pans, 60 zooms, 200 hit tests, 100 mutations).
2. Canonical trace fingerprint and SHA-256 match the independent Rust task-core.
3. Ground-truth oracle matching (scene SHA-256, hit matches count, and oracle SHA-256).
4. CanvasTaskAdapter conformance across all six frameworks in synthetic mode.
"""

from __future__ import annotations

import unittest
from pathlib import Path

from scripts.benchmarks.adapters.canvas_adapter import CanvasTaskAdapter
from scripts.benchmarks.adapters.common import (
    W4_HIT_TESTS,
    W4_MUTATIONS,
    W4_ORACLE_SHA256,
    W4_PAN_STEPS,
    W4_PRIMITIVES_COUNT,
    W4_SCENE_SHA256,
    W4_SEED,
    W4_TRACE_FP,
    W4_TRACE_SHA256,
    W4_ZOOM_STEPS,
    CanvasBenchmarkState,
    generate_w4_initial_scene,
    generate_w4_trace,
    w4_oracle,
)


class W4ContractConstants(unittest.TestCase):
    def test_frozen_constants_match_specification(self) -> None:
        self.assertEqual(W4_SEED, 774)
        self.assertEqual(W4_PRIMITIVES_COUNT, 1000)
        self.assertEqual(W4_PAN_STEPS, 120)
        self.assertEqual(W4_ZOOM_STEPS, 60)
        self.assertEqual(W4_HIT_TESTS, 200)
        self.assertEqual(W4_MUTATIONS, 100)

    def test_canonical_trace_hash_and_fingerprint(self) -> None:
        actions, raw, fp, sha = generate_w4_trace()
        self.assertEqual(len(actions), 480)
        self.assertEqual(fp, W4_TRACE_FP)
        self.assertEqual(sha, W4_TRACE_SHA256)
        self.assertEqual(fp, "7e1ef041b8afd690")
        self.assertEqual(sha, "3d0cba6feb02ac5dac2079c250cb365bec164f4078ce78fcfa3d1169f11fe750")

    def test_initial_scene_composition(self) -> None:
        scene = generate_w4_initial_scene()
        self.assertEqual(len(scene), 1000)
        rects = [p for p in scene if p["type"] == "Rect"]
        lines = [p for p in scene if p["type"] == "Line"]
        texts = [p for p in scene if p["type"] == "Text"]
        self.assertEqual(len(rects), 598)
        self.assertEqual(len(lines), 191)
        self.assertEqual(len(texts), 211)

    def test_ground_truth_oracle_conformance(self) -> None:
        oracle = w4_oracle()
        self.assertEqual(oracle["primitive_count"], 1000)
        self.assertEqual(oracle["total_actions"], 480)
        self.assertEqual(oracle["hit_tests_total"], 200)
        self.assertEqual(oracle["hit_tests_matched"], 105)
        self.assertEqual(oracle["scene_sha256"], W4_SCENE_SHA256)
        self.assertEqual(oracle["oracle_sha256"], W4_ORACLE_SHA256)
        self.assertEqual(
            oracle["scene_sha256"],
            "9ca927525a85a862c4f585871c4e203e421a4d33de70c5adb862636746159942",
        )
        self.assertEqual(
            oracle["oracle_sha256"],
            "7e3d11cdd018c8ae9d8e23bb6b669fe96ec65faf42601c048c22c572b7c88de3",
        )


class W4SixFrameworkAdapters(unittest.TestCase):
    def test_all_six_frameworks_conform_to_w4_contract(self) -> None:
        frameworks = ["native-gui", "egui", "iced", "slint", "fltk-rs", "tauri"]
        for fw in frameworks:
            adapter = CanvasTaskAdapter(fw)
            result = adapter.run({
                "synthetic": True,
                "task": "W4",
                "run_id": f"conformance-w4-{fw}",
            })
            self.assertTrue(result.get("oracle_pass"), f"{fw} oracle pass")
            self.assertTrue(result.get("durable_output"), f"{fw} durable output")
            self.assertEqual(
                result.get("expanded_trace_sha256"),
                W4_TRACE_SHA256,
                f"{fw} trace sha256",
            )
            self.assertEqual(
                result.get("scene_sha256"),
                W4_SCENE_SHA256,
                f"{fw} scene sha256",
            )
            self.assertEqual(
                result.get("oracle_sha256"),
                W4_ORACLE_SHA256,
                f"{fw} oracle sha256",
            )
            self.assertEqual(result.get("hit_tests_matched"), 105)
            self.assertEqual(result.get("counts", {}).get("semantic_actions"), 480)


if __name__ == "__main__":
    unittest.main(verbosity=2)
