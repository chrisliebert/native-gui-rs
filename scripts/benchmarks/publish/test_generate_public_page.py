#!/usr/bin/env python3
"""Self-tests for the public benchmark page generator (B-1239 / BENCH-022).

Run from the repository root:

    python3 -m unittest discover -s scripts/benchmarks/publish -p 'test_*.py' -v

The suite renders the *real* committed bundles for a smoke check and builds a
throw-away repository copy for the failure modes. The copy keeps the published
bundle tree and every file its manifests pin, so the fixtures stay honest: no
invented measurement data is introduced.
"""

from __future__ import annotations

import contextlib
import hashlib
import io
import json
import shutil
import tempfile
import unittest
from pathlib import Path

import generate_public_page as pagegen

REAL_ROOT = Path(__file__).resolve().parents[3]
PUBLIC = Path("docs/benchmarks/public")
FIXTURE_FILES = (
    "apps/native-gui-examples/examples/gui_widget_window.rs",
    "scripts/benchmarks/apps/egui-min/Cargo.toml",
    "scripts/benchmarks/apps/egui-min/Cargo.lock",
    "scripts/benchmarks/apps/iced-min/Cargo.toml",
    "scripts/benchmarks/apps/iced-min/Cargo.lock",
    "scripts/benchmarks/apps/tauri-min/Cargo.lock",
    "scripts/benchmarks/apps/tauri-min/tauri.conf.json",
    "scripts/benchmarks/apps/electron-min/package.json",
)


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


class TempRepoTest(unittest.TestCase):
    """A disposable repository containing only the files the bundles pin."""

    def setUp(self) -> None:
        self._temporary = tempfile.TemporaryDirectory(prefix="bench-publish-test-")
        self.root = Path(self._temporary.name)
        shutil.copytree(REAL_ROOT / PUBLIC, self.root / PUBLIC)
        for relative in FIXTURE_FILES:
            destination = self.root / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(REAL_ROOT / relative, destination)

    def tearDown(self) -> None:
        self._temporary.cleanup()

    def _bundle_path(self, bundle_id: str, name: str) -> Path:
        return self.root / PUBLIC / "bundles" / bundle_id / name

    def _rewrite_manifest_hashes(self, bundle_id: str, relative_paths: tuple[str, ...]) -> None:
        manifest_path = self._bundle_path(bundle_id, "manifest.json")
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        wanted = set(relative_paths)
        for entry in manifest["artifacts"]:
            if entry["path"] in wanted:
                entry["sha256"] = _sha256(self.root / entry["path"])
        manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    def _write_updates(self, updates: list[dict]) -> None:
        (self.root / PUBLIC / "component-updates.json").write_text(
            json.dumps({"schema": pagegen.UPDATES_SCHEMA, "updates": updates}, indent=2) + "\n",
            encoding="utf-8",
        )


class RealBundleTests(unittest.TestCase):
    def test_real_bundles_verify_and_render(self) -> None:
        page = pagegen.build_page(REAL_ROOT)
        self.assertEqual([bundle.bundle_id for bundle in page.bundles], [
            "biz-003-bare-window-2026-09-25",
            "biz-003-webview-package-2026-09-25",
        ])
        self.assertEqual(len(page.claims), 24)
        self.assertFalse(page.flagged_claims)
        values = {(claim.framework, claim.metric): claim.value for claim in page.claims}
        self.assertEqual(values[("native-gui", "time-to-window (median)")], "443.5 ms")
        self.assertEqual(values[("native-gui", "release executable size")], "703,488 B (0.67 MiB)")
        self.assertEqual(values[("Electron", "runtime payload size")], "383,946,997 B (366.16 MiB)")
        ttw = next(claim for claim in page.claims if claim.framework == "native-gui" and claim.metric == "time-to-window (median)")
        self.assertIn("95% bootstrap CI:", ttw.interval)

    def test_generated_outputs_match_checked_in_page(self) -> None:
        self.assertEqual(pagegen.main(["--repo-root", str(REAL_ROOT), "--check"]), 0)


