#!/usr/bin/env python3
"""Linux-first, fail-closed execution and provenance support for BENCH-001."""

from __future__ import annotations

import argparse
from collections import deque
import hashlib
import json
import os
import queue
import re
import signal
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Iterable


ROOT = Path(__file__).resolve().parents[3]
CONTRACT_MD = ROOT / "docs/prds/competitive-task-benchmarks/contract-v1.md"
CONTRACT_JSON = ROOT / "docs/prds/competitive-task-benchmarks/contract-v1.json"
RUNNER_SCHEMA = "native-gui-bench-runner/1.0.0"
CLOCK_DOMAIN = "CLOCK_MONOTONIC_RAW"
CACHE_MODES = {
    "process-cold/warm-filesystem-cache",
    "dedicated-host-cold-cache",
    "offscreen-diagnostic",
}
PRESENTATION_SOURCES = {"compositor-confirmed", "external-changed-region"}
SHA256 = re.compile(r"^[0-9a-f]{64}$")
SERVICE_EVENT = "service_started"

TASK_SUFFIXES: dict[str, str] = {
    "W1": "form",
    "W2": "table",
    "W2-L": "table",
    "W3": "log",
    "W4": "canvas",
    "W5": "delivery",
    "W6": "lifecycle",
}

SUFFIX_TO_TASK: dict[str, str] = {
    "form": "W1",
    "table": "W2",
    "log": "W3",
    "canvas": "W4",
    "delivery": "W5",
    "lifecycle": "W6",
    "min": "W5",
}


class DiscoveredAdapters(dict):
    """Container for discovered native benchmark adapters.

    Maps adapter names (e.g. 'native-gui-table') to executable Paths.
    Supports tuple indexing by (task, framework) or (framework, task),
    as well as .find(framework, task).
    """

    def register(
        self,
        name: str,
        path: Path,
        task: str | None = None,
        framework: str | None = None,
    ) -> None:
        resolved = Path(path).resolve()
        self[name] = resolved
        if task and framework:
            canonical_fw = "egui" if framework == "eframe" else framework
            self[(task, framework)] = resolved
            self[(framework, task)] = resolved
            self[(task, canonical_fw)] = resolved
            self[(canonical_fw, task)] = resolved

    def find(self, framework: str, task: str) -> Path | None:
        canonical_fw = "egui" if framework == "eframe" else framework
        norm_task = "W2" if task == "W2-L" else task
        sfx = TASK_SUFFIXES.get(norm_task, task.lower())
        return (
            self.get((norm_task, framework))
            or self.get((framework, norm_task))
            or self.get((norm_task, canonical_fw))
            or self.get((canonical_fw, norm_task))
            or self.get(f"{framework}-{sfx}")
            or self.get(f"{canonical_fw}-{sfx}")
        )

    def get_binary(self, framework: str, task: str) -> Path | None:
        return self.find(framework, task)


def discover_adapters(
    apps_dir: Path | str | None = None,
    task: str | None = None,
    framework: str | None = None,
) -> DiscoveredAdapters:
    """Discover native benchmark adapter binaries in scripts/benchmarks/apps/.

    Searches for compiled binaries for tasks (W1/form, W2/table, W3/log, etc.)
    across supported frameworks (native-gui, egui, slint, iced, fltk, tauri, etc.).
    """
    if apps_dir is None:
        apps_path = ROOT / "scripts" / "benchmarks" / "apps"
    else:
        apps_path = Path(apps_dir)

    adapters = DiscoveredAdapters()
    if not apps_path.exists():
        return adapters

    canonical_framework = "egui" if framework == "eframe" else framework
    target_frameworks: set[str] | None = None
    if framework:
        target_frameworks = {framework, canonical_framework}

    target_suffixes: set[str] | None = None
    if task:
        norm_task = "W2" if task == "W2-L" else task
        sfx = TASK_SUFFIXES.get(norm_task, task.lower())
        target_suffixes = {sfx}
        if norm_task == "W2":
            target_suffixes.add("table")
        elif norm_task == "W3":
            target_suffixes.add("log")
        elif norm_task == "W1":
            target_suffixes.add("form")
        elif norm_task == "W4":
            target_suffixes.add("canvas")
        elif norm_task == "W5":
            target_suffixes.add("delivery")
            target_suffixes.add("min")
        elif norm_task == "W6":
            target_suffixes.add("lifecycle")
            target_suffixes.add("min")

    candidate_names: set[str] = set()

    # 1. Existing subdirectories in apps_dir
    if apps_path.is_dir():
        for entry in apps_path.iterdir():
            if entry.is_dir() and not entry.name.startswith("."):
                candidate_names.add(entry.name)

    # 2. Known framework and workload combinations
    known_frameworks = [
        "native-gui", "egui", "slint", "iced", "fltk", "fltk-rs", "tauri", "electron"
    ]
    known_suffixes = ["form", "table", "log", "canvas", "delivery", "lifecycle", "min"]
    for fw in known_frameworks:
        for sfx in known_suffixes:
            candidate_names.add(f"{fw}-{sfx}")

    for name in sorted(candidate_names):
        inferred_fw: str | None = None
        inferred_sfx: str | None = None
        for sfx in ("form", "table", "log", "canvas", "delivery", "lifecycle", "min"):
            if name.endswith(f"-{sfx}"):
                inferred_sfx = sfx
                inferred_fw = name[:-len(sfx)-1]
                break
        if not inferred_fw:
            inferred_fw = name
            inferred_sfx = ""

        if target_frameworks:
            canonical_inf = "egui" if inferred_fw == "eframe" else inferred_fw
            if inferred_fw not in target_frameworks and canonical_inf not in target_frameworks:
                continue

        if target_suffixes:
            if inferred_sfx not in target_suffixes:
                continue

        inferred_task = SUFFIX_TO_TASK.get(inferred_sfx)

        candidate_paths = [
            apps_path / name / "target" / "release" / name,
            apps_path / name / "target" / "release" / f"{name}.exe",
            apps_path / name / "target" / "debug" / name,
            apps_path / name / "target" / "debug" / f"{name}.exe",
            ROOT / "target" / "release" / name,
            ROOT / "target" / "release" / f"{name}.exe",
            ROOT / "target" / "debug" / name,
            ROOT / "target" / "debug" / f"{name}.exe",
            ROOT / "target" / "benchmark-admission-tests" / "release" / name,
            ROOT / "target" / "benchmark-admission-tests" / "release" / f"{name}.exe",
            ROOT / "target" / "benchmark-admission-tests" / "debug" / name,
            ROOT / "target" / "benchmark-admission-tests" / "debug" / f"{name}.exe",
            apps_path / name / name,
            apps_path / name / f"{name}.exe",
        ]

        found_binary: Path | None = None
        for path in candidate_paths:
            if path.is_file() and (os.access(path, os.X_OK) or sys.platform == "win32"):
                found_binary = path.resolve()
                break

        if not found_binary and (apps_path / name / "target").is_dir():
            for p in (apps_path / name / "target").glob(f"**/{name}"):
                if p.is_file() and (os.access(p, os.X_OK) or sys.platform == "win32"):
                    if not p.name.endswith((".d", ".rlib", ".rmeta")):
                        found_binary = p.resolve()
                        break

        if not found_binary:
            which_path = shutil.which(name)
            if which_path:
                found_binary = Path(which_path).resolve()

        if found_binary:
            adapters.register(name, found_binary, task=inferred_task, framework=inferred_fw)

    return adapters


class RunnerError(ValueError):
    pass



def monotonic_raw_ns() -> int:
    if hasattr(time, "CLOCK_MONOTONIC_RAW"):
        return time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW)
    if sys.platform == "win32":
        return time.perf_counter_ns()
    raise RunnerError("CLOCK_MONOTONIC_RAW is unavailable on this host")


def load_contract() -> tuple[dict[str, Any], dict[str, str]]:
    raw_json = CONTRACT_JSON.read_bytes()
    raw_md = CONTRACT_MD.read_bytes()
    try:
        contract = json.loads(raw_json)
    except json.JSONDecodeError as exc:
        raise RunnerError(f"frozen contract JSON is invalid: {exc}") from exc
    if contract.get("contract_id") != "BENCH-001/1.0.0":
        raise RunnerError("unexpected frozen contract identity")
    return contract, {
        "json_sha256": hashlib.sha256(raw_json).hexdigest(),
        "document_sha256": hashlib.sha256(raw_md).hexdigest(),
    }


def mix64(seed: int, row: int, col: int) -> int:
    mask = (1 << 64) - 1
    return ((seed ^ ((row * 6364136223846793005) & mask)) +
            ((col * 1442695040888963407) & mask)) & mask


def paired_order(task: str, block: int, session: int) -> list[str]:
    contract, _ = load_contract()
    if not isinstance(task, str) or task not in contract["workloads"] or task == "W4":
        raise RunnerError(f"task is not a scored BENCH-001 workload: {task}")
    if type(block) is not int or not 0 <= block < contract["sampling"]["blocks"]:
        raise RunnerError("paired block index is outside the frozen 30-block design")
    if type(session) is not int or not 0 <= session < contract["sampling"]["sessions"]:
        raise RunnerError("paired session index is outside the frozen two-session design")
    frameworks = ("native-gui", "tauri") if task in {"W5", "W6"} else contract["frameworks"]
    order = list(frameworks)
    state = mix64(770, block, session) & 0xFFFFFFFF
    for index in range(len(order) - 1, 0, -1):
        state = (1664525 * state + 1013904223) & 0xFFFFFFFF
        other = state % (index + 1)
        order[index], order[other] = order[other], order[index]
    return order


def calibrate_observer(*, error_samples_ms: list[float], observer_cost_ns: int,
                       task_duration_ns: int, resolution_ns: int,
                       claimed_effect_ns: int) -> dict[str, Any]:
    contract, _ = load_contract()
    limits = contract["sampling"]
    reasons: list[str] = []
    if not error_samples_ms or any(
        type(value) not in (int, float) or value < 0 or not _finite(value)
        for value in error_samples_ms
    ):
        reasons.append("observer calibration has no valid clock-error samples")
        max_error_ms = None
    else:
        max_error_ms = max(error_samples_ms)
        if max_error_ms > limits["observer_max_error_ms"]:
            reasons.append("observer clock/observation error exceeds contract limit")
    if type(task_duration_ns) is not int or type(observer_cost_ns) is not int \
            or task_duration_ns <= 0 or observer_cost_ns < 0:
        overhead = None
        reasons.append("observer overhead calibration has invalid durations")
    else:
        overhead = observer_cost_ns / task_duration_ns
        if overhead > limits["observer_max_overhead_fraction"]:
            reasons.append("observer overhead exceeds contract limit")
    if type(resolution_ns) is not int or type(claimed_effect_ns) is not int \
            or resolution_ns <= 0 or claimed_effect_ns <= 0:
        reasons.append("observer resolution or claimed effect is not positive")
    elif resolution_ns >= claimed_effect_ns:
        reasons.append("observer resolution is not finer than the claimed effect")
    return {
        "status": "calibrated" if not reasons else "invalid",
        "max_error_ms": max_error_ms,
        "overhead_fraction": overhead,
        "resolution_ns": resolution_ns,
        "claimed_effect_ns": claimed_effect_ns,
        "reasons": reasons,
    }


