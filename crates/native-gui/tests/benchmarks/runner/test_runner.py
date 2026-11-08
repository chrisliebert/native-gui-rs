from __future__ import annotations

import json
import os
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock


ROOT = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "scripts/benchmarks/runner"))
import runner  # noqa: E402

linux_process_test = unittest.skipUnless(
    (sys.platform.startswith("linux") and Path("/proc/self/stat").is_file()) or sys.platform == "win32",
    "requires the runner's validated Linux /proc or Windows Job Object process instrumentation",
)


def provenance() -> dict:
    return {
        "repo_commit": "a" * 40,
        "tree_state": "clean",
        "tree_sha256": "0" * 64,
        "adapter_source_sha256": "1" * 64,
        "dependency_lock_sha256": "2" * 64,
        "toolchain": "fixture-only",
        "build_flags": [],
        "jobs": 1,
        "framework_version": "fixture-only",
        "backend_version": "fixture-only",
        "renderer_version": "fixture-only",
        "host": {
            "cpu": "fixture-only",
            "gpu": {"status": "unavailable", "reason": "synthetic test"},
            "ram_bytes": 1024,
            "architecture": "x86_64",
            "os": "Linux fixture",
            "kernel": "fixture-only",
            "driver": {"status": "unavailable", "reason": "synthetic test"},
            "power_profile": {"status": "unavailable", "reason": "synthetic test"},
            "display_refresh_hz": {"status": "unavailable", "reason": "synthetic test"},
            "display_scale": {"status": "unavailable", "reason": "synthetic test"},
            "font_sha256": "3" * 64,
        },
    }


def manifest(command: list[str]) -> dict:
    mode = "process-cold/warm-filesystem-cache"
    return {
        "task": "W1",
        "framework": "native-gui",
        "backend": "gtk4",
        "renderer": "native-gtk",
        "cache_mode": mode,
        "scenario": {
            "id": "W1/form-fixture",
            "operation": "full-task",
            "scale": "single",
            "profile": "resident",
            "cache_identity": mode,
            "viewport": {"width": 1200, "height": 800},
        },
        "cache_evidence": {
            "mode": mode, "method": "fixture-only", "reason": "synthetic test",
        },
        "block": 0,
        "session": 0,
        "paired_order": runner.paired_order("W1", 0, 0),
        "timeout_s": 0.3,
        "command": command,
        "cwd": str(ROOT),
        "provenance": provenance(),
        "observer": {
            "status": "calibrated",
            "kind": "external-changed-region",
            "calibration_evidence_sha256": "4" * 64,
            "calibration": {
                "status": "calibrated",
                "error_samples_ms": [1.0],
                "observer_cost_ns": 1_000_000,
                "task_duration_ns": 100_000_000,
                "resolution_ns": 1_000_000,
                "claimed_effect_ns": 2_000_000,
            },
        },
        "clock_calibrations": {
            name: {
                "evidence_sha256": "6" * 64, "error_samples_ms": [1.0],
                "offset_ns": 0, "clock_domain": name, "method": "synthetic-fixture",
            }
            for name in ("host", "observer")
        },
    }


def marker_script(*, include_complete: bool = True) -> str:
    events = [
        ("ready", {}),
        ("input", {"source": "supported-ui-api", "count": 1}),
        ("first_action_ack", {"acknowledged": True}),
        ("presentation", {
            "observer_kind": "external-changed-region",
            "evidence_sha256": "5" * 64,
        }),
    ]
    if include_complete:
        events.append(("complete", {
            "expanded_trace_sha256": "7" * 64,
            "dataset_sha256": "8" * 64,
            "oracle_sha256": "9" * 64,
            "counts": {
                "semantic_actions": 1065, "physical_events": 1100,
                "accepted": 1, "applied": 1, "visible": 1, "rejected": 0, "lost": 0,
            },
            "exact_work": True, "oracle_pass": True, "durable_output": True,
        }))
    return (
        "import json,time\n"
        "request=json.loads(input())\n"
        "now=lambda:time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW) if hasattr(time, 'CLOCK_MONOTONIC_RAW') else time.perf_counter_ns()\n"
        f"events={events!r}\n"
        "for name,extra in events:\n"
        " event={'event':name,'timestamp_ns':now(),'clock_domain':'CLOCK_MONOTONIC_RAW',**extra}\n"
        " print(json.dumps(event),flush=True)\n"
    )