class HashVerificationTests(TempRepoTest):
    def test_artifact_hash_mismatch_aborts(self) -> None:
        artifact = self.root / "docs/benchmarks/public/bundles/biz-003-bare-window-2026-09-25/comparison.json"
        artifact.write_text(artifact.read_text(encoding="utf-8") + "\n", encoding="utf-8")
        with self.assertRaisesRegex(pagegen.PublishError, "artifact hash mismatch"):
            pagegen.build_page(self.root)

    def test_median_disagreement_aborts_even_when_hash_matches(self) -> None:
        artifact = self.root / "docs/benchmarks/public/bundles/biz-003-bare-window-2026-09-25/comparison.json"
        records = json.loads(artifact.read_text(encoding="utf-8"))
        records[0]["ttw"]["median_ms"] = 500.0
        artifact.write_text(json.dumps(records, indent=2) + "\n", encoding="utf-8")
        self._rewrite_manifest_hashes("biz-003-bare-window-2026-09-25", ("docs/benchmarks/public/bundles/biz-003-bare-window-2026-09-25/comparison.json",))
        with self.assertRaisesRegex(pagegen.PublishError, "disagrees with the samples median"):
            pagegen.build_page(self.root)

    def test_missing_artifact_aborts(self) -> None:
        (self.root / "docs/benchmarks/public/bundles/biz-003-webview-package-2026-09-25/comparison-webview.json").unlink()
        with self.assertRaisesRegex(pagegen.PublishError, "artifact is missing"):
            pagegen.build_page(self.root)

    def test_bundle_id_must_match_directory(self) -> None:
        bundle = self._bundle_path("biz-003-bare-window-2026-09-25", "bundle.json")
        data = json.loads(bundle.read_text(encoding="utf-8"))
        data["bundle_id"] = "renamed-bundle"
        bundle.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        with self.assertRaisesRegex(pagegen.PublishError, "match its directory name"):
            pagegen.build_page(self.root)


class FlagTests(TempRepoTest):
    def test_stale_claims_are_flagged(self) -> None:
        page = pagegen.build_page(self.root, as_of="2027-01-01")
        self.assertEqual(len(page.flagged_claims), 24)
        self.assertTrue(all("STALE (98 d old; threshold 90 d)" in claim.status for claim in page.flagged_claims))
        self.assertIn("STALE (98 d old; threshold 90 d)", page.markdown)

    def test_fail_on_stale_gate(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()):
            code = pagegen.main(["--repo-root", str(self.root), "--as-of", "2027-01-01", "--fail-on-stale"])
        self.assertEqual(code, 2)

    def test_recorded_component_update_invalidates_matching_claims(self) -> None:
        self._write_updates([
            {
                "component": "egui",
                "version": "0.34.0",
                "effective": "2026-10-01",
                "reason": "comparator dependency refresh",
            }
        ])
        page = pagegen.build_page(self.root)
        egui_claims = [claim for claim in page.claims if claim.framework == "egui"]
        native_claims = [claim for claim in page.claims if claim.framework == "native-gui"]
        self.assertTrue(egui_claims)
        self.assertTrue(native_claims)
        self.assertTrue(all(any("INVALIDATED: egui 0.32.3 -> 0.34.0" in flag for flag in claim.flags) for claim in egui_claims))
        self.assertTrue(all(not claim.flags for claim in native_claims))
        self.assertIn("INVALIDATED: egui 0.32.3 -> 0.34.0", page.markdown)

    def test_component_source_drift_invalidates_without_aborting(self) -> None:
        source = self.root / "scripts/benchmarks/apps/egui-min/Cargo.toml"
        source.write_text(source.read_text(encoding="utf-8") + "\n# local dependency bump\n", encoding="utf-8")
        page = pagegen.build_page(self.root)
        egui_claims = [claim for claim in page.claims if claim.framework == "egui"]
        self.assertTrue(all(any("component source changed: egui" in flag for flag in claim.flags) for claim in egui_claims))
        self.assertIn("Component-source drift:", page.markdown)


class DeterminismAndCheckTests(TempRepoTest):
    def test_render_is_deterministic(self) -> None:
        first = pagegen.build_page(self.root)
        second = pagegen.build_page(self.root)
        self.assertEqual(first.markdown, second.markdown)
        self.assertEqual(first.html, second.html)
        self.assertEqual(first.checksums, second.checksums)

    def test_write_then_check_passes_and_tamper_is_detected(self) -> None:
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(pagegen.main(["--repo-root", str(self.root)]), 0)
            self.assertEqual(pagegen.main(["--repo-root", str(self.root), "--check"]), 0)
        markdown = self.root / PUBLIC / "benchmarks.md"
        markdown.write_text(markdown.read_text(encoding="utf-8") + "\nstale edit\n", encoding="utf-8")
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(pagegen.main(["--repo-root", str(self.root), "--check"]), 2)

    def test_checked_in_checksums_match_outputs(self) -> None:
        page = pagegen.build_page(REAL_ROOT)
        self.assertEqual(page.checksums, (REAL_ROOT / PUBLIC / "SHA256SUMS").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