def _finite(value: float) -> bool:
    return value == value and value not in (float("inf"), float("-inf"))


def _valid_sha(value: Any) -> bool:
    return isinstance(value, str) and SHA256.fullmatch(value) is not None


def validate_attribution(evidence: dict[str, Any], framework: str,
                         expected_service_roles: Iterable[str] = ()) -> list[str]:
    reasons: list[str] = []
    if not isinstance(expected_service_roles, (list, tuple)) or any(
        not isinstance(role, str) or not role for role in expected_service_roles
    ):
        reasons.append("expected owned service roles must be an explicit string list")
        expected_service_roles = ()
    required = set(expected_service_roles)
    if evidence.get("status") != "complete":
        reasons.append(evidence.get("reason") or "OS process attribution is unavailable")
        return reasons
    provider = evidence.get("provider")
    if provider not in ("linux-cgroup-v2", "win32-job-object"):
        reasons.append("resource attribution requires a dedicated Linux cgroup v2 or Windows Job Object scope")
    scope = evidence.get("scope_path")
    if provider == "linux-cgroup-v2":
        if not isinstance(scope, str) or not Path(scope).is_absolute() \
                or Path(scope).resolve() == Path("/sys/fs/cgroup").resolve() \
                or not Path(scope).resolve().is_relative_to(Path("/sys/fs/cgroup").resolve()):
            reasons.append("resource attribution has no valid dedicated cgroup path")
    elif provider == "win32-job-object":
        if not isinstance(scope, str) or not scope.startswith("win32-job-object://"):
            reasons.append("resource attribution has no valid dedicated Windows Job Object scope")
    if evidence.get("inventory_complete") is not True:
        reasons.append("owned process inventory is incomplete")
    if evidence.get("unattributed_services") != []:
        reasons.append("one or more owned services are unattributed")
    identities = evidence.get("processes")
    if not isinstance(identities, list) or not identities:
        reasons.append("attribution has no process identity inventory")
        identities = []
    identities_seen: set[tuple[int, int]] = set()
    for item in identities:
        if not isinstance(item, dict) or type(item.get("pid")) is not int \
                or type(item.get("start_ticks")) is not int \
                or not isinstance(item.get("role"), str) or not item["role"]:
            reasons.append("attribution contains an incomplete process identity")
            continue
        identities_seen.add((item["pid"], item["start_ticks"]))
    if len(identities_seen) != len(identities):
        reasons.append("attribution contains duplicate or invalid process identities")
    cgroup_pids = evidence.get("cgroup_pids")
    cgroup_identities = {
        (item["pid"], item["start_ticks"]) for item in cgroup_pids
        if isinstance(item, dict) and type(item.get("pid")) is int
        and type(item.get("start_ticks")) is int
    } if isinstance(cgroup_pids, list) else set()
    if not isinstance(cgroup_pids, list) or cgroup_identities != identities_seen \
            or len(cgroup_identities) != len(cgroup_pids):
        if provider == "win32-job-object":
            reasons.append("job object inventory does not exactly match recorded process identities")
        else:
            reasons.append("cgroup inventory does not exactly match recorded process identities")
    if framework == "tauri":
        registrations = evidence.get("service_registrations")
        if not isinstance(registrations, list):
            registrations = []
        registered: set[str] = set()
        for item in registrations:
            if isinstance(item, dict) and isinstance(item.get("role"), str) \
                    and type(item.get("pid")) is int and type(item.get("start_ticks")) is int \
                    and (item["pid"], item["start_ticks"]) in identities_seen:
                registered.add(item["role"])
            else:
                reasons.append("Tauri service registration has no verified process identity")
        if not required or required != registered:
            reasons.append("Tauri webview/service role inventory is incomplete or unexpected")
    elif required:
        reasons.append("service role requirements are only supported for Tauri attribution")
    return reasons


def _required_provenance(provenance: Any, framework: str) -> list[str]:
    reasons: list[str] = []
    fields = (
        "repo_commit", "tree_state", "tree_sha256", "adapter_source_sha256",
        "dependency_lock_sha256", "toolchain", "build_flags", "jobs",
        "framework_version", "backend_version", "renderer_version", "host",
    )
    if not isinstance(provenance, dict):
        return ["provenance object is missing"]
    for field in fields:
        if field not in provenance or provenance[field] in (None, "") \
                or (field != "build_flags" and provenance[field] == []):
            reasons.append(f"provenance is missing {field}")
    for field in ("tree_sha256", "adapter_source_sha256", "dependency_lock_sha256"):
        if field in provenance and not _valid_sha(provenance[field]):
            reasons.append(f"provenance {field} is not a SHA-256 digest")
    if provenance.get("tree_state") not in {"clean", "dirty"}:
        reasons.append("provenance tree_state must be clean or dirty")
    if not isinstance(provenance.get("repo_commit"), str) \
            or not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", provenance["repo_commit"]):
        reasons.append("provenance repo_commit is not a full commit hash")
    if provenance.get("tree_state") == "dirty" and not _valid_sha(provenance.get("tree_sha256")):
        reasons.append("dirty tree requires a content hash")
    host = provenance.get("host")
    host_fields = (
        "cpu", "gpu", "ram_bytes", "architecture", "os", "kernel", "driver",
        "power_profile", "display_refresh_hz", "display_scale", "font_sha256",
    )
    if isinstance(host, dict):
        for field in host_fields:
            value = host.get(field)
            if value in (None, "", []):
                reasons.append(f"host provenance is missing {field}")
            elif isinstance(value, dict) and (
                value.get("status") != "unavailable" or not value.get("reason")
            ):
                reasons.append(f"host {field} unavailable status needs a reason")
        if host.get("font_sha256") and isinstance(host.get("font_sha256"), str) \
                and not _valid_sha(host["font_sha256"]):
            reasons.append("host font_sha256 is not a SHA-256 digest")
        if isinstance(host.get("os"), str) and "linux" not in host["os"].lower():
            reasons.append("this runner only supports Linux host instrumentation")
    else:
        reasons.append("host provenance must be an object")
    if framework == "tauri":
        tauri_fields = (
            "frontend_assets_sha256", "cli_version", "plugins_lock_sha256",
            "package_manager_lock_sha256", "webview_engine", "webview_runtime",
            "official_docs", "license", "frontend_clock_calibration_sha256",
        )
        tauri = provenance.get("tauri")
        if not isinstance(tauri, dict):
            reasons.append("Tauri frontend/runtime provenance is missing")
        else:
            for field in tauri_fields:
                if tauri.get(field) in (None, "", []):
                    reasons.append(f"Tauri provenance is missing {field}")
                elif field.endswith("_sha256") or field.endswith("_lock_sha256"):
                    if not _valid_sha(tauri[field]):
                        reasons.append(f"Tauri provenance {field} is not a SHA-256 digest")
    return reasons


def validate_clock_calibrations(calibrations: Any, framework: str) -> list[str]:
    reasons: list[str] = []
    if not isinstance(calibrations, dict):
        return ["host/observer clock calibration provenance is missing"]
    required = {"host", "observer"}
    if framework == "tauri":
        required.add("frontend")
    for name in sorted(required):
        evidence = calibrations.get(name)
        if not isinstance(evidence, dict):
            reasons.append(f"{name} clock calibration is missing")
            continue
        if not _valid_sha(evidence.get("evidence_sha256")):
            reasons.append(f"{name} clock calibration evidence hash is invalid")
        if type(evidence.get("offset_ns")) is not int \
                or not isinstance(evidence.get("clock_domain"), str) \
                or not isinstance(evidence.get("method"), str) or not evidence["method"]:
            reasons.append(f"{name} clock mapping is incomplete")
        errors = evidence.get("error_samples_ms")
        if not isinstance(errors, list) or not errors \
                or any(type(value) not in (int, float) or value < 0 or not _finite(value)
                       for value in errors):
            reasons.append(f"{name} clock calibration samples are invalid")
        elif max(errors) > 1:
            reasons.append(f"{name} clock calibration error exceeds 1 ms")
    return reasons


def validate_observer(observer: Any) -> list[str]:
    if not isinstance(observer, dict) or observer.get("status") != "calibrated":
        return ["presentation observer is unavailable or uncalibrated"]
    reasons: list[str] = []
    if observer.get("kind") not in PRESENTATION_SOURCES:
        reasons.append("observer kind is not compositor/external changed-region evidence")
    if not _valid_sha(observer.get("calibration_evidence_sha256")):
        reasons.append("observer calibration evidence hash is missing or invalid")
    calibration = observer.get("calibration")
    if not isinstance(calibration, dict):
        return reasons + ["observer calibration evidence is missing"]
    checked = calibrate_observer(
        error_samples_ms=calibration.get("error_samples_ms", []),
        observer_cost_ns=calibration.get("observer_cost_ns", -1),
        task_duration_ns=calibration.get("task_duration_ns", 0),
        resolution_ns=calibration.get("resolution_ns", 0),
        claimed_effect_ns=calibration.get("claimed_effect_ns", 0),
    )
    return reasons + checked["reasons"]