class RunnerTests(unittest.TestCase):
    def test_paired_order_is_reproducible_and_task_specific(self) -> None:
        first = runner.paired_order("W1", 7, 1)
        self.assertEqual(first, ["fltk-rs", "slint", "iced", "tauri", "native-gui", "eframe"])
        self.assertEqual(first, runner.paired_order("W1", 7, 1))
        self.assertEqual(set(first), {"native-gui", "eframe", "iced", "slint", "fltk-rs", "tauri"})
        self.assertEqual(
            set(runner.paired_order("W5", 7, 1)),
            {"native-gui", "tauri"},
        )
        self.assertNotEqual(first, runner.paired_order("W1", 7, 0))
        with self.assertRaises(runner.RunnerError):
            runner.paired_order("W1", 30, 0)

    def test_observer_calibration_accepts_exact_limits_and_rejects_excess(self) -> None:
        at_limits = runner.calibrate_observer(
            error_samples_ms=[1.0], observer_cost_ns=1_000_000,
            task_duration_ns=100_000_000, resolution_ns=1_000_000,
            claimed_effect_ns=2_000_000,
        )
        self.assertEqual(at_limits["status"], "calibrated")
        over_limits = runner.calibrate_observer(
            error_samples_ms=[1.0001], observer_cost_ns=1_010_000,
            task_duration_ns=100_000_000, resolution_ns=2_000_000,
            claimed_effect_ns=2_000_000,
        )
        self.assertEqual(over_limits["status"], "invalid")
        self.assertEqual(len(over_limits["reasons"]), 3)

    def test_unsupported_platform_launch_is_explicitly_unsupported(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "unsupported.json"
            with mock.patch.object(runner.subprocess, "Popen") as launch, \
                    mock.patch.object(runner.sys, "platform", "darwin"):
                raw = runner.run_manifest(
                    manifest([sys.executable, "-c", "pass"]), output, synthetic=True,
                )
            launch.assert_not_called()
            self.assertEqual(raw["status"], "unsupported")
            self.assertFalse(raw["complete"])
            self.assertIn(
                "this runner currently has no validated non-Linux OS instrumentation",
                raw["reasons"],
            )
            self.assertEqual(json.loads(output.read_text()), raw)

    @linux_process_test
    def test_fixture_launch_protocol_records_markers_but_stays_unscored(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "fixture.json"
            config = manifest([sys.executable, "-c", marker_script()])
            raw = runner.run_manifest(config, output, synthetic=True)
            self.assertEqual(raw["status"], "invalid")
            self.assertFalse(raw["complete"])
            self.assertEqual(
                [len(raw["markers"][name]) for name in
                 ("ready", "input", "ack", "presentation", "complete")],
                [1, 1, 1, 1, 1],
            )
            self.assertTrue(any("attribution" in reason for reason in raw["reasons"]))
            self.assertEqual(json.loads(output.read_text()), raw)

    @linux_process_test
    def test_timeout_records_failure_and_cleans_owned_process_tree(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            pid_file = Path(directory) / "child.pid"
            command = [
                sys.executable, "-c",
                "import subprocess,sys,time; "
                "p=subprocess.Popen([sys.executable,'-c','import time;time.sleep(30)']); "
                f"open({str(pid_file)!r},'w').write(str(p.pid)); time.sleep(30)",
            ]
            config = manifest(command)
            config["timeout_s"] = 0.15
            raw = runner.run_manifest(config, Path(directory) / "timeout.json", synthetic=True)
            self.assertEqual(raw["status"], "failed")
            self.assertTrue(raw["process"]["timed_out"])
            self.assertTrue(raw["process"]["cleanup_verified"])
            child_pid = int(pid_file.read_text())
            deadline = time.monotonic() + 2
            while Path(f"/proc/{child_pid}").exists() and time.monotonic() < deadline:
                time.sleep(0.02)
            child = runner.read_proc_identity(child_pid)
            self.assertTrue(child is None or child.state == "Z")

    @linux_process_test
    def test_early_exit_is_failed_and_not_complete(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            raw = runner.run_manifest(
                manifest([sys.executable, "-c", "pass"]),
                Path(directory) / "early.json",
                synthetic=True,
            )
            self.assertEqual(raw["status"], "failed")
            self.assertFalse(raw["complete"])
            self.assertTrue(any("before its completion marker" in reason
                                for reason in raw["reasons"]))

    @linux_process_test
    def test_cleanup_signal_failure_is_reported(self) -> None:
        process = subprocess.Popen(
            [sys.executable, "-c", "import time;time.sleep(30)"],
            start_new_session=True,
        )
        try:
            identity = runner.read_proc_identity(process.pid)
            self.assertIsNotNone(identity)
            killpg_kwargs = {"create": True} if not hasattr(runner.os, "killpg") else {}
            with mock.patch.object(runner.os, "killpg", side_effect=PermissionError("denied"), **killpg_kwargs), \
                    mock.patch.object(runner.os, "kill", side_effect=PermissionError("denied")):
                ok, errors = runner.terminate_owned(
                    process, identity.start_ticks, {process.pid: identity.start_ticks},
                    grace_s=0,
                )
            self.assertFalse(ok)
            self.assertTrue(errors)
        finally:
            try:
                if hasattr(os, "killpg"):
                    os.killpg(process.pid, signal.SIGKILL)
                else:
                    process.kill()
            except (ProcessLookupError, OSError):
                pass
            process.wait(timeout=2)

    @unittest.skipUnless(sys.platform == "win32", "Windows Job Object attribution test")
    def test_win32_job_object_attribution_lifecycle(self) -> None:
        import ctypes
        h_job = runner.create_job_object()
        self.assertIsNotNone(h_job)
        try:
            proc = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(0.5)"])
            assigned = runner.assign_process_to_job(h_job, int(proc._handle))
            self.assertTrue(assigned)
            sample = runner.sample_job_object(h_job, proc.pid)
            self.assertIn(proc.pid, sample["pids"])
            self.assertGreaterEqual(sample["memory_peak_bytes"], 0)
            self.assertGreaterEqual(sample["cpu_usage_usec"], 0)
            proc.wait(timeout=2)
        finally:
            runner.terminate_job_object(h_job, 0)
            ctypes.windll.kernel32.CloseHandle(h_job)

    def test_incomplete_tauri_process_and_service_attribution_is_rejected(self) -> None:
        evidence = {
            "status": "complete",
            "provider": "linux-cgroup-v2",
            "inventory_complete": False,
            "unattributed_services": ["WebKitNetworkProcess"],
            "processes": [{"pid": 10, "start_ticks": 20, "role": "app"}],
            "cgroup_pids": [10],
            "service_registrations": [],
        }
        reasons = runner.validate_attribution(
            evidence, "tauri", ["webview", "renderer", "utility"],
        )
        self.assertTrue(any("inventory is incomplete" in reason for reason in reasons))
        self.assertTrue(any("unattributed" in reason for reason in reasons))
        self.assertTrue(any("role inventory" in reason for reason in reasons))

    def test_raw_schema_provenance_and_incomplete_artifact_rejection(self) -> None:
        raw = runner._new_raw(manifest(["fixture"]), synthetic=True)
        raw["status"] = "invalid"
        raw["complete"] = True
        raw["reasons"] = []
        raw["provenance"]["tree_sha256"] = "not-a-hash"
        raw["unexpected"] = True
        reasons = runner.validate_raw(raw)
        self.assertTrue(any("non-measured result cannot be complete" in reason
                            for reason in reasons))
        self.assertTrue(any("tree_sha256" in reason for reason in reasons))
        self.assertTrue(any("unknown keys" in reason for reason in reasons))

    def test_raw_artifact_is_immutable_and_published_atomically(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "raw.json"
            runner.write_immutable(path, {"complete": False, "status": "invalid"})
            self.assertEqual(path.stat().st_mode & 0o777, 0o444)
            with self.assertRaises(runner.RunnerError):
                runner.write_immutable(path, {"complete": True, "status": "measured"})
            self.assertEqual(
                json.loads(path.read_text()),
                {"complete": False, "status": "invalid"},
            )
            self.assertEqual(list(Path(directory).glob("*.pending")), [])

    def test_w1_trace_generation_and_oracle_fingerprint(self) -> None:
        from scripts.benchmarks.adapters.common import (
            W1_TRACE_FINGERPRINT,
            W1_TOTAL_RECORDS,
            generate_w1_trace,
            w1_oracle_final,
        )
        trace, raw_bytes, fp, digest = generate_w1_trace()
        self.assertEqual(len(trace), W1_TOTAL_RECORDS)
        self.assertEqual(fp, W1_TRACE_FINGERPRINT)
        self.assertEqual(fp, "742fc84974d9cfeb")
        self.assertEqual(len(digest), 64)
        oracle = w1_oracle_final()
        self.assertEqual(len(oracle), 10)
        self.assertEqual(oracle[0], ["final0", True, 0, "A"])
        self.assertEqual(oracle[9], ["final9", True, 9, "A"])

    def test_w1_validation_state_machine(self) -> None:
        from scripts.benchmarks.adapters.common import FormState
        state = FormState()
        self.assertTrue(state.is_save_enabled())
        # Apply invalid text edit
        state.apply_action(["text", 0, "   "])
        self.assertFalse(state.is_save_enabled())
        self.assertEqual(state.errors().get(0), "required")
        # Repair text
        state.apply_action(["text", 0, "final0"])
        self.assertTrue(state.is_save_enabled())
        # Apply out-of-range integer
        state.apply_action(["integer", 2, -1])
        self.assertFalse(state.is_save_enabled())
        self.assertEqual(state.errors().get(2), "range")
        # Repair integer
        state.apply_action(["integer", 2, 0])
        self.assertTrue(state.is_save_enabled())

    def test_form_adapter_execution_for_all_frameworks(self) -> None:
        from scripts.benchmarks.adapters.form_adapter import FormTaskAdapter
        for fw in ["native-gui", "egui", "eframe", "iced", "slint", "fltk-rs"]:
            with tempfile.TemporaryDirectory() as tmpdir:
                adapter = FormTaskAdapter(fw, output_dir=Path(tmpdir))
                result = adapter.run({"run_id": f"test-{fw}", "task": "W1", "framework": fw, "synthetic": True})
                self.assertTrue(result["oracle_pass"])
                self.assertTrue(result["durable_output"])
                self.assertTrue(result["exact_work"])
                self.assertEqual(result["counts"]["semantic_actions"], 1065)

    @linux_process_test
    def test_runner_executes_form_adapter_subprocess(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "form_run.json"
            command = [
                sys.executable, "-m",
                "scripts.benchmarks.adapters.form_adapter",
                "--framework", "native-gui",
                "--output-dir", directory,
            ]
            config = manifest(command)
            config["timeout_s"] = 10.0
            raw = runner.run_manifest(config, output, synthetic=True)
            self.assertEqual(raw["status"], "invalid")
            self.assertEqual(len(raw["markers"]["ready"]), 1)
            self.assertEqual(len(raw["markers"]["input"]), 1)
            self.assertEqual(len(raw["markers"]["ack"]), 1)
            self.assertEqual(len(raw["markers"]["presentation"]), 0)
            self.assertEqual(len(raw["markers"]["complete"]), 1)
            self.assertIsNotNone(raw["workload_evidence"])
            self.assertEqual(raw["workload_evidence"]["counts"]["semantic_actions"], 1065)
            self.assertTrue(raw["workload_evidence"]["oracle_pass"])
            self.assertTrue(raw["workload_evidence"]["durable_output"])


    def test_w2_cell_generation_and_mix_formula(self) -> None:
        from scripts.benchmarks.adapters.common import mix_64, w2_cell, w2_jump_top
        # Check numerical cells against frozen contract oracles-v1.json
        expected_cells = [(0, 0, 770), (1, 0, 239), (7, 3, 1), (999999, 31, 57)]
        for r, c, expected in expected_cells:
            self.assertEqual(w2_cell(r, c), expected)
        # Small sort test against frozen oracle [0, 2, 3, 5, 1, 4, 6, 9, 11, 13, 7, 10, 12, 8]
        small = list(range(14))
        small.sort(key=lambda r: ((r // 7) % 100, -(mix_64(770, r, 0) % 1000), r))
        self.assertEqual(small, [0, 2, 3, 5, 1, 4, 6, 9, 11, 13, 7, 10, 12, 8])
        # Jump top index bounds
        self.assertEqual(w2_jump_top(0, 1000), 0)
        self.assertEqual(w2_jump_top(1, 1000), 480)
        self.assertEqual(w2_jump_top(2, 1000), 960)

    def test_w2_trace_generation_and_oracle(self) -> None:
        from scripts.benchmarks.adapters.common import generate_w2_trace, w2_oracle
        trace, raw_bytes, fp, digest = generate_w2_trace(10000, 8)
        self.assertEqual(len(trace), 2104)
        self.assertEqual(len(digest), 64)
        oracle = w2_oracle(10000, 8)
        self.assertEqual(oracle["match_count"], 1000)
        self.assertEqual(len(oracle["ordered_ids"]), 1000)
        self.assertEqual(len(oracle["export_digest"]), 64)
        self.assertEqual(oracle["export_visible"], "Exported 1000")

    def test_table_adapter_execution_for_all_frameworks(self) -> None:
        from scripts.benchmarks.adapters.table_adapter import TableTaskAdapter
        for fw in ["native-gui", "egui", "eframe", "iced", "slint", "fltk-rs", "tauri"]:
            with tempfile.TemporaryDirectory() as tmpdir:
                adapter = TableTaskAdapter(fw, rows=10000, columns=8, output_dir=Path(tmpdir))
                result = adapter.run({"run_id": f"test-table-{fw}", "task": "W2", "framework": fw, "synthetic": True})
                self.assertTrue(result["oracle_pass"])
                self.assertTrue(result["durable_output"])
                self.assertTrue(result["exact_work"])
                self.assertEqual(result["counts"]["semantic_actions"], 2104)

    @linux_process_test
    def test_runner_executes_table_adapter_subprocess(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "table_run.json"
            command = [
                sys.executable, "-m",
                "scripts.benchmarks.adapters.table_adapter",
                "--framework", "native-gui",
                "--rows", "10000",
                "--columns", "8",
                "--output-dir", directory,
            ]
            cfg = manifest(command)
            cfg["task"] = "W2"
            cfg["scenario"]["id"] = "W2/10000x8"
            cfg["timeout_s"] = 10.0
            raw = runner.run_manifest(cfg, output, synthetic=True)
            self.assertEqual(raw["status"], "invalid")
            self.assertEqual(len(raw["markers"]["ready"]), 1)
            self.assertEqual(len(raw["markers"]["input"]), 1)
            self.assertEqual(len(raw["markers"]["ack"]), 1)
            self.assertEqual(len(raw["markers"]["presentation"]), 0)
            self.assertEqual(len(raw["markers"]["complete"]), 1)
            self.assertIsNotNone(raw["workload_evidence"])
            self.assertEqual(raw["workload_evidence"]["counts"]["semantic_actions"], 2104)
            self.assertTrue(raw["workload_evidence"]["oracle_pass"])
            self.assertTrue(raw["workload_evidence"]["durable_output"])

    def test_w3_log_generation_and_oracle(self) -> None:
        from scripts.benchmarks.adapters.common import w3_log_line, w3_oracle, generate_w3_trace
        self.assertEqual(w3_log_line(0), "0:ERROR:seed771\n")
        self.assertEqual(w3_log_line(1), "1:INFO:seed771\n")
        self.assertEqual(w3_log_line(100), "100:ERROR:seed771\n")
        oracle_100k = w3_oracle(100000)
        self.assertEqual(oracle_100k["final_count"], 160000)
        self.assertEqual(oracle_100k["error_count"], 1600)
        oracle_1m = w3_oracle(1000000)
        self.assertEqual(oracle_1m["final_count"], 1060000)
        self.assertEqual(oracle_1m["error_count"], 10600)
        trace, raw_bytes, fp, digest = generate_w3_trace("loaded-probe", 100000)
        self.assertEqual(len(trace), 240)

    def test_log_adapter_execution_for_all_frameworks(self) -> None:
        from scripts.benchmarks.adapters.log_adapter import LogTaskAdapter
        for fw in ["native-gui", "egui", "eframe", "iced", "slint", "fltk-rs", "tauri"]:
            with tempfile.TemporaryDirectory() as tmpdir:
                adapter = LogTaskAdapter(fw, initial_lines=100000, output_dir=Path(tmpdir))
                result = adapter.run({"run_id": f"test-log-{fw}", "task": "W3", "framework": fw, "synthetic": True})
                self.assertTrue(result["oracle_pass"])
                self.assertTrue(result["durable_output"])
                self.assertTrue(result["exact_work"])
                self.assertEqual(result["counts"]["accepted"], result["counts"]["applied"])
                self.assertEqual(result["counts"]["rejected"], 0)
                self.assertEqual(result["counts"]["lost"], 0)

    @linux_process_test
    def test_runner_executes_log_adapter_subprocess(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "log_run.json"
            command = [
                sys.executable, "-m",
                "scripts.benchmarks.adapters.log_adapter",
                "--framework", "native-gui",
                "--initial-lines", "100000",
                "--output-dir", directory,
            ]
            cfg = manifest(command)
            cfg["task"] = "W3"
            cfg["scenario"]["id"] = "W3/100000"
            cfg["timeout_s"] = 10.0
            raw = runner.run_manifest(cfg, output, synthetic=True)
            self.assertEqual(raw["status"], "invalid")
            self.assertEqual(len(raw["markers"]["ready"]), 1)
            self.assertEqual(len(raw["markers"]["input"]), 1)
            self.assertEqual(len(raw["markers"]["ack"]), 1)
            self.assertEqual(len(raw["markers"]["presentation"]), 0)
            self.assertEqual(len(raw["markers"]["complete"]), 1)
            self.assertIsNotNone(raw["workload_evidence"])
            self.assertTrue(raw["workload_evidence"]["oracle_pass"])
            self.assertTrue(raw["workload_evidence"]["durable_output"])
            self.assertEqual(
                raw["workload_evidence"]["counts"]["accepted"],
                raw["workload_evidence"]["counts"]["applied"],
            )


class RustFormCoreTests(unittest.TestCase):
    def test_every_frozen_checkpoint_matches_the_independent_python_oracle(self) -> None:
        from dataclasses import asdict
        from scripts.benchmarks.adapters.common import (
            FormState, generate_w1_trace, w1_oracle_final,
        )

        target = ROOT / "target/benchmark-task-core-tests"
        result = subprocess.run(
            [
                "cargo", "build", "--offline", "--manifest-path",
                str(ROOT / "scripts/benchmarks/task-core/Cargo.toml"),
                "--target-dir", str(target),
            ],
            capture_output=True, text=True,
            env=dict(os.environ, CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="4"),
            timeout=120,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        binary = target / "debug/benchmark-task-core"
        if sys.platform == "win32":
            binary = binary.with_suffix(".exe")
        trace, encoded, fingerprint, _ = generate_w1_trace()
        result = subprocess.run(
            [str(binary)], input=encoded, capture_output=True, timeout=20,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        snapshots = [json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual(len(snapshots), 1065)
        self.assertEqual(fingerprint, "742fc84974d9cfeb")
        state = FormState()
        for index, (action, actual) in enumerate(zip(trace, snapshots, strict=True)):
            state.apply_action(action)
            expected = {
                "groups": [asdict(group) for group in state.groups],
                "errors": {str(key): value for key, value in state.errors().items()},
                "focus_id": state.focus_id,
                "window_size": list(state.window_size),
                "saved_state": state.saved_state,
                "save_visible": state.save_visible,
                "save_enabled": state.is_save_enabled(),
            }
            self.assertEqual(actual, expected, f"checkpoint {index}: {action}")
        final_bytes = json.dumps(
            snapshots[-1]["saved_state"], separators=(",", ":")
        ).encode() + b"\n"
        self.assertEqual(
            final_bytes,
            json.dumps(w1_oracle_final(), separators=(",", ":")).encode() + b"\n",
        )
        for record in (b'["toggle",0]\n', b'["integer",2,1.5]\n', b'not-json\n'):
            result = subprocess.run(
                [str(binary)], input=record, capture_output=True, timeout=10,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(result.stdout, b"")
            self.assertTrue(result.stderr.strip())


class SyntheticAdapterAdmissionTests(unittest.TestCase):
    def test_standalone_form_entrypoints_refuse_native_admission(self) -> None:
        frameworks = ("native-gui", "egui", "iced", "slint", "fltk")
        with tempfile.TemporaryDirectory() as directory:
            fixture = Path(directory)
            manifest_text = (
                '[package]\nname = "benchmark-admission-tests"\nversion = "0.0.0"\n'
                'edition = "2021"\n[workspace]\n[dependencies]\nserde_json = "=1.0.151"\n'
            )
            for framework in frameworks:
                source = ROOT / f"scripts/benchmarks/apps/{framework}-form/src/main.rs"
                manifest_text += (
                    f'\n[[bin]]\nname = "{framework}-form"\n'
                    f'path = {json.dumps(str(source))}\n'
                )
            (fixture / "Cargo.toml").write_text(manifest_text, encoding="utf-8")
            target = ROOT / "target/benchmark-admission-tests"
            env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_BUILD_JOBS="4")
            command = [
                "cargo", "--offline", "--manifest-path", str(fixture / "Cargo.toml"),
                "--target-dir", str(target),
            ]
            for operation in ("test", "build"):
                result = subprocess.run(
                    [command[0], operation, *command[1:]],
                    capture_output=True, text=True, env=env, timeout=120,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
            for framework in frameworks:
                binary = target / "debug" / f"{framework}-form"
                if sys.platform == "win32":
                    binary = binary.with_suffix(".exe")
                for request in ('{}', '{"synthetic":false}', 'not-json', ''):
                    with self.subTest(framework=framework, request=request):
                        result = subprocess.run(
                            [str(binary)], input=request, capture_output=True,
                            text=True, timeout=10,
                        )
                        self.assertNotEqual(result.returncode, 0)
                        self.assertEqual(result.stdout, "")
                        self.assertTrue(result.stderr.strip())
                result = subprocess.run(
                    [str(binary)], input='{"synthetic":true}', capture_output=True,
                    text=True, timeout=10,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                markers = [json.loads(line) for line in result.stdout.splitlines()]
                presentation = next(m for m in markers if m["event"] == "presentation")
                self.assertEqual(presentation["observer_kind"], "synthetic-fixture")

    def test_fixture_adapters_refuse_native_requests_before_output(self) -> None:
        from contextlib import redirect_stdout
        from io import StringIO
        from scripts.benchmarks.adapters.form_adapter import FormTaskAdapter
        from scripts.benchmarks.adapters.table_adapter import TableTaskAdapter
        from scripts.benchmarks.adapters.log_adapter import LogTaskAdapter

        for adapter_type in (FormTaskAdapter, TableTaskAdapter, LogTaskAdapter):
            for flag in (None, False, "true", 1):
                with self.subTest(adapter=adapter_type.__name__, synthetic=flag):
                    with tempfile.TemporaryDirectory() as directory:
                        output = StringIO()
                        adapter = adapter_type("native-gui", output_dir=Path(directory))
                        with redirect_stdout(output), self.assertRaisesRegex(
                            ValueError, "synthetic"
                        ):
                            adapter.run({"synthetic": flag})
                        self.assertEqual(output.getvalue(), "")
                        self.assertEqual(list(Path(directory).iterdir()), [])

    def test_cli_rejects_native_and_malformed_requests_without_markers(self) -> None:
        for module in ("form_adapter", "table_adapter", "log_adapter"):
            for request in ('{"synthetic":false}', 'not-json', '[]', ''):
                with self.subTest(module=module, request=request):
                    result = subprocess.run(
                        [sys.executable, "-m", f"scripts.benchmarks.adapters.{module}"],
                        input=request,
                        capture_output=True,
                        text=True,
                        cwd=ROOT,
                        timeout=10,
                    )
                    self.assertNotEqual(result.returncode, 0)
                    self.assertEqual(result.stdout, "")
                    self.assertTrue(result.stderr.strip())

    def test_fixture_cli_opt_in_and_conflicting_request(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            command = [
                sys.executable, "-m", "scripts.benchmarks.adapters.form_adapter",
                "--synthetic", "--output-dir", directory,
            ]
            result = subprocess.run(
                command, input="", capture_output=True, text=True, cwd=ROOT, timeout=10,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue(result.stdout.strip())
            result = subprocess.run(
                command, input='{"synthetic":false}', capture_output=True,
                text=True, cwd=ROOT, timeout=10,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(result.stdout, "")
            self.assertIn("conflicts", result.stderr)

    def test_synthetic_markers_never_claim_external_presentation(self) -> None:
        from contextlib import redirect_stdout
        from io import StringIO
        from scripts.benchmarks.adapters.form_adapter import FormTaskAdapter

        with tempfile.TemporaryDirectory() as directory:
            output = StringIO()
            with redirect_stdout(output):
                FormTaskAdapter("native-gui", output_dir=Path(directory)).run(
                    {"synthetic": True, "observer_kind": "external-changed-region"}
                )
            markers = [json.loads(line) for line in output.getvalue().splitlines()]
            presentation = next(m for m in markers if m["event"] == "presentation")
            self.assertEqual(presentation["observer_kind"], "synthetic-fixture")
            self.assertNotIn(presentation["observer_kind"], runner.PRESENTATION_SOURCES)
            group, error = runner._marker_valid(presentation)
            self.assertIsNone(group)
            self.assertIn("not compositor", error)


class ProcessTreeAttributionTests(unittest.TestCase):
    def test_sample_process_tree_measures_current_process(self) -> None:
        my_pid = os.getpid()
        sample = runner.sample_process_tree(my_pid)
        self.assertIn(my_pid, sample["pids"])
        self.assertGreater(sample["memory_current_bytes"], 0)
        self.assertTrue(sample["processes"])
        self.assertTrue(any(p["pid"] == my_pid for p in sample["processes"]))
        self.assertGreaterEqual(sample["cpu_usage_usec"], 0)

    def test_sample_process_tree_multi_process_attribution(self) -> None:
        process = subprocess.Popen(
            [sys.executable, "-c", "import time; time.sleep(5)"]
        )
        try:
            sample = runner.sample_process_tree(process.pid)
            self.assertIn(process.pid, sample["pids"])
            self.assertGreater(sample["memory_current_bytes"], 0)
        finally:
            process.terminate()
            process.wait()

    def test_owned_identities_transitive_closure(self) -> None:
        synthetic_table = {
            100: runner.ProcIdentity(pid=100, state="R", ppid=1, pgrp=100, start_ticks=1000),
            101: runner.ProcIdentity(pid=101, state="R", ppid=100, pgrp=100, start_ticks=1010),
            102: runner.ProcIdentity(pid=102, state="R", ppid=101, pgrp=100, start_ticks=1020),
            200: runner.ProcIdentity(pid=200, state="R", ppid=1, pgrp=200, start_ticks=2000),
        }
        owned = runner.owned_identities(100, synthetic_table)
        pids = [p.pid for p in owned]
        self.assertEqual(pids, [100, 101, 102])
        self.assertNotIn(200, pids)


if __name__ == "__main__":
    unittest.main()