def validate_raw(raw: dict[str, Any]) -> list[str]:
    reasons: list[str] = []
    allowed = {
        "schema", "synthetic", "contract", "run_id", "started_utc", "workload",
        "expected_service_roles", "provenance", "sampling", "cache_evidence",
        "clock_calibrations", "markers", "workload_evidence", "observer",
        "attribution", "process", "samples", "reasons",
        "status", "complete",
    }
    extra = set(raw) - allowed
    if extra:
        reasons.append(f"raw artifact contains unknown keys: {', '.join(sorted(extra))}")
    if raw.get("schema") != RUNNER_SCHEMA:
        reasons.append("unknown runner raw-artifact schema")
    contract, hashes = load_contract()
    try:
        started = datetime.fromisoformat(raw.get("started_utc", ""))
        if started.tzinfo is None or started.utcoffset() != timezone.utc.utcoffset(started):
            raise ValueError
    except (TypeError, ValueError):
        reasons.append("UTC run start timestamp is missing or invalid")
    if raw.get("contract") != {
        "id": contract["contract_id"],
        "json_sha256": hashes["json_sha256"],
        "document_sha256": hashes["document_sha256"],
    }:
        reasons.append("frozen contract identity/hash mismatch")
    workload = raw.get("workload")
    if not isinstance(workload, dict):
        reasons.append("workload identity is missing")
        workload = {}
    task = workload.get("task")
    framework = workload.get("framework")
    if not isinstance(task, str) or task not in contract["workloads"] or task == "W4":
        reasons.append("workload task is not scored by the frozen contract")
    if framework not in contract["frameworks"]:
        reasons.append("framework is outside the frozen contract")
    if not all(isinstance(workload.get(key), str) and workload[key]
               for key in ("backend", "renderer")):
        reasons.append("backend and renderer must be explicit")
    scenario = workload.get("scenario")
    scenario_fields = ("id", "operation", "scale", "profile", "cache_identity")
    if not isinstance(scenario, dict) or any(
        not isinstance(scenario.get(field), str) or not scenario[field]
        for field in scenario_fields
    ):
        reasons.append("scenario identity, scale, profile, operation, and cache identity are required")
    elif not isinstance(scenario.get("viewport"), dict) \
            or any(type(scenario["viewport"].get(field)) is not int
                   or scenario["viewport"][field] <= 0 for field in ("width", "height")):
        reasons.append("scenario viewport dimensions must be explicit positive integers")
    elif raw.get("status") == "measured" and any(
        scenario["viewport"].get(field) != contract["geometry"][field]
        for field in ("width", "height")
    ):
        reasons.append("measured viewport differs from frozen contract geometry")
    if workload.get("cache_mode") not in CACHE_MODES:
        reasons.append("cache mode is missing or not an explicit contract track")
    cache_evidence = raw.get("cache_evidence")
    if not isinstance(cache_evidence, dict) \
            or cache_evidence.get("mode") != workload.get("cache_mode") \
            or not isinstance(cache_evidence.get("method"), str) \
            or not cache_evidence.get("method") \
            or not isinstance(cache_evidence.get("reason"), str) \
            or not cache_evidence.get("reason"):
        reasons.append("cache mode needs explicit method and evidence/reason")
    elif workload.get("cache_mode") == "dedicated-host-cold-cache" \
            and cache_evidence.get("exclusive_host") is not True:
        reasons.append("cold-cache mode requires explicit dedicated-host isolation")
    elif workload.get("cache_mode") == "dedicated-host-cold-cache" \
            and not _valid_sha(cache_evidence.get("isolation_evidence_sha256")):
        reasons.append("cold-cache mode requires hashed host-isolation evidence")
    elif workload.get("cache_mode") == "offscreen-diagnostic" \
            and raw.get("status") == "measured":
        reasons.append("offscreen evidence cannot be admitted as a presentation ranking")
    sampling = raw.get("sampling")
    if not isinstance(sampling, dict) or type(sampling.get("block")) is not int \
            or not isinstance(sampling.get("session"), int) \
            or type(sampling.get("session")) is not int or not isinstance(sampling.get("order"), list):
        reasons.append("seeded paired block/session/order provenance is missing")
    elif isinstance(task, str) and task in contract["workloads"] and task != "W4" \
            and isinstance(framework, str):
        try:
            expected = paired_order(task, sampling["block"], sampling["session"])
        except RunnerError as exc:
            reasons.append(str(exc))
        else:
            if sampling["order"] != expected or framework not in expected:
                reasons.append("paired block order does not match the frozen seeded shuffle")
    reasons.extend(_required_provenance(raw.get("provenance"), framework))
    if raw.get("status") == "measured":
        reasons.extend(validate_clock_calibrations(raw.get("clock_calibrations"), framework))
    markers = raw.get("markers")
    required_markers = ("ready", "input", "ack", "presentation", "complete")
    if not isinstance(markers, dict):
        reasons.append("marker record is missing")
        markers = {}
    for marker in required_markers:
        if not isinstance(markers.get(marker), list) or not markers[marker]:
            if raw.get("status") == "measured":
                reasons.append(f"required {marker} marker is missing")
    if raw.get("synthetic") is True and raw.get("status") == "measured":
        reasons.append("synthetic fixture artifacts cannot be measured results")
    observer = raw.get("observer")
    if not isinstance(observer, dict) or observer.get("status") != "calibrated":
        if raw.get("status") == "measured":
            reasons.append("presentation observer is unavailable or uncalibrated")
    elif raw.get("status") == "measured":
        reasons.extend(validate_observer(observer))
    attribution = raw.get("attribution")
    if isinstance(attribution, dict):
        reasons.extend(validate_attribution(
            attribution, framework if isinstance(framework, str) else "",
            raw.get("expected_service_roles", []),
        ))
    else:
        reasons.append("OS attribution record is missing")
    process = raw.get("process")
    if not isinstance(process, dict):
        reasons.append("owned-process lifecycle record is missing")
        process = {}
    if raw.get("status") == "measured":
        evidence = raw.get("workload_evidence")
        counts = evidence.get("counts") if isinstance(evidence, dict) else None
        if not isinstance(evidence, dict) or any(
            not _valid_sha(evidence.get(key))
            for key in ("expanded_trace_sha256", "dataset_sha256", "oracle_sha256")
        ):
            reasons.append("measured result is missing trace/dataset/oracle hashes")
        if not isinstance(counts, dict) or any(
            type(counts.get(key)) is not int or counts[key] < 0
            for key in ("semantic_actions", "physical_events", "accepted", "applied",
                        "visible", "rejected", "lost")
        ):
            reasons.append("measured result has incomplete workload counts")
        elif counts["semantic_actions"] < 1 or counts["physical_events"] < counts["semantic_actions"] \
                or counts["visible"] < 1 or counts["rejected"] or counts["lost"] \
                or (task in {"W3", "W5", "W2-L"} and counts["accepted"] != counts["applied"]):
            reasons.append("measured workload is incomplete, lossy, or has unequal accepted/applied work")
        elif task == "W1" and counts["semantic_actions"] != 1065:
            reasons.append("W1 semantic action count differs from frozen 1,065-record trace")
        if not isinstance(evidence, dict) or any(
            evidence.get(key) is not True
            for key in ("exact_work", "oracle_pass", "durable_output")
        ):
            reasons.append("measured result does not attest exact, correct, durable work")
        if isinstance(evidence, dict) and markers.get("complete"):
            complete_marker = markers["complete"][0]
            if any(evidence.get(key) != complete_marker.get(key) for key in (
                "expanded_trace_sha256", "dataset_sha256", "oracle_sha256", "counts",
                "exact_work", "oracle_pass", "durable_output",
            )):
                reasons.append("completion marker and workload evidence disagree")
        if raw.get("complete") is not True:
            reasons.append("measured result is not marked complete")
        if raw.get("reasons") != []:
            reasons.append("measured result contains failure reasons")
        permitted_exit = type(process.get("exit_code")) is int and (
            process.get("exit_code") == 0 or (
            process.get("exit_code") == -signal.SIGTERM
            and process.get("completion_marker_seen") is True
            )
        )
        if not permitted_exit or process.get("timed_out") is not False:
            reasons.append("measured process did not exit cleanly")
        if process.get("cleanup_verified") is not True:
            reasons.append("owned-process cleanup was not verified")
        if not isinstance(process.get("command"), list) or not process.get("command") \
                or not isinstance(process.get("cwd"), str) \
                or not Path(process["cwd"]).is_absolute():
            reasons.append("measured process command/working-directory provenance is missing")
        if any(type(process.get(key)) is not int for key in (
            "process_create_lower_ns", "process_create_upper_ns", "process_create_uncertainty_ns",
        )) or process.get("process_create_uncertainty_ns", -1) < 0:
            reasons.append("measured process creation timestamp bounds are missing")
        if any(not (isinstance(marker, dict) and type(marker.get("timestamp_ns")) is int
                    and marker.get("clock_domain") == CLOCK_DOMAIN)
               for key in required_markers for marker in markers.get(key, [])):
            reasons.append("measured result contains an invalid marker clock")
        for key in required_markers:
            for marker in markers.get(key, []):
                if marker.get("source_clock_domain", CLOCK_DOMAIN) != CLOCK_DOMAIN and (
                    not _valid_sha(marker.get("clock_conversion_sha256"))
                    or not isinstance(marker.get("clock_error_ms"), (int, float))
                    or marker["clock_error_ms"] > 1
                ):
                    reasons.append(f"{key} marker clock conversion is missing or exceeds 1 ms")
        if all(markers.get(key) for key in required_markers):
            ready_ns = markers["ready"][0]["timestamp_ns"]
            input_ns = markers["input"][0]["timestamp_ns"]
            ack_ns = markers["ack"][0]["timestamp_ns"]
            presentation_ns = markers["presentation"][0]["timestamp_ns"]
            complete_ns = markers["complete"][0]["timestamp_ns"]
            if not (
                ready_ns <= input_ns <= ack_ns
                and input_ns <= presentation_ns
                and max(ack_ns, presentation_ns) <= complete_ns
            ):
                reasons.append("ready/input/ack/presentation/completion markers are out of order")
    elif raw.get("complete") is True:
        reasons.append("non-measured result cannot be complete")
    if not isinstance(raw.get("status"), str) or raw.get("status") not in contract["statuses"]:
        reasons.append("result status is not in the frozen contract vocabulary")
    if not isinstance(raw.get("reasons"), list):
        reasons.append("result reasons must be an explicit list")
    return list(dict.fromkeys(reasons))


def write_immutable(path: Path, raw: dict[str, Any]) -> None:
    """Publish atomically without replacing an existing artifact."""
    path = path.resolve()
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = (json.dumps(raw, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
               + "\n").encode("utf-8")
    fd, temp_name = tempfile.mkstemp(prefix=f".{path.name}.", suffix=".pending",
                                     dir=path.parent)
    temp = Path(temp_name)
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(payload)
            stream.flush()
            os.fsync(stream.fileno())
            if hasattr(os, "fchmod"):
                os.fchmod(stream.fileno(), 0o444)
        try:
            os.link(temp, path)
            if sys.platform == "win32":
                os.chmod(path, 0o444)
        except FileExistsError as exc:
            raise RunnerError(f"raw artifact already exists and is immutable: {path}") from exc
        if sys.platform != "win32" and os.name != "nt":
            directory_fd = os.open(path.parent, os.O_RDONLY)
            try:
                os.fsync(directory_fd)
            finally:
                os.close(directory_fd)
    finally:
        try:
            if (sys.platform == "win32" or os.name == "nt") and temp.exists():
                os.chmod(temp, 0o666)
            temp.unlink()
        except FileNotFoundError:
            pass
        if (sys.platform == "win32" or os.name == "nt") and path.exists():
            os.chmod(path, 0o444)


@dataclass(frozen=True)
class ProcIdentity:
    pid: int
    state: str
    ppid: int
    pgrp: int
    start_ticks: int


def _read_proc_identity_win32(pid: int) -> ProcIdentity | None:
    try:
        import ctypes
        from ctypes import wintypes
        kernel32 = ctypes.windll.kernel32
        h_proc = kernel32.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
        if not h_proc:
            return None
        try:
            ft_create = wintypes.FILETIME()
            ft_exit = wintypes.FILETIME()
            ft_kernel = wintypes.FILETIME()
            ft_user = wintypes.FILETIME()
            exit_code = wintypes.DWORD()
            if not kernel32.GetExitCodeProcess(h_proc, ctypes.byref(exit_code)):
                return None
            if exit_code.value != 259:  # STILL_ACTIVE = 259
                return ProcIdentity(pid=pid, state="Z", ppid=0, pgrp=0, start_ticks=0)
            start_ticks = 0
            if kernel32.GetProcessTimes(h_proc, ctypes.byref(ft_create), ctypes.byref(ft_exit),
                                        ctypes.byref(ft_kernel), ctypes.byref(ft_user)):
                start_ticks = (ft_create.dwHighDateTime << 32) | ft_create.dwLowDateTime
            return ProcIdentity(pid=pid, state="R", ppid=0, pgrp=0, start_ticks=start_ticks)
        finally:
            kernel32.CloseHandle(h_proc)
    except Exception:
        return None


def _scan_proc_win32() -> dict[int, ProcIdentity]:
    import ctypes
    from ctypes import wintypes

    class PROCESSENTRY32W(ctypes.Structure):
        _fields_ = [
            ("dwSize", wintypes.DWORD),
            ("cntUsage", wintypes.DWORD),
            ("th32ProcessID", wintypes.DWORD),
            ("th32DefaultHeapID", ctypes.c_size_t),
            ("th32ModuleID", wintypes.DWORD),
            ("cntThreads", wintypes.DWORD),
            ("th32ParentProcessID", wintypes.DWORD),
            ("pcPriClassBase", wintypes.LONG),
            ("dwFlags", wintypes.DWORD),
            ("szExeFile", wintypes.WCHAR * 260),
        ]

    kernel32 = ctypes.windll.kernel32
    h_snap = kernel32.CreateToolhelp32Snapshot(0x00000002, 0)  # TH32CS_SNAPPROCESS
    if h_snap == -1 or h_snap == 0xFFFFFFFFFFFFFFFF:
        raise RunnerError("cannot create process snapshot on Windows")
    entry = PROCESSENTRY32W()
    entry.dwSize = ctypes.sizeof(PROCESSENTRY32W)
    result: dict[int, ProcIdentity] = {}
    success = kernel32.Process32FirstW(h_snap, ctypes.byref(entry))
    try:
        while success:
            pid = entry.th32ProcessID
            ppid = entry.th32ParentProcessID
            start_ticks = 0
            h_proc = kernel32.OpenProcess(0x1000, False, pid)
            if h_proc:
                ft_create = wintypes.FILETIME()
                ft_exit = wintypes.FILETIME()
                ft_kernel = wintypes.FILETIME()
                ft_user = wintypes.FILETIME()
                if kernel32.GetProcessTimes(h_proc, ctypes.byref(ft_create), ctypes.byref(ft_exit),
                                            ctypes.byref(ft_kernel), ctypes.byref(ft_user)):
                    start_ticks = (ft_create.dwHighDateTime << 32) | ft_create.dwLowDateTime
                kernel32.CloseHandle(h_proc)
            result[pid] = ProcIdentity(
                pid=pid,
                state="R",
                ppid=ppid,
                pgrp=ppid,
                start_ticks=start_ticks,
            )
            success = kernel32.Process32NextW(h_snap, ctypes.byref(entry))
    finally:
        kernel32.CloseHandle(h_snap)
    return result


def read_proc_identity(pid: int, proc_root: Path = Path("/proc")) -> ProcIdentity | None:
    if sys.platform == "win32" and proc_root == Path("/proc"):
        return _read_proc_identity_win32(pid)
    try:
        data = (proc_root / str(pid) / "stat").read_text()
    except (FileNotFoundError, ProcessLookupError):
        return None
    except OSError as exc:
        raise RunnerError(f"cannot read /proc/{pid}/stat: {exc}") from exc
    close = data.rfind(")")
    if close < 0:
        raise RunnerError(f"malformed /proc/{pid}/stat")
    fields = data[close + 2:].split()
    try:
        return ProcIdentity(
            pid=pid,
            state=fields[0],
            ppid=int(fields[1]),
            pgrp=int(fields[2]),
            start_ticks=int(fields[19]),
        )
    except (IndexError, ValueError) as exc:
        raise RunnerError(f"malformed process identity for pid {pid}") from exc


def scan_proc(proc_root: Path = Path("/proc")) -> dict[int, ProcIdentity]:
    if sys.platform == "win32" and proc_root == Path("/proc"):
        return _scan_proc_win32()
    result: dict[int, ProcIdentity] = {}
    try:
        entries = list(proc_root.iterdir())
    except OSError as exc:
        raise RunnerError(f"cannot enumerate process table: {exc}") from exc
    for entry in entries:
        if not entry.name.isdecimal():
            continue
        identity = read_proc_identity(int(entry.name), proc_root)
        if identity is not None:
            result[identity.pid] = identity
    return result


def sample_process_tree(root_pid: int, process_table: dict[int, ProcIdentity] | None = None) -> dict[str, Any]:
    try:
        now_ns = monotonic_raw_ns()
    except RunnerError:
        now_ns = time.monotonic_ns()
    if process_table is None:
        try:
            process_table = scan_proc()
        except RunnerError:
            process_table = {}
    owned = owned_identities(root_pid, process_table)
    if not any(item.pid == root_pid for item in owned) and root_pid in process_table:
        owned.append(process_table[root_pid])

    total_memory = 0
    total_peak = 0
    total_cpu_usec = 0
    procs_out = []

    if sys.platform == "win32":
        import ctypes
        from ctypes import wintypes

        class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
            _fields_ = [
                ("cb", wintypes.DWORD),
                ("PageFaultCount", wintypes.DWORD),
                ("PeakWorkingSetSize", ctypes.c_size_t),
                ("WorkingSetSize", ctypes.c_size_t),
                ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                ("PagefileUsage", ctypes.c_size_t),
                ("PeakPagefileUsage", ctypes.c_size_t),
            ]

        kernel32 = ctypes.windll.kernel32
        psapi = getattr(ctypes.windll, "psapi", kernel32)

        for item in owned:
            h_proc = kernel32.OpenProcess(0x0400 | 0x0010, False, item.pid)
            if not h_proc:
                h_proc = kernel32.OpenProcess(0x1000, False, item.pid)
            if h_proc:
                try:
                    pmc = PROCESS_MEMORY_COUNTERS()
                    pmc.cb = ctypes.sizeof(PROCESS_MEMORY_COUNTERS)
                    if psapi.GetProcessMemoryInfo(h_proc, ctypes.byref(pmc), pmc.cb):
                        total_memory += pmc.WorkingSetSize
                        total_peak = max(total_peak, pmc.PeakWorkingSetSize)
                    ft_create = wintypes.FILETIME()
                    ft_exit = wintypes.FILETIME()
                    ft_kernel = wintypes.FILETIME()
                    ft_user = wintypes.FILETIME()
                    if kernel32.GetProcessTimes(h_proc, ctypes.byref(ft_create), ctypes.byref(ft_exit),
                                                ctypes.byref(ft_kernel), ctypes.byref(ft_user)):
                        k_usec = ((ft_kernel.dwHighDateTime << 32) | ft_kernel.dwLowDateTime) // 10
                        u_usec = ((ft_user.dwHighDateTime << 32) | ft_user.dwLowDateTime) // 10
                        total_cpu_usec += (k_usec + u_usec)
                finally:
                    kernel32.CloseHandle(h_proc)
            procs_out.append({"pid": item.pid, "start_ticks": item.start_ticks, "role": "owned"})
    else:
        page_size = os.sysconf("SC_PAGE_SIZE") if hasattr(os, "sysconf") else 4096
        for item in owned:
            try:
                statm = Path(f"/proc/{item.pid}/statm")
                if statm.is_file():
                    fields = statm.read_text().split()
                    resident = int(fields[1]) * page_size
                    total_memory += resident
                    total_peak = max(total_peak, resident)
                stat = Path(f"/proc/{item.pid}/stat")
                if stat.is_file():
                    data = stat.read_text()
                    close = data.rfind(")")
                    if close >= 0:
                        fields = data[close + 2:].split()
                        utime = int(fields[11])
                        stime = int(fields[12])
                        total_cpu_usec += (utime + stime) * 10000
            except (OSError, ValueError, IndexError):
                pass
            procs_out.append({"pid": item.pid, "start_ticks": item.start_ticks, "role": "owned"})

    return {
        "timestamp_ns": now_ns,
        "pids": [item.pid for item in owned],
        "processes": procs_out,
        "memory_current_bytes": total_memory,
        "memory_peak_bytes": total_peak,
        "cpu_usage_usec": total_cpu_usec,
    }


def owned_identities(root_pid: int, process_table: dict[int, ProcIdentity]) -> list[ProcIdentity]:
    root = process_table.get(root_pid)
    if root is None:
        return []
    owned = {root_pid}
    changed = True
    while changed:
        changed = False
        for identity in process_table.values():
            if identity.pid not in owned and (
                identity.ppid in owned or identity.pgrp == root_pid
            ):
                owned.add(identity.pid)
                changed = True
    return [process_table[pid] for pid in sorted(owned) if pid in process_table]


def terminate_owned(process: subprocess.Popen[Any], root_start_ticks: int,
                    known: dict[int, int], grace_s: float = 0.5,
                    cgroup_path: str | None = None) -> tuple[bool, list[str]]:
    errors: list[str] = []

    def safe_scan() -> dict[int, ProcIdentity]:
        try:
            return scan_proc()
        except RunnerError as exc:
            errors.append(f"process cleanup inventory is incomplete: {exc}")
            return {}

    def refresh_cgroup_identities() -> None:
        if not cgroup_path:
            return
        try:
            members = (Path(cgroup_path) / "cgroup.procs").read_text().split()
        except OSError as exc:
            errors.append(f"cannot inspect owned cgroup during cleanup: {exc}")
            return
        for value in members:
            try:
                pid = int(value)
            except ValueError:
                errors.append("owned cgroup contains an invalid process id")
                continue
            try:
                identity = read_proc_identity(pid)
            except RunnerError as exc:
                errors.append(f"cannot verify owned cgroup pid {pid}: {exc}")
                continue
            if identity is None:
                continue
            if known.get(pid) != identity.start_ticks:
                message = f"cgroup pid {pid} has no matching owned process identity"
                if message not in errors:
                    errors.append(message)

    def refresh_tree_identities(table: dict[int, ProcIdentity]) -> None:
        root = table.get(process.pid)
        if root is not None and root.start_ticks == root_start_ticks:
            current = owned_identities(process.pid, table)
        else:
            owned = {
                pid for pid, start_ticks in known.items()
                if pid in table and table[pid].start_ticks == start_ticks
            }
            untracked = [
                identity for identity in table.values()
                if identity.pgrp == process.pid
                and known.get(identity.pid) != identity.start_ticks
            ]
            if untracked:
                message = "untracked process-group members found after root exit"
                if message not in errors:
                    errors.append(message)
            changed = True
            while changed:
                changed = False
                for identity in table.values():
                    if identity.pid not in owned and identity.ppid in owned:
                        owned.add(identity.pid)
                        changed = True
            current = [table[pid] for pid in owned]
        for identity in current:
            known[identity.pid] = identity.start_ticks

    try:
        root_now = read_proc_identity(process.pid)
    except RunnerError as exc:
        errors.append(f"cannot verify root process identity: {exc}")
        root_now = None
        return False, errors
    if root_now is not None and root_now.start_ticks != root_start_ticks:
        return False, ["root PID identity changed; refusing to signal a reused PID"]
    deadline = time.monotonic() + grace_s
    while time.monotonic() < deadline:
        table = safe_scan()
        refresh_tree_identities(table)
        refresh_cgroup_identities()
        live = [item for item in owned_identities(process.pid, table) if item.state != "Z"]
        live.extend(
            table[pid] for pid, start_ticks in known.items()
            if pid in table and table[pid].start_ticks == start_ticks
            and table[pid].state != "Z"
            and all(item.pid != pid for item in live)
        )
        if not live:
            break
        for identity in sorted(live, key=lambda item: item.pid, reverse=True):
            if identity.pid == process.pid or identity.pid in known:
                try:
                    current = read_proc_identity(identity.pid)
                    if current is not None and current.start_ticks == identity.start_ticks:
                        os.kill(identity.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                except OSError as exc:
                    errors.append(f"cannot terminate owned pid {identity.pid}: {exc}")
        time.sleep(0.02)
    table = safe_scan()
    refresh_tree_identities(table)
    refresh_cgroup_identities()
    live = [item for item in owned_identities(process.pid, table) if item.state != "Z"]
    live.extend(
        table[pid] for pid, start_ticks in known.items()
        if pid in table and table[pid].start_ticks == start_ticks
        and table[pid].state != "Z"
        and all(item.pid != pid for item in live)
    )
    for identity in live:
        try:
            current = read_proc_identity(identity.pid)
            if current is not None and current.start_ticks == identity.start_ticks:
                os.kill(identity.pid, getattr(signal, "SIGKILL", signal.SIGTERM))
        except ProcessLookupError:
            pass
        except OSError as exc:
            errors.append(f"cannot kill owned pid {identity.pid}: {exc}")
    time.sleep(0.05)
    table = safe_scan()
    refresh_tree_identities(table)
    refresh_cgroup_identities()
    remaining = [item for item in owned_identities(process.pid, table) if item.state != "Z"]
    remaining.extend(
        table[pid] for pid, start_ticks in known.items()
        if pid in table and table[pid].start_ticks == start_ticks
        and table[pid].state != "Z"
        and all(item.pid != pid for item in remaining)
    )
    if remaining:
        errors.append("owned process identities remain after termination")
    if cgroup_path:
        refresh_cgroup_identities()
        try:
            if (Path(cgroup_path) / "cgroup.procs").read_text().strip():
                errors.append("owned cgroup still contains processes after cleanup")
        except OSError as exc:
            errors.append(f"cannot verify owned cgroup cleanup: {exc}")
    return not errors and not remaining, errors


def sample_cgroup(path_value: str, expected_root_pid: int) -> dict[str, Any]:
    path = Path(path_value).resolve()
    root = Path("/sys/fs/cgroup").resolve()
    if not path.is_relative_to(root) or path == root:
        raise RunnerError("cgroup path must be a dedicated non-root cgroup v2 directory")
    try:
        procs = sorted({int(value) for value in (path / "cgroup.procs").read_text().split()})
        memory = int((path / "memory.current").read_text().strip())
        memory_peak = int((path / "memory.peak").read_text().strip())
        cpu_fields = dict(
            (key, int(value)) for key, value in
            (line.split() for line in (path / "cpu.stat").read_text().splitlines())
        )
    except (OSError, ValueError) as exc:
        raise RunnerError(f"cgroup v2 resource counters unavailable: {exc}") from exc
    table: dict[int, ProcIdentity] = {}
    for pid in procs:
        identity = read_proc_identity(pid)
        if identity is None:
            raise RunnerError(f"cgroup process {pid} disappeared during inventory")
        table[pid] = identity
    if expected_root_pid not in table:
        raise RunnerError("launched root process is outside the declared cgroup")
    if "usage_usec" not in cpu_fields:
        raise RunnerError("cgroup cpu.stat has no usage_usec counter")
    return {
        "timestamp_ns": monotonic_raw_ns(),
        "pids": procs,
        "processes": [
            {"pid": item.pid, "start_ticks": item.start_ticks, "role": "owned"}
            for item in table.values()
        ],
        "memory_current_bytes": memory,
        "memory_peak_bytes": memory_peak,
        "cpu_usage_usec": cpu_fields["usage_usec"],
    }


if sys.platform == "win32":
    import ctypes
    from ctypes import wintypes

    class IO_COUNTERS(ctypes.Structure):
        _fields_ = [
            ("ReadOperationCount", ctypes.c_uint64),
            ("WriteOperationCount", ctypes.c_uint64),
            ("OtherOperationCount", ctypes.c_uint64),
            ("ReadTransferCount", ctypes.c_uint64),
            ("WriteTransferCount", ctypes.c_uint64),
            ("OtherTransferCount", ctypes.c_uint64),
        ]

    class JOBOBJECT_BASIC_LIMIT_INFORMATION(ctypes.Structure):
        _fields_ = [
            ("PerProcessUserTimeLimit", ctypes.c_int64),
            ("PerJobUserTimeLimit", ctypes.c_int64),
            ("LimitFlags", wintypes.DWORD),
            ("MinimumWorkingSetSize", ctypes.c_size_t),
            ("MaximumWorkingSetSize", ctypes.c_size_t),
            ("ActiveProcessLimit", wintypes.DWORD),
            ("Affinity", ctypes.c_size_t),
            ("PriorityClass", wintypes.DWORD),
            ("SchedulingClass", wintypes.DWORD),
        ]

    class JOBOBJECT_EXTENDED_LIMIT_INFORMATION(ctypes.Structure):
        _fields_ = [
            ("BasicLimitInformation", JOBOBJECT_BASIC_LIMIT_INFORMATION),
            ("IoInfo", IO_COUNTERS),
            ("ProcessMemoryLimit", ctypes.c_size_t),
            ("JobMemoryLimit", ctypes.c_size_t),
            ("PeakProcessMemoryUsed", ctypes.c_size_t),
            ("PeakJobMemoryUsed", ctypes.c_size_t),
        ]

    class JOBOBJECT_BASIC_ACCOUNTING_INFORMATION(ctypes.Structure):
        _fields_ = [
            ("TotalUserTime", ctypes.c_int64),
            ("TotalKernelTime", ctypes.c_int64),
            ("ThisPeriodTotalUserTime", ctypes.c_int64),
            ("ThisPeriodTotalKernelTime", ctypes.c_int64),
            ("TotalPageFaultCount", wintypes.DWORD),
            ("TotalProcesses", wintypes.DWORD),
            ("ActiveProcesses", wintypes.DWORD),
            ("TotalTerminatedProcesses", wintypes.DWORD),
        ]

    class JOBOBJECT_BASIC_PROCESS_ID_LIST(ctypes.Structure):
        _fields_ = [
            ("NumberOfAssignedProcesses", wintypes.DWORD),
            ("NumberOfProcessIdsInList", wintypes.DWORD),
            ("ProcessIdList", ctypes.c_size_t * 512),
        ]


def create_job_object() -> int:
    if sys.platform != "win32":
        raise RunnerError("Job Objects are only available on Windows")
    import ctypes
    h_job = ctypes.windll.kernel32.CreateJobObjectW(None, None)
    if not h_job:
        raise RunnerError("failed to create Windows Job Object")
    return h_job


def assign_process_to_job(h_job: int, process_handle: int) -> bool:
    if sys.platform != "win32":
        return False
    import ctypes
    res = ctypes.windll.kernel32.AssignProcessToJobObject(h_job, process_handle)
    return bool(res)


def sample_job_object(h_job: int, expected_root_pid: int) -> dict[str, Any]:
    if sys.platform != "win32":
        raise RunnerError("sample_job_object is only supported on Windows")
    import ctypes
    from ctypes import wintypes
    kernel32 = ctypes.windll.kernel32
    psapi = getattr(ctypes.windll, "psapi", kernel32)

    class _PMC(ctypes.Structure):
        _fields_ = [
            ("cb", wintypes.DWORD),
            ("PageFaultCount", wintypes.DWORD),
            ("PeakWorkingSetSize", ctypes.c_size_t),
            ("WorkingSetSize", ctypes.c_size_t),
            ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPagedPoolUsage", ctypes.c_size_t),
            ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
            ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
            ("PagefileUsage", ctypes.c_size_t),
            ("PeakPagefileUsage", ctypes.c_size_t),
        ]

    ext_limit = JOBOBJECT_EXTENDED_LIMIT_INFORMATION()
    if not kernel32.QueryInformationJobObject(
        h_job, 9, ctypes.byref(ext_limit), ctypes.sizeof(ext_limit), None
    ):
        raise RunnerError("cannot query JobObjectExtendedLimitInformation")

    accounting = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION()
    if not kernel32.QueryInformationJobObject(
        h_job, 1, ctypes.byref(accounting), ctypes.sizeof(accounting), None
    ):
        raise RunnerError("cannot query JobObjectBasicAccountingInformation")

    id_list = JOBOBJECT_BASIC_PROCESS_ID_LIST()
    if not kernel32.QueryInformationJobObject(
        h_job, 3, ctypes.byref(id_list), ctypes.sizeof(id_list), None
    ):
        raise RunnerError("cannot query JobObjectBasicProcessIdList")

    count = id_list.NumberOfProcessIdsInList
    procs = [int(id_list.ProcessIdList[i]) for i in range(count)]

    table: dict[int, ProcIdentity] = {}
    current_memory = 0
    for pid in procs:
        identity = read_proc_identity(pid)
        if identity is None:
            raise RunnerError(f"job process {pid} disappeared during inventory")
        table[pid] = identity
        h_proc = kernel32.OpenProcess(0x0400 | 0x0010, False, pid)
        if not h_proc:
            h_proc = kernel32.OpenProcess(0x1000, False, pid)
        if h_proc:
            try:
                pmc = _PMC()
                pmc.cb = ctypes.sizeof(_PMC)
                if psapi.GetProcessMemoryInfo(h_proc, ctypes.byref(pmc), pmc.cb):
                    current_memory += pmc.WorkingSetSize
            finally:
                kernel32.CloseHandle(h_proc)

    if expected_root_pid not in table:
        raise RunnerError("launched root process is outside the declared Job Object")

    cpu_usec = (accounting.TotalUserTime + accounting.TotalKernelTime) // 10
    return {
        "timestamp_ns": monotonic_raw_ns(),
        "pids": procs,
        "processes": [
            {"pid": item.pid, "start_ticks": item.start_ticks, "role": "owned"}
            for item in table.values()
        ],
        "memory_current_bytes": current_memory,
        "memory_peak_bytes": ext_limit.PeakJobMemoryUsed,
        "cpu_usage_usec": cpu_usec,
    }


def terminate_job_object(h_job: int, exit_code: int = 1) -> bool:
    if sys.platform != "win32":
        return False
    import ctypes
    res = ctypes.windll.kernel32.TerminateJobObject(h_job, exit_code)
    return bool(res)


def preflight_cgroup(path_value: str, artifact_dir: Path) -> Path:
    contract, _ = load_contract()
    if not isinstance(path_value, str) or not path_value:
        raise RunnerError("dedicated cgroup v2 path is missing")
    artifact_dir.mkdir(parents=True, exist_ok=True)
    path = Path(path_value).resolve()
    root = Path("/sys/fs/cgroup").resolve()
    if not path.is_relative_to(root) or path == root or not path.is_dir():
        raise RunnerError("resource attribution requires a dedicated cgroup v2 directory")
    required_files = ("cgroup.procs", "memory.current", "memory.peak", "memory.max", "cpu.stat")
    if any(not (path / name).is_file() for name in required_files):
        raise RunnerError("dedicated cgroup lacks required memory/CPU accounting controls")
    try:
        if (path / "cgroup.procs").read_text().strip():
            raise RunnerError("dedicated per-run cgroup must be empty before launch")
        memory_max = (path / "memory.max").read_text().strip()
        max_memory = int(memory_max)
        memory_current = int((path / "memory.current").read_text().strip())
        memory_peak = int((path / "memory.peak").read_text().strip())
        cpu_stat = dict(
            (key, int(value)) for key, value in
            (line.split() for line in (path / "cpu.stat").read_text().splitlines())
        )
    except (OSError, ValueError) as exc:
        raise RunnerError(f"cannot verify dedicated cgroup limits: {exc}") from exc
    if max_memory <= 0 or max_memory > contract["limits"]["memory_bytes"]:
        raise RunnerError("cgroup memory.max must enforce the frozen 4 GiB ceiling")
    if memory_current != 0 or memory_peak != 0 or cpu_stat.get("usage_usec") != 0:
        raise RunnerError("per-run cgroup counters must start at zero")
    available_ram = os.sysconf("SC_AVPHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
    if available_ram < contract["limits"]["host_free_ram_bytes"]:
        raise RunnerError("host free RAM is below the frozen minimum headroom")
    disk = shutil.disk_usage(artifact_dir.resolve())
    if disk.free < contract["limits"]["host_free_disk_bytes"]:
        raise RunnerError("artifact volume free disk is below the frozen minimum headroom")
    return path


def _cgroup_preexec(cgroup_path: Path):
    procs_file = str(cgroup_path / "cgroup.procs")

    def attach() -> None:
        descriptor = os.open(procs_file, os.O_WRONLY)
        try:
            os.write(descriptor, f"{os.getpid()}\n".encode("ascii"))
        finally:
            os.close(descriptor)

    return attach


def _reader(stream: Any, messages: queue.Queue[Any]) -> None:
    try:
        for line in stream:
            messages.put(line)
    finally:
        messages.put(None)


def _new_raw(manifest: dict[str, Any], synthetic: bool) -> dict[str, Any]:
    contract, hashes = load_contract()
    workload = {
        key: manifest.get(key) for key in
        ("task", "framework", "backend", "renderer", "cache_mode")
    }
    workload["scenario"] = manifest.get("scenario")
    task = manifest.get("task")
    workload["contract_workload"] = contract["workloads"].get(task) if isinstance(task, str) else None
    return {
        "schema": RUNNER_SCHEMA,
        "synthetic": synthetic,
        "contract": {
            "id": contract["contract_id"],
            "json_sha256": hashes["json_sha256"],
            "document_sha256": hashes["document_sha256"],
        },
        "run_id": str(uuid.uuid4()),
        "started_utc": datetime.now(timezone.utc).isoformat(),
        "workload": workload,
        "expected_service_roles": manifest.get("expected_service_roles", []),
        "provenance": manifest.get("provenance"),
        "sampling": {
            "block": manifest.get("block"),
            "session": manifest.get("session"),
            "order": manifest.get("paired_order"),
        },
        "cache_evidence": manifest.get("cache_evidence"),
        "clock_calibrations": manifest.get("clock_calibrations"),
        "markers": {"ready": [], "input": [], "ack": [], "presentation": [], "complete": []},
        "observer": manifest.get("observer", {
            "status": "unavailable",
            "reason": "no calibrated compositor or external changed-region observer configured",
        }),
        "workload_evidence": None,
        "attribution": {
            "status": "unavailable",
            "reason": "process attribution unavailable: no complete dedicated cgroup v2 inventory configured",
        },
        "process": {
            "root_pid": None, "root_start_ticks": None, "exit_code": None,
            "timed_out": False, "cleanup_verified": False,
            "completion_marker_seen": False,
            "command": manifest.get("command"),
            "cwd": manifest.get("cwd"),
        },
        "samples": [],
        "reasons": [],
        "status": "invalid",
        "complete": False,
    }


def _marker_valid(event: dict[str, Any]) -> tuple[str | None, str | None]:
    name = event.get("event")
    if name == "ready":
        return "ready", None
    if name == "first_action_ack":
        if event.get("acknowledged") is not True:
            return None, "first-action acknowledgement is not confirmed"
        return "ack", None
    if name in {"input", "input_injected"}:
        if event.get("source") not in {"native-input", "supported-ui-api"}:
            return None, "input marker does not attest a supported UI input path"
        if type(event.get("count")) is not int or event["count"] < 1:
            return None, "input marker has no positive physical input count"
        return "input", None
    if name == "presentation":
        if event.get("observer_kind") not in PRESENTATION_SOURCES:
            return None, "presentation marker is not compositor/external-observer evidence"
        if not _valid_sha(event.get("evidence_sha256")):
            return None, "presentation marker has no evidence artifact hash"
        return "presentation", None
    if name == "complete":
        if event.get("oracle_pass") is not True or event.get("durable_output") is not True:
            return None, "completion marker lacks correctness or durable-output evidence"
        hashes = ("expanded_trace_sha256", "dataset_sha256", "oracle_sha256")
        counts = event.get("counts")
        if any(not _valid_sha(event.get(key)) for key in hashes) \
                or not isinstance(counts, dict) or any(
                    type(counts.get(key)) is not int or counts[key] < 0
                    for key in ("semantic_actions", "physical_events", "accepted", "applied",
                                "visible", "rejected", "lost")
                ) or event.get("exact_work") is not True:
            return None, "completion marker lacks exact-work counts or hashed contract evidence"
        return "complete", None
    return None, None


def run_manifest(manifest: dict[str, Any], output: Path,
                 *, synthetic: bool = False) -> dict[str, Any]:
    raw = _new_raw(manifest, synthetic)
    reasons = raw["reasons"]
    command = manifest.get("command")
    cwd = manifest.get("cwd")
    framework = manifest.get("framework")
    if not isinstance(command, list) or not command or any(not isinstance(arg, str) for arg in command):
        if framework and manifest.get("task"):
            adapters = discover_adapters(task=manifest.get("task"), framework=framework)
            binary = adapters.find(framework, manifest.get("task"))
            if binary:
                command = [str(binary)]
                manifest["command"] = command
                raw["process"]["command"] = command
                if not cwd:
                    cwd = str(binary.parent)
                    manifest["cwd"] = cwd
                    raw["process"]["cwd"] = cwd
    if not isinstance(command, list) or not command or any(not isinstance(arg, str) for arg in command):
        reasons.append("command must be a non-empty argv array")
        raw["status"] = "invalid"
        write_immutable(output, raw)
        return raw
    if not isinstance(cwd, str) or not Path(cwd).is_absolute() or not Path(cwd).is_dir():
        reasons.append("an existing absolute working directory is required")
        raw["reasons"] = reasons
        write_immutable(output, raw)
        return raw
    initial_validation = validate_raw({
        **raw,
        "status": "failed",
        "reasons": [],
        "process": {
            "exit_code": None, "timed_out": False, "cleanup_verified": False,
        },
    })
    reasons.extend(reason for reason in initial_validation
                   if not reason.startswith("process attribution unavailable"))
    # Missing markers/observation/attribution are expected before launch; only
    # manifest/provenance errors prevent safely starting the owned process.
    blocking = [reason for reason in reasons if (
        reason.startswith("provenance") or reason.startswith("host ")
        or reason.startswith("Tauri provenance") or
        "cache mode" in reason or "backend and renderer" in reason or
        "workload task" in reason or "framework is outside" in reason or
        "paired block" in reason or "seeded paired" in reason or
        "scenario identity" in reason or "scenario viewport" in reason
    )]
    blocking.extend(validate_clock_calibrations(manifest.get("clock_calibrations"), framework))
    blocking.extend(validate_observer(raw["observer"]))
    if blocking:
        reasons.extend(blocking)
        raw["reasons"] = list(dict.fromkeys(reasons))
        raw["status"] = "invalid"
        write_immutable(output, raw)
        return raw
    timeout_s = manifest.get("timeout_s")
    if type(timeout_s) not in (int, float) or timeout_s <= 0 or not _finite(timeout_s):
        reasons.append("positive finite per-run timeout is required")
        write_immutable(output, raw)
        return raw
    if not sys.platform.startswith("linux") and sys.platform != "win32":
        reasons.append("this runner currently has no validated non-Linux OS instrumentation")
        raw["status"] = "unsupported"
        write_immutable(output, raw)
        return raw
    task_timeouts = {"W1": 300, "W2": 300, "W2-L": 300, "W3": 70, "W5": 70, "W6": 1800}
    contract_timeout = task_timeouts.get(manifest.get("task"))
    if contract_timeout is None or timeout_s > contract_timeout:
        reasons.append("per-run timeout exceeds or is not defined by the frozen contract")
        write_immutable(output, raw)
        return raw
    root_pid: int | None = None
    root_start_ticks: int | None = None
    known: dict[int, int] = {}
    process: subprocess.Popen[str] | None = None
    timed_out = False
    stream_done = False
    task_complete_seen = False
    messages: queue.Queue[Any] = queue.Queue()
    stderr_lines: deque[str] = deque(maxlen=100)
    thread: threading.Thread | None = None
    stderr_thread: threading.Thread | None = None
    last_sample = 0
    last_process_scan = 0
    cgroup_path = manifest.get("cgroup_path")
    cgroup_sampling = bool(cgroup_path)
    cgroup_inventory_failed = False
    early_exit = False
    h_job = None
    job_scope_id = None
    job_sampling = False
    cgroup_target: Path | None = None
    if sys.platform == "win32":
        if not synthetic:
            try:
                h_job = create_job_object()
                job_scope_id = f"win32-job-object://task-{raw['run_id']}"
                job_sampling = True
            except RunnerError as exc:
                reasons.append(str(exc))
                raw["reasons"] = list(dict.fromkeys(reasons))
                raw["status"] = "not-run"
                write_immutable(output, raw)
                return raw
    else:
        if not synthetic and not cgroup_path:
            reasons.append("real task launch requires a dedicated cgroup v2 resource scope")
            raw["reasons"] = list(dict.fromkeys(reasons))
            write_immutable(output, raw)
            return raw
        cgroup_target: Path | None = None
        if cgroup_path:
            try:
                cgroup_target = preflight_cgroup(cgroup_path, output.parent)
            except RunnerError as exc:
                reasons.append(str(exc))
                raw["reasons"] = list(dict.fromkeys(reasons))
                raw["status"] = "not-run"
                write_immutable(output, raw)
                return raw
    contract, _ = load_contract()
    run_started = time.monotonic()
    deadline = run_started + timeout_s
    startup_deadline = run_started + contract["limits"]["startup_s"]
    try:
        raw["process"]["process_create_lower_ns"] = monotonic_raw_ns()
        process = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace",
            bufsize=1, start_new_session=True,
            preexec_fn=_cgroup_preexec(cgroup_target) if (cgroup_target and sys.platform != "win32") else None,
            cwd=cwd,
        )
        if h_job is not None:
            assign_process_to_job(h_job, int(process._handle))
        root_pid = process.pid
        raw["process"]["process_create_upper_ns"] = monotonic_raw_ns()
        raw["process"]["process_create_uncertainty_ns"] = (
            raw["process"]["process_create_upper_ns"]
            - raw["process"]["process_create_lower_ns"]
        )
        root_identity = read_proc_identity(root_pid)
        if root_identity is None:
            raise RunnerError("owned process disappeared before identity capture")
        root_start_ticks = root_identity.start_ticks
        known[root_pid] = root_start_ticks
        raw["process"].update({"root_pid": root_pid, "root_start_ticks": root_start_ticks})
        assert process.stdin is not None and process.stdout is not None
        thread = threading.Thread(target=_reader, args=(process.stdout, messages), daemon=True)
        thread.start()
        assert process.stderr is not None
        stderr_thread = threading.Thread(
            target=lambda: stderr_lines.extend(process.stderr), daemon=True
        )
        stderr_thread.start()
        request = {
            "event": "start",
            "synthetic": synthetic,
            "run_id": raw["run_id"],
            "contract_id": raw["contract"]["id"],
            "task": manifest["task"],
            "workload": raw["workload"]["contract_workload"],
            "backend": manifest["backend"],
            "renderer": manifest["renderer"],
            "cache_mode": manifest["cache_mode"],
            "scenario": raw["workload"]["scenario"],
            "block": manifest["block"],
            "session": manifest["session"],
            "paired_order": manifest["paired_order"],
            "observer": manifest.get("observer"),
        }
        raw["process"]["request_timestamp_ns"] = monotonic_raw_ns()
        process.stdin.write(json.dumps(request, separators=(",", ":")) + "\n")
        process.stdin.flush()
        if manifest.get("pipe_actions"):
            try:
                task = manifest.get("task")
                trace = None
                if task == "W1":
                    from scripts.benchmarks.adapters.common import generate_w1_trace
                    trace, _, _, _ = generate_w1_trace()
                elif task in ("W2", "W2-L"):
                    from scripts.benchmarks.adapters.common import generate_w2_trace
                    scenario = raw["workload"]["scenario"]
                    rows = 10000
                    columns = 8
                    if isinstance(scenario, dict):
                        sc_id = scenario.get("id", "")
                        if "100000x8" in sc_id:
                            rows = 100000
                    trace, _, _, _ = generate_w2_trace(rows, columns)
                elif task == "W3":
                    from scripts.benchmarks.adapters.common import generate_w3_trace
                    trace, _, _, _ = generate_w3_trace("loaded-probe", 100000)
                if trace:
                    for action in trace:
                        process.stdin.write(json.dumps(action, separators=(",", ":")) + "\n")
                    process.stdin.flush()
            except (BrokenPipeError, OSError):
                pass
        try:
            process.stdin.close()
        except (BrokenPipeError, OSError):
            pass
        while time.monotonic() < deadline:
            if not raw["markers"]["ready"] and time.monotonic() >= startup_deadline:
                timed_out = True
                reasons.append("owned task exceeded the frozen 120-second startup timeout")
                break
            if process.poll() is not None and stream_done:
                break
            now_ns = monotonic_raw_ns()
            if now_ns - last_process_scan >= 50_000_000:
                try:
                    for identity in owned_identities(root_pid, scan_proc()):
                        known[identity.pid] = identity.start_ticks
                except RunnerError as exc:
                    reasons.append(str(exc))
                last_process_scan = now_ns
            if job_sampling and now_ns - last_sample >= 50_000_000:
                try:
                    sample = sample_job_object(h_job, root_pid)
                    raw["samples"].append(sample)
                except RunnerError as exc:
                    reasons.append(str(exc))
                    raw["attribution"] = {
                        "status": "incomplete",
                        "provider": "win32-job-object",
                        "reason": str(exc),
                        "inventory_complete": False,
                        "unattributed_services": [],
                        "processes": [],
                        "cgroup_pids": [],
                        "service_registrations": [],
                    }
                    job_sampling = False
                    cgroup_inventory_failed = True
                last_sample = now_ns
            elif cgroup_sampling and now_ns - last_sample >= 50_000_000:
                try:
                    sample = sample_cgroup(cgroup_path, root_pid)
                    raw["samples"].append(sample)
                except RunnerError as exc:
                    reasons.append(str(exc))
                    raw["attribution"] = {
                        "status": "incomplete",
                        "provider": "linux-cgroup-v2",
                        "reason": str(exc),
                        "inventory_complete": False,
                        "unattributed_services": [],
                        "processes": [],
                        "cgroup_pids": [],
                        "service_registrations": [],
                    }
                    cgroup_sampling = False
                    cgroup_inventory_failed = True
                last_sample = now_ns
            elif not cgroup_sampling and not job_sampling and not cgroup_inventory_failed and now_ns - last_sample >= 50_000_000:
                try:
                    sample = sample_process_tree(root_pid)
                    raw["samples"].append(sample)
                except Exception:
                    pass
                last_sample = now_ns
            try:
                line = messages.get(timeout=0.02)
            except queue.Empty:
                line = ...
            if line is None:
                stream_done = True
            elif line is not ...:
                try:
                    event = json.loads(line)
                except json.JSONDecodeError:
                    reasons.append("child stdout contained a non-JSON protocol line")
                    continue
                if not isinstance(event, dict):
                    reasons.append("child protocol event must be a JSON object")
                    continue
                if event.get("event") == SERVICE_EVENT:
                    services = raw["attribution"].setdefault("service_registrations", [])
                    services.append({
                        "role": event.get("role"), "pid": event.get("pid"),
                        "start_ticks": event.get("start_ticks"),
                    })
                    expected_roles = manifest.get("expected_service_roles", [])
                    if framework != "tauri" or not isinstance(expected_roles, list) \
                            or event.get("role") not in expected_roles \
                            or type(event.get("pid")) is not int \
                            or type(event.get("start_ticks")) is not int \
                            or not cgroup_path:
                        reasons.append("service registration is unexpected or lacks owned scope provenance")
                        continue
                    try:
                        identity = read_proc_identity(event["pid"])
                        in_scope = event["pid"] in {
                            int(value) for value in
                            (Path(cgroup_path) / "cgroup.procs").read_text().split()
                        }
                    except (OSError, ValueError, RunnerError) as exc:
                        reasons.append(f"cannot verify registered Tauri service identity: {exc}")
                        continue
                    if identity is None or identity.start_ticks != event["start_ticks"] or not in_scope:
                        reasons.append("registered Tauri service is not in the owned cgroup identity inventory")
                        continue
                    known[identity.pid] = identity.start_ticks
                    continue
                group, problem = _marker_valid(event)
                if problem:
                    reasons.append(problem)
                if group:
                    timestamp = event.get("timestamp_ns")
                    clock = event.get("clock_domain")
                    if type(timestamp) is not int or timestamp <= 0 or clock != CLOCK_DOMAIN:
                        reasons.append(f"{group} marker has invalid or uncalibrated clock provenance")
                        continue
                    if group == "presentation" and event.get("observer_kind") != raw["observer"].get("kind"):
                        reasons.append("presentation marker and calibrated observer identity differ")
                        continue
                    recorded = {key: event[key] for key in (
                        "timestamp_ns", "clock_domain", "source", "count",
                        "observer_kind", "evidence_sha256", "acknowledged",
                        "oracle_pass", "durable_output",
                        "expanded_trace_sha256", "dataset_sha256", "oracle_sha256",
                        "counts", "exact_work",
                        "source_clock_domain", "clock_conversion_sha256", "clock_error_ms",
                    ) if key in event}
                    raw["markers"][group].append(recorded)
                    if group == "complete":
                        raw["workload_evidence"] = {
                            key: event[key] for key in (
                                "expanded_trace_sha256", "dataset_sha256", "oracle_sha256",
                                "counts", "exact_work", "oracle_pass", "durable_output",
                            )
                        }
                        task_complete_seen = True
                        raw["process"]["completion_marker_seen"] = True
                        break
            if stream_done and process.poll() is not None:
                break
        if process.poll() is None and not task_complete_seen and not timed_out:
            timed_out = True
            reasons.append("owned task timed out")
        else:
            raw["process"]["exit_code"] = process.returncode
            is_valid_termination = (
                process.returncode in (0, None) or
                (task_complete_seen and (
                    process.returncode == -signal.SIGTERM or
                    (sys.platform == "win32" and process.returncode in (1, 15))
                ))
            )
            if not is_valid_termination:
                reasons.append(f"owned task exited with status {process.returncode}")
        if timed_out:
            raw["process"]["timed_out"] = True
        if process.poll() is not None and not task_complete_seen:
            early_exit = True
            reasons.append("owned task exited before its completion marker")
    except (OSError, RunnerError, BrokenPipeError) as exc:
        reasons.append(f"launch/protocol failure: {exc}")
    finally:
        if process is not None and root_start_ticks is not None:
            cleanup, cleanup_reasons = terminate_owned(
                process, root_start_ticks, known, cgroup_path=cgroup_path,
            )
            raw["process"]["cleanup_verified"] = cleanup
            reasons.extend(cleanup_reasons)
            try:
                raw["process"]["exit_code"] = process.wait(timeout=1)
            except subprocess.TimeoutExpired:
                reasons.append("owned root process did not reap after cleanup")
            if thread is not None:
                thread.join(timeout=1)
            if stderr_thread is not None:
                stderr_thread.join(timeout=1)
            for stream in (process.stdin, process.stdout, process.stderr):
                if stream is not None and not stream.closed:
                    stream.close()
            if h_job is not None:
                try:
                    import ctypes
                    ctypes.windll.kernel32.CloseHandle(h_job)
                except Exception:
                    pass
        elif process is not None:
            reasons.append("owned process identity unavailable; cleanup could not be verified")
            if h_job is not None:
                try:
                    import ctypes
                    ctypes.windll.kernel32.CloseHandle(h_job)
                except Exception:
                    pass
    raw["process"]["timed_out"] = timed_out
    raw["process"]["stderr_tail"] = list(stderr_lines)
    if process is not None and process.poll() is not None:
        raw["process"]["exit_code"] = process.returncode
    if raw["samples"] and job_scope_id and not cgroup_inventory_failed:
        sampled: dict[tuple[int, int], dict[str, Any]] = {}
        for sample in raw["samples"]:
            for item in sample["processes"]:
                sampled[(item["pid"], item["start_ticks"])] = item
        registrations = raw["attribution"].get("service_registrations", [])
        registered_pairs = {
            (item.get("pid"), item.get("start_ticks"))
            for item in registrations if isinstance(item, dict)
        }
        known_pairs = set(known.items())
        unowned = sorted(pair for pair in sampled
                         if pair not in known_pairs and pair not in registered_pairs)
        service_roles = {
            (item.get("pid"), item.get("start_ticks")): item.get("role")
            for item in registrations if isinstance(item, dict)
        }
        identities = []
        for pair, item in sorted(sampled.items()):
            identity = dict(item)
            if pair in service_roles:
                identity["role"] = service_roles[pair]
            identities.append(identity)
        raw["attribution"] = {
            "status": "complete" if not unowned else "incomplete",
            "provider": "win32-job-object",
            "scope_path": job_scope_id,
            "inventory_complete": not unowned,
            "unattributed_services": [f"{pid}:{start}" for pid, start in unowned],
            "processes": identities,
            "cgroup_pids": [
                {"pid": pid, "start_ticks": start} for pid, start in sorted(sampled)
            ],
            "service_registrations": registrations,
        }
    elif raw["samples"] and cgroup_path and not cgroup_inventory_failed:
        sampled: dict[tuple[int, int], dict[str, Any]] = {}
        for sample in raw["samples"]:
            for item in sample["processes"]:
                sampled[(item["pid"], item["start_ticks"])] = item
        registrations = raw["attribution"].get("service_registrations", [])
        registered_pairs = {
            (item.get("pid"), item.get("start_ticks"))
            for item in registrations if isinstance(item, dict)
        }
        known_pairs = set(known.items())
        unowned = sorted(pair for pair in sampled
                         if pair not in known_pairs and pair not in registered_pairs)
        service_roles = {
            (item.get("pid"), item.get("start_ticks")): item.get("role")
            for item in registrations if isinstance(item, dict)
        }
        identities = []
        for pair, item in sorted(sampled.items()):
            identity = dict(item)
            if pair in service_roles:
                identity["role"] = service_roles[pair]
            identities.append(identity)
        raw["attribution"] = {
            "status": "complete" if not unowned else "incomplete",
            "provider": "linux-cgroup-v2",
            "scope_path": cgroup_path,
            "inventory_complete": not unowned,
            "unattributed_services": [f"{pid}:{start}" for pid, start in unowned],
            "processes": identities,
            "cgroup_pids": [
                {"pid": pid, "start_ticks": start} for pid, start in sorted(sampled)
            ],
            "service_registrations": registrations,
        }
    elif raw["attribution"].get("status") == "unavailable":
        reasons.append(raw["attribution"].get("reason", "OS process attribution is unavailable"))
    if framework == "tauri" and not raw["attribution"].get("service_registrations"):
        reasons.append("Tauri webview/service registrations are unavailable")
    attribution_reasons = validate_attribution(
        raw["attribution"], framework if isinstance(framework, str) else "",
        manifest.get("expected_service_roles", []),
    )
    reasons.extend(attribution_reasons)
    observer = raw["observer"]
    if not isinstance(observer, dict) or observer.get("status") != "calibrated":
        reasons.append("presentation observer is unavailable or uncalibrated")
    else:
        calibration = observer.get("calibration")
        if not isinstance(calibration, dict) or calibration.get("status") != "calibrated":
            reasons.append("observer calibration evidence is invalid")
    if any(not raw["markers"][name] for name in
           ("ready", "input", "ack", "presentation", "complete")):
        reasons.append("one or more required input/ready/ack/presentation/completion markers are missing")
    if raw["process"]["cleanup_verified"] is not True:
        reasons.append("owned-process cleanup was not verified")
    valid_exit_codes = (0, None, -signal.SIGTERM)
    if sys.platform == "win32" and task_complete_seen:
        valid_exit_codes = (0, 1, 15, None, -signal.SIGTERM)
    if timed_out or early_exit or (
        raw["process"]["exit_code"] not in valid_exit_codes
    ) or (
        raw["process"]["exit_code"] == -signal.SIGTERM and not task_complete_seen
    ):
        raw["status"] = "failed"
    elif reasons:
        raw["status"] = "invalid"
    else:
        raw["status"] = "measured"
    raw["reasons"] = list(dict.fromkeys(reasons))
    raw["complete"] = raw["status"] == "measured" and not synthetic
    validation = validate_raw(raw)
    if validation:
        raw["reasons"] = list(dict.fromkeys(raw["reasons"] + validation))
        if raw["status"] == "measured":
            raw["status"] = "invalid"
        raw["complete"] = False
    write_immutable(output, raw)
    return raw


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)
    order_parser = subparsers.add_parser("paired-order")
    order_parser.add_argument("--task", required=True)
    order_parser.add_argument("--block", type=int, required=True)
    order_parser.add_argument("--session", type=int, required=True)
    run_parser = subparsers.add_parser("run")
    run_parser.add_argument("--manifest", required=True, type=Path)
    run_parser.add_argument("--output", required=True, type=Path)
    run_parser.add_argument("--synthetic", action="store_true",
                            help="Run protocol fixtures, never scored native measurements")
    discover_parser = subparsers.add_parser("discover-adapters")
    discover_parser.add_argument("--task", default=None)
    discover_parser.add_argument("--framework", default=None)
    discover_parser.add_argument("--apps-dir", type=Path, default=None)
    args = parser.parse_args(argv)
    try:
        if args.command == "paired-order":
            print(json.dumps(paired_order(args.task, args.block, args.session)))
            return 0
        if args.command == "discover-adapters":
            discovered = discover_adapters(args.apps_dir, args.task, args.framework)
            out = {k: str(v) for k, v in discovered.items() if isinstance(k, str)}
            print(json.dumps(out, indent=2, sort_keys=True))
            return 0
        manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
        if not isinstance(manifest, dict):
            raise RunnerError("run manifest must be a JSON object")
        raw = run_manifest(manifest, args.output, synthetic=args.synthetic)
        print(json.dumps({
            "status": raw["status"], "complete": raw["complete"],
            "artifact": str(args.output), "reasons": raw["reasons"],
        }, sort_keys=True))
        return 0 if raw["status"] == "measured" else 2
    except (OSError, json.JSONDecodeError, RunnerError) as exc:
        print(f"runner: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
