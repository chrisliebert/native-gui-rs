#!/usr/bin/env python3
"""Deterministic BENCH-005 analysis; no measurement or adapter execution.

The tool also guards its own input: `--check-contract` verifies that the
`FROZEN_HASHES` pins still match `docs/prds/competitive-task-benchmarks` and exits
2 with an actionable message when they have drifted, and `--print-hashes` prints
the paste-ready re-pin block. See the directory README, "Re-pinning the frozen
contract".
"""

from __future__ import annotations

import argparse
import hashlib
import itertools
import json
import math
import random
import statistics
import sys
from collections import Counter
from pathlib import Path
from typing import Any

CONTRACT_ID = "BENCH-001/1.0.0"
#: Additive 1.1.0 analysis section frozen by B-1235.
PREREGISTRATION_KEY = "analysis_pre_registration"
PREREGISTRATION_SCHEMA = "BENCH-001/preregistration/1"
#: Dedicated per-host A/A null-pair calibration schema.
AA_SCHEMA = "BENCH-001/aa-calibration/1"
AA_MIN_PAIRS = 20
MDE_ALPHA = 0.05
MDE_POWER = 0.8
MDE_METHOD = "paired-normal-approximation"
#: The frozen contract files this tool pins, in the order the block is printed.
CONTRACT_FILES = ("contract-v1.md", "contract-v1.json")
#: Pinned SHA-256 digests of the frozen BENCH-001 contract.
#:
#: The contract is a read-only input, so a *deliberate* change to it - including
#: an additive section such as B-783's `w2_large_grid` (`BENCH-001/1.1.0`,
#: section 7) - changes the file bytes and therefore the digests. Re-pin with
#: `--print-hashes`, paste the printed block here, and record the re-pin in the
#: commit message. `--check-contract` verifies the pins without running a
#: report, so drift is caught before a campaign. Procedure:
#: scripts/benchmarks/reporting/README.md, "Re-pinning the frozen contract".
FROZEN_HASHES = {
    "contract-v1.md": "5b48726082000d81d9b9185b1b69d7e4457ec02c08fb02e4cca0462a4c1da889",
    "contract-v1.json": "5bc6426f50d93f55964b22f86ba87dba4562856ed64f113f77493bff9542b284",
}
REPIN_COMMAND = "python3 scripts/benchmarks/reporting/report.py --print-hashes"
ROOT = Path(__file__).resolve().parents[3]
SLOTS = (
    ("W1", "startup", "median", "startup", "resident", "process-cold/warm-filesystem"),
    ("W1", "task", "median", "full-trace", "resident", "process-cold/warm-filesystem"),
    ("W2/10000x8", "task", "median", "full-trace", "resident", "process-cold/warm-filesystem"),
    ("W2/100000x8", "task", "median", "full-trace", "resident", "process-cold/warm-filesystem"),
    ("W3/100000", "visible_latency", "p95", "loaded-probe", "resident", "process-cold/warm-filesystem"),
    ("W3/1000000", "visible_latency", "p95", "loaded-probe", "resident", "process-cold/warm-filesystem"),
)
PROVENANCE = {
    "repo_commit", "tree", "source", "dependency_lock", "toolchain",
    "framework_version", "backend_version", "renderer_version", "component",
    "release_date", "official_docs", "license", "admission", "tauri",
}
VERSIONS = {"repo_commit", "framework_version", "backend_version", "renderer_version",
            "component", "release_date", "official_docs", "license"}
HOST = {
    "id", "cpu", "gpu", "ram_bytes", "architecture", "emulation", "os",
    "kernel", "driver", "power", "display", "refresh_hz", "scale", "font",
}
ATTEMPT = {
    "session", "block", "run_id", "status", "reason", "value", "sample_count",
    "counts", "complete", "oracle_pass", "visible_pass", "censored",
    "censor_boundary", "started_utc", "timestamps", "raw", "oracle",
    "checkpoint", "calibration", "ownership", "loss", "queue_peak",
}
CONFIG = {
    "workload", "geometry", "limits", "sampling", "seed", "operation",
    "profile", "cache", "optimization", "fixture", "trace", "oracle",
}
CELL = {
    "id", "framework", "scenario", "kpi", "unit", "endpoint", "statistic",
    "config", "renderer", "admitted_renderer", "provenance", "attempts",
}


class ValidationError(ValueError):
    """An explicit rejected artifact, not an empty successful report."""


def canonical(value: Any) -> bytes:
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=True,
                       allow_nan=False) + "\n").encode("utf-8")


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def keys(value: Any, expected: set[str], where: str) -> None:
    if not isinstance(value, dict) or set(value) != expected:
        actual = set(value) if isinstance(value, dict) else set()
        raise ValidationError(
            f"{where}: schema keys missing={sorted(expected - actual)} "
            f"unknown={sorted(actual - expected)}")


def number(value: Any, where: str, maximum: float | None = None,
           signed: bool = False) -> float:
    if (isinstance(value, bool) or not isinstance(value, (int, float))
            or not math.isfinite(value) or (value < 0 and not signed)
            or (maximum is not None and value > maximum)):
        raise ValidationError(f"{where}: expected finite nonnegative number")
    return float(value)


def integer(value: Any, where: str, minimum: int = 0) -> int:
    if type(value) is not int or value < minimum:
        raise ValidationError(f"{where}: expected integer >= {minimum}")
    return value


def text(value: Any, where: str) -> str:
    if not isinstance(value, str) or not value.strip():
        raise ValidationError(f"{where}: required nonempty string")
    return value


def utc(value: Any, where: str) -> None:
    from datetime import datetime

    text(value, where)
    try:
        stamp = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError as error:
        raise ValidationError(f"{where}: invalid UTC timestamp") from error
    if stamp.utcoffset() is None or stamp.utcoffset().total_seconds() != 0:
        raise ValidationError(f"{where}: timestamp must be UTC")


def frozen_hashes_block(directory: Path) -> str:
    """Paste-ready `FROZEN_HASHES` source for the digests currently on disk.

    A file that is absent is emitted as a comment instead of raising, so the
    block can be printed while diagnosing exactly that failure.
    """
    lines = ["FROZEN_HASHES = {"]
    for name in CONTRACT_FILES:
        path = directory / name
        if path.is_file():
            lines.append(f'    "{name}": "{digest(path.read_bytes())}",')
        else:
            lines.append(f'    # "{name}": missing from {directory}')
    lines.append("}")
    return "\n".join(lines)


def repin_guidance(directory: Path) -> str:
    """The actionable tail every contract-drift failure carries."""
    return ("If the contract change is deliberate, re-pin the digests with\n"
            f"  {REPIN_COMMAND}\n"
            "and paste the printed FROZEN_HASHES block into "
            "scripts/benchmarks/reporting/report.py\n"
            "(procedure: scripts/benchmarks/reporting/README.md, "
            '"Re-pinning the frozen contract"). Digests currently under '
            f"{directory}:\n{frozen_hashes_block(directory)}")


def load_contract(directory: Path) -> dict[str, Any]:
    mismatched = []
    for name, expected in FROZEN_HASHES.items():
        path = directory / name
        if not path.is_file():
            raise ValidationError(
                f"{path}: frozen contract file not found, so the pinned digest in "
                f"FROZEN_HASHES cannot be verified.\n{repin_guidance(directory)}")
        actual = digest(path.read_bytes())
        if actual != expected:
            mismatched.append(f"  {name}\n    pinned {expected}\n    actual {actual}")
    if mismatched:
        raise ValidationError(
            f"frozen contract hash mismatch ({len(mismatched)} of "
            f"{len(FROZEN_HASHES)} pinned file(s) drifted):\n"
            + "\n".join(mismatched) + "\n" + repin_guidance(directory))
    return json.loads((directory / "contract-v1.json").read_bytes())


def load_aa_calibration(path: Path, host: dict[str, Any]) -> dict[str, Any]:
    """Validate a dedicated A/A calibration artifact against the bundle host."""
    data = path.read_bytes()
    calibration = parse_json(data)
    keys(calibration, {"schema", "synthetic", "host", "conditions", "pairs"},
         "A/A calibration")
    if calibration["schema"] != AA_SCHEMA:
        raise ValidationError("unknown A/A calibration schema")
    if type(calibration["synthetic"]) is not bool:
        raise ValidationError("A/A calibration.synthetic: expected boolean")
    keys(calibration["host"], HOST, "A/A calibration host")
    if calibration["host"] != host:
        raise ValidationError(
            "A/A calibration host metadata differs from the bundle host")
    text(calibration["conditions"], "A/A calibration.conditions")
    if not isinstance(calibration["pairs"], list):
        raise ValidationError("A/A calibration.pairs: expected array")
    pairs = []
    for index, entry in enumerate(calibration["pairs"]):
        keys(entry, {"block", "framework", "first", "second"},
             f"A/A pair {index}")
        integer(entry["block"], f"A/A pair {index}.block")
        text(entry["framework"], f"A/A pair {index}.framework")
        pairs.append((number(entry["first"], f"A/A pair {index}.first"),
                      number(entry["second"], f"A/A pair {index}.second")))
    result = aa_noise(pairs, calibration["host"],
                      source="measured-aa-calibration")
    result["conditions"] = calibration["conditions"]
    result["input_sha256"] = digest(data)
    if calibration["synthetic"]:
        result["status"] = "synthetic-fixture"
        result["reason"] = ("synthetic A/A pairs are schema/math fixtures, "
                            "not host evidence")
    return result


def preregistration_payload(contract: dict[str, Any]) -> dict[str, Any]:
    """The exact pre-registered fields covered by `manifest_sha256`."""
    section = contract.get(PREREGISTRATION_KEY)
    if not isinstance(section, dict):
        raise ValidationError(
            f"contract lacks the additive {PREREGISTRATION_KEY} section")
    scope = section.get("hash_scope")
    if (not isinstance(scope, list) or not scope
            or any(not isinstance(name, str) or not name for name in scope)
            or "manifest_sha256" in scope):
        raise ValidationError(
            f"{PREREGISTRATION_KEY}.hash_scope: expected a nonempty key list "
            "that excludes manifest_sha256")
    missing = [name for name in scope if name not in section]
    if missing:
        raise ValidationError(
            f"{PREREGISTRATION_KEY}.hash_scope: missing fields={missing}")
    return {name: section[name] for name in scope}


def preregistration_sha256(contract: dict[str, Any]) -> str:
    """SHA-256 over canonical JSON of the frozen manifest projection."""
    return digest(canonical(preregistration_payload(contract)))


def verify_preregistration(contract: dict[str, Any]) -> str:
    """Return the verified manifest digest or reject a drifted/missing pin."""
    section = contract.get(PREREGISTRATION_KEY)
    expected = preregistration_sha256(contract)
    pinned = section.get("manifest_sha256") if isinstance(section, dict) else None
    if pinned != expected:
        raise ValidationError(
            "pre-registration manifest hash mismatch: "
            f"pinned {pinned!r} actual {expected}")
    return expected


def expanded_order(frameworks: list[str], block: int, session: int) -> list[str]:
    mask = (1 << 64) - 1
    state = ((770 ^ ((block * 6364136223846793005) & mask))
             + session * 1442695040888963407) & 0xFFFFFFFF
    result = list(frameworks)
    for index in range(len(result) - 1, 0, -1):
        state = (1664525 * state + 1013904223) & 0xFFFFFFFF
        other = state % (index + 1)
        result[index], result[other] = result[other], result[index]
    return result


def w1_trace() -> bytes:
    records = []
    for tick in range(250):
        group = tick % 10
        records.extend([
            ["text", 4 * group, "" if tick % 5 == 0 else f" v{tick} "],
            ["toggle", 4 * group + 1],
            ["integer", 4 * group + 2, -1 if tick % 7 == 0 else tick % 101],
            ["choice", 4 * group + 3, tick % 3],
        ])
    for group in range(10):
        records.extend([["text", 4 * group, f" final{group} "],
                        ["integer", 4 * group + 2, group]])
    records.append(["focus", 0])
    records.extend(["tab", field] for field in range(1, 41))
    records.extend([["shift-tab", 39], ["resize", 960, 640],
                    ["resize", 1200, 800], ["save", 40]])
    return b"".join((json.dumps(record, separators=(",", ":"), ensure_ascii=False)
                     + "\n").encode("utf-8") for record in records)


def track(cell: dict[str, Any]) -> tuple[Any, ...]:
    config = cell.get("config", {})
    return tuple(cell.get(name) for name in ("scenario", "kpi", "statistic")) + tuple(
        config.get(name) for name in ("operation", "profile", "cache"))


def quantile(values: list[float], probability: float) -> float:
    ordered = sorted(values)
    position = (len(ordered) - 1) * probability
    lower = math.floor(position)
    fraction = position - lower
    return ordered[lower] * (1 - fraction) + ordered[math.ceil(position)] * fraction


def nearest_rank(values: list[float], probability: float) -> float:
    if not values:
        raise ValidationError("empty action samples")
    return sorted(values)[math.ceil(probability * len(values)) - 1]


def lifecycle_slope(values: list[float]) -> float:
    if len(values) != 100:
        raise ValidationError("lifecycle slope requires 100 quiescent cycle samples")
    center = (len(values) - 1) / 2
    mean = statistics.mean(values)
    return math.fsum((index - center) * (value - mean)
                     for index, value in enumerate(values)) / math.fsum(
                         (index - center) ** 2 for index in range(len(values)))


def paired_mde(pairs: list[tuple[float, float]], alpha: float = MDE_ALPHA,
               power: float = MDE_POWER) -> dict[str, Any]:
    """80%-power paired-design MDE from whole-block differences.

    Sensitivity statement only: inference remains the seeded paired
    randomization test. `relative` is filled by the caller that knows the
    comparator point estimate.
    """
    result: dict[str, Any] = {
        "method": MDE_METHOD, "alpha": alpha, "power": power,
        "blocks": len(pairs), "sd": None, "multiplier": None,
        "absolute": None, "relative": None, "reason": None,
    }
    if len(pairs) < 2:
        result["reason"] = "fewer than 2 paired blocks"
        return result
    differences = [left - right for left, right in pairs]
    sd = statistics.stdev(differences)
    if sd == 0:
        result["sd"] = 0.0
        result["reason"] = "zero standard deviation: no finite MDE"
        return result
    normal = statistics.NormalDist()
    multiplier = normal.inv_cdf(1 - alpha / 2) + normal.inv_cdf(power)
    result.update(sd=sd, multiplier=multiplier,
                  absolute=multiplier * sd / math.sqrt(len(pairs)))
    return result


def aa_noise(pairs: list[tuple[float, float]], host: dict[str, Any] | None = None,
             minimum: int = AA_MIN_PAIRS,
             source: str = "measured-aa-calibration",
             signed: bool = False) -> dict[str, Any]:
    """Per-host A/A null-pair noise from independent identical-condition pairs.

    The floor is the nearest-rank 95th percentile of absolute relative pair
    differences. Fewer than `minimum` valid pairs yields no numeric floor.
    """
    absolute: list[float] = []
    relative: list[float] = []
    skipped = 0
    for index, pair in enumerate(pairs):
        if not isinstance(pair, (list, tuple)) or len(pair) != 2:
            raise ValidationError(f"A/A pair {index}: expected a two-value tuple")
        left = number(pair[0], f"A/A pair {index} first", signed=signed)
        right = number(pair[1], f"A/A pair {index} second", signed=signed)
        midpoint = (left + right) / 2
        if midpoint <= 0:
            skipped += 1
            continue
        absolute.append(abs(left - right))
        relative.append(abs(left - right) / midpoint)
    result: dict[str, Any] = {
        "schema": "BENCH-001/aa-noise/1", "source": source,
        "relative_pair_difference": "|a-b|/((a+b)/2)",
        "pairs": len(relative), "required_pairs": minimum,
        "skipped_pairs": skipped, "host": host,
    }
    if len(relative) < minimum:
        result.update(
            status="insufficient-pairs", relative_p95=None,
            relative_median=None, relative_max=None, absolute_p95=None,
            reason=f"{len(relative)} valid pair(s) < {minimum} required; "
                   "no A/A noise floor is inferred")
        return result
    result.update(
        status="measured" if source == "measured-aa-calibration" else "proxy",
        relative_p95=nearest_rank(relative, 0.95),
        relative_median=statistics.median(relative),
        relative_max=max(relative),
        absolute_p95=nearest_rank(absolute, 0.95))
    return result


def within_cell_aa_pairs(attempts: list[dict[str, Any]],
                         session: str) -> list[tuple[float, float]]:
    """Null pairs from adjacent measured blocks of one identical configuration.

    This is a within-run repeatability proxy from the raw data, not a substitute
    for a pre-campaign A/A calibration measured on the scoring host.
    """
    values: dict[int, float] = {}
    for item in attempts:
        record = item.get("record", {})
        if (record.get("session") == session
                and record.get("status") == "measured" and not item.get("issues")):
            block = record.get("block")
            value = record.get("value")
            if type(block) is int and block >= 0 and isinstance(value, (int, float)):
                values[block] = float(value)
    return [(values[block], values[block + 1]) for block in sorted(values)
            if block % 2 == 0 and block + 1 in values]


def metrics(native_gui: float, comparator: float, kpi: dict[str, Any]) -> dict[str, Any]:
    delta = native_gui - comparator
    direction = kpi["direction"]
    benefit = comparator - native_gui if direction == "lower" else delta
    duration = kpi["id"] in {"startup", "visible_latency", "task",
                             "delivery_age", "reopen", "build"}
    return {
        "native-gui": native_gui, "comparator": comparator, "absolute_delta": delta,
        "signed_percent_delta": 100 * delta / comparator if comparator else None,
        "benefit": benefit if direction in {"lower", "higher"} else None,
        "relative_benefit": (benefit / comparator if comparator else None)
        if direction in {"lower", "higher"} else None,
        "speedup": comparator / native_gui if duration and native_gui else None,
        "undefined": ([ "percent: zero comparator" ] if not comparator else [])
        + ([ "speedup: zero native-gui duration" ] if duration and not native_gui else [])
        + ([ "speedup: not an equivalent-task duration" ] if not duration else []),
    }


def paired_statistics(pairs: list[tuple[float, float]], kpi: dict[str, Any],
                      policy: dict[str, Any]) -> dict[str, Any]:
    """Resample independent whole pairs, never actions or unpaired launches."""
    native_gui = statistics.median(pair[0] for pair in pairs)
    comparator = statistics.median(pair[1] for pair in pairs)
    point = metrics(native_gui, comparator, kpi)
    if kpi["direction"] == "exact":
        point.update(intervals={key: None for key in (
            "absolute_delta", "signed_percent_delta", "benefit", "relative_benefit", "speedup")},
                     p_value=None, randomization="not-applicable: deterministic bytes",
                     paired_blocks=len(pairs), mde=None)
        return point
    samples: dict[str, list[float]] = {
        key: [] for key in ("absolute_delta", "signed_percent_delta", "benefit",
                           "relative_benefit", "speedup")
    }
    rng = random.Random(policy["seed"])
    for _ in range(policy["bootstrap_resamples"]):
        selected = [pairs[rng.randrange(len(pairs))] for _ in pairs]
        result = metrics(statistics.median(p[0] for p in selected),
                         statistics.median(p[1] for p in selected), kpi)
        for key in samples:
            if result[key] is not None:
                samples[key].append(result[key])
    tail = (1 - policy["confidence"]) / 2
    point["intervals"] = {
        key: [quantile(values, tail), quantile(values, 1 - tail)]
        if len(values) == policy["bootstrap_resamples"] else None
        for key, values in samples.items()
    }
    differences = [left - right for left, right in pairs]
    observed = abs(math.fsum(differences))
    nonzero = [value for value in differences if value != 0]
    if len(nonzero) <= 16:
        flips = itertools.product((-1, 1), repeat=len(nonzero))
        trials = 1 << len(nonzero)
        method = "exact-sign-enumeration/add-one"
    else:
        rng = random.Random(policy["seed"])
        trials = policy["bootstrap_resamples"]
        flips = (tuple(rng.choice((-1, 1)) for _ in nonzero)
                 for _ in range(trials))
        method = "seeded-sign-flips/add-one"
    extreme = sum(abs(math.fsum(sign * value for sign, value in zip(flip, nonzero)))
                  >= observed for flip in flips)
    point["p_value"] = (extreme + 1) / (trials + 1)
    point["randomization"] = method
    point["paired_blocks"] = len(pairs)
    mde = paired_mde(pairs)
    if mde["absolute"] is not None and comparator:
        mde["relative"] = mde["absolute"] / comparator
    point["mde"] = mde
    return point


def holm(p_values: dict[str, float], alpha: float) -> dict[str, Any]:
    ordered = sorted(p_values, key=lambda key: (p_values[key], key))
    result = {}
    running = 0.0
    for index, key in enumerate(ordered):
        running = max(running, (len(ordered) - index) * p_values[key])
        adjusted = min(1.0, running)
        result[key] = {"adjusted_p": adjusted, "reject": adjusted <= alpha}
    return result


def practical(result: dict[str, Any], kpi: dict[str, Any]) -> str:
    if kpi["direction"] not in {"lower", "higher"}:
        return "descriptive" if kpi["direction"] == "exact" else "exploratory"
    if not result["comparator"]:
        return "inconclusive"
    absolute = kpi["absolute_floor"]
    relative = kpi["relative_floor"]
    margin = max(absolute, relative * result["comparator"])
    result["practical_margin"] = margin
    interval = result["intervals"]["benefit"]
    relative_interval = result["intervals"]["relative_benefit"]
    if interval is None or relative_interval is None:
        return "inconclusive"
    if absolute == 0:
        if relative_interval[0] > relative:
            return "win"
        if relative_interval[1] < -relative:
            return "loss"
        if relative_interval[0] >= -relative and relative_interval[1] <= relative:
            return "practical-equivalence"
        return "inconclusive"
    if interval[0] > margin and relative_interval[0] > relative:
        return "win"
    if interval[1] < -margin and relative_interval[1] < -relative:
        return "loss"
    if interval[0] >= -margin and interval[1] <= margin:
        return "practical-equivalence"
    return "inconclusive"


class Artifacts:
    def __init__(self, root: Path, manifest: Any):
        if not isinstance(manifest, dict):
            raise ValidationError("artifacts: expected checksum manifest")
        self.root = root.resolve()
        self.manifest = manifest
        self.cache: dict[str, bytes] = {}
        self.errors: dict[str, str] = {}
        for name in sorted(manifest):
            try:
                self.read(name)
            except ValidationError as error:
                self.errors[name] = str(error)

    def read(self, name: Any) -> bytes:
        text(name, "artifact reference")
        if name not in self.manifest:
            raise ValidationError(f"artifact not in immutable manifest: {name}")
        if name in self.cache:
            return self.cache[name]
        path = (self.root / name).resolve()
        if Path(name).is_absolute() or not path.is_relative_to(self.root):
            raise ValidationError(f"artifact escapes bundle: {name}")
        expected = self.manifest[name]
        if (not isinstance(expected, str) or len(expected) != 64
                or any(char not in "0123456789abcdef" for char in expected)):
            raise ValidationError(f"invalid SHA-256: {name}")
        try:
            data = path.read_bytes()
        except OSError as error:
            raise ValidationError(f"unreadable artifact {name}: {error}") from error
        if digest(data) != expected:
            raise ValidationError(f"artifact SHA-256 mismatch: {name}")
        self.cache[name] = data
        return data

    def json(self, name: Any) -> Any:
        try:
            return parse_json(self.read(name))
        except (ValueError, UnicodeError) as error:
            raise ValidationError(f"invalid JSON artifact {name}: {error}") from error


def parse_json(data: bytes) -> Any:
    def unique(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
        result: dict[str, Any] = {}
        for key, value in pairs:
            if key in result:
                raise ValidationError(f"duplicate JSON key: {key}")
            result[key] = value
        return result

    def invalid(value: str) -> None:
        raise ValidationError(f"nonfinite JSON constant: {value}")

    return json.loads(data, object_pairs_hook=unique, parse_constant=invalid)


def scenario_workload(scenario: str, contract: dict[str, Any]) -> str:
    base = scenario.split("/")[0]
    if base not in contract["workloads"] and base != "idle":
        raise ValidationError(f"unknown scenario: {scenario}")
    allowed = {entry["task"] for entry in contract["base_feasibility"]}
    allowed.update(f"W2-L/{entry['rows']}x{entry['columns']}/{entry['profile']}"
                   for entry in contract["grid_feasibility"])
    if scenario not in allowed or base == "W4":
        raise ValidationError(f"scenario is not frozen/scored: {scenario}")
    return base


def validate_cell(cell: Any, contract: dict[str, Any], artifacts: Artifacts) -> None:
    keys(cell, CELL, "cell")
    text(cell["id"], "cell.id")
    if cell["framework"] not in contract["frameworks"]:
        raise ValidationError("unknown framework")
    base = scenario_workload(cell["scenario"], contract)
    kpis = {kpi["id"]: kpi for kpi in contract["kpis"]}
    if cell["kpi"] not in kpis:
        raise ValidationError("unknown KPI")
    kpi = kpis[cell["kpi"]]
    if cell["unit"] != kpi["unit"] or cell["endpoint"] != kpi["endpoint"]:
        raise ValidationError("KPI unit/endpoint mismatch")
    if cell["statistic"] not in {"median", "p50", "p95", "p99", "exact", "slope"}:
        raise ValidationError("unknown launch estimator")
    if ((cell["kpi"] == "lifecycle_slope") != (cell["statistic"] == "slope")
            or (cell["kpi"] == "lifecycle_slope" and base != "W6")):
        raise ValidationError("lifecycle slope requires W6 cycle-curve estimator")
    if kpi["direction"] == "exact" and cell["statistic"] != "exact":
        raise ValidationError("shipping requires exact named artifact bytes")
    config = cell["config"]
    keys(config, CONFIG, "config")
    for name in ("geometry", "limits", "sampling"):
        if config[name] != contract[name]:
            raise ValidationError(f"frozen {name} mismatch")
    expected_workload = contract["workloads"].get(base, {"idle_s": 30})
    if config["workload"] != expected_workload:
        raise ValidationError("frozen workload mismatch")
    if config["seed"] != contract["seeds"].get(base):
        raise ValidationError("fixture seed mismatch")
    for name in ("operation", "profile", "cache"):
        text(config[name], f"config.{name}")
    if config["cache"] not in {"process-cold/warm-filesystem", "cold-cache", "offscreen"}:
        raise ValidationError("undeclared cache track")
    if base == "W2-L" and config["profile"] != cell["scenario"].split("/")[-1]:
        raise ValidationError("grid profile mismatch")
    keys(config["optimization"], {"opt_level", "lto", "codegen_units", "jobs",
                                  "incremental"}, "optimization")
    if config["optimization"] != {
            "opt_level": 3, "lto": False, "codegen_units": 16,
            "jobs": 4, "incremental": False}:
        raise ValidationError("optimization mismatch")
    for name in ("fixture", "trace", "oracle"):
        artifacts.read(config[name])
    trace_data = artifacts.read(config["trace"])
    try:
        records = [parse_json(line) for line in trace_data.splitlines()]
    except (ValueError, UnicodeError) as error:
        raise ValidationError(f"expanded trace is not JSONL: {error}") from error
    if (not records or not trace_data.endswith(b"\n")
            or any(not isinstance(record, list) or not record for record in records)):
        raise ValidationError("expanded trace requires nonempty semantic JSON-array records")
    if base == "W1" and config["operation"] == "full-trace" and trace_data != w1_trace():
        raise ValidationError("expanded W1 trace differs from frozen 1065 records")
    if (base == "W3" and config["operation"] == "loaded-probe"
            and len(records) != contract["workloads"]["W3"]["probes"]):
        raise ValidationError("loaded-probe trace must contain 240 probes")
    text(cell["renderer"], "renderer")
    if cell["renderer"] != cell["admitted_renderer"]:
        raise ValidationError("renderer differs from admitted manifest")
    provenance = cell["provenance"]
    keys(provenance, PROVENANCE, "provenance")
    commit = provenance["repo_commit"]
    if (not isinstance(commit, str) or len(commit) != 40
            or any(char not in "0123456789abcdef" for char in commit)):
        raise ValidationError("repo commit must be exact 40-character SHA")
    for name in ("tree", "source", "dependency_lock", "toolchain", "admission"):
        artifacts.read(provenance[name])
    for name in ("framework_version", "backend_version", "renderer_version",
                 "component", "release_date", "official_docs", "license"):
        text(provenance[name], f"provenance.{name}")
    if provenance["release_date"] > "2026-10-03":
        raise ValidationError("framework release exceeds freeze cutoff")
    admission = artifacts.json(provenance["admission"])
    keys(admission, {"framework", "renderer", "source", "dependency_lock",
                     "reviewers", "versions", "tauri"}, "admission")
    for name in ("framework", "renderer"):
        if admission[name] != cell[name]:
            raise ValidationError(f"admission {name} mismatch")
    for name in ("source", "dependency_lock"):
        if admission[name] != provenance[name]:
            raise ValidationError(f"admission {name} mismatch")
    keys(admission["versions"], VERSIONS, "admitted versions")
    if admission["versions"] != {name: provenance[name] for name in VERSIONS}:
        raise ValidationError("versions differ from independently admitted manifest")
    if admission["tauri"] != provenance["tauri"]:
        raise ValidationError("Tauri frontend/webview differs from admitted manifest")
    keys(admission["reviewers"],
         {"common_core", "native_ui", "licenses_versions",
          "resource_ownership", "independent_equivalence", "author"}, "reviewers")
    for role, identity in admission["reviewers"].items():
        text(identity, f"reviewer.{role}")
    if admission["reviewers"]["independent_equivalence"] == admission["reviewers"]["author"]:
        raise ValidationError("equivalence reviewer must not be adapter author")
    if cell["framework"] == "tauri":
        keys(provenance["tauri"],
             {"frontend", "cli", "plugins", "assets", "webview", "package_manager"},
             "tauri")
        for name in ("frontend", "plugins", "assets"):
            artifacts.read(provenance["tauri"][name])
        for name in ("cli", "webview", "package_manager"):
            text(provenance["tauri"][name], f"tauri.{name}")
    elif provenance["tauri"] is not None:
        raise ValidationError("Tauri provenance on non-Tauri cell")
    if not isinstance(cell["attempts"], list):
        raise ValidationError("attempts: expected list")
    if (base in {"W5", "W6"} and cell["framework"] not in {"native-gui", "tauri"}
            and any(attempt.get("status") != "not-run" for attempt in cell["attempts"])):
        raise ValidationError("W5/W6 other frameworks must remain explicit optional not-run cells")


def validate_attempt(attempt: Any, cell: dict[str, Any],
                     artifacts: Artifacts, contract: dict[str, Any]) -> list[str]:
    keys(attempt, ATTEMPT, "attempt")
    text(attempt["run_id"], "run_id")
    integer(attempt["block"], "block")
    if attempt["status"] not in contract["statuses"]:
        raise ValidationError("unknown attempt status")
    for flag in ("complete", "oracle_pass", "visible_pass", "censored"):
        if type(attempt[flag]) is not bool:
            raise ValidationError(f"{flag}: expected boolean")
    if attempt["censored"]:
        number(attempt["censor_boundary"], "censor boundary")
        if attempt["status"] != "failed":
            raise ValidationError("right-censored attempt must be failed")
    elif attempt["censor_boundary"] is not None:
        raise ValidationError("uncensored attempt has censor boundary")
    if attempt["status"] != "measured":
        text(attempt["reason"], "non-measured reason")
        if attempt["value"] is not None:
            raise ValidationError("non-measured KPI must be null, never boundary/zero")
        evidence = artifacts.json(attempt["raw"])
        failure_keys = {"run_id", "session", "block", "status", "reason",
                        "censored", "censor_boundary"}
        keys(evidence, failure_keys, "non-measured raw evidence")
        if evidence != {name: attempt[name] for name in failure_keys}:
            raise ValidationError("non-measured raw evidence disagrees with status/censoring")
        return [f"{attempt['status']}: {attempt['reason']}"]
    if attempt["reason"] is not None:
        raise ValidationError("measured attempt has failure reason")
    value = number(attempt["value"], "KPI value",
                   1 if cell["kpi"] == "miss_rate" else None,
                   signed=cell["kpi"] == "lifecycle_slope")
    base = cell["scenario"].split("/")[0]
    ceiling_seconds = None
    if cell["kpi"] == "startup":
        ceiling_seconds = contract["limits"]["startup_s"]
    elif cell["kpi"] == "build":
        ceiling_seconds = contract["limits"]["build_s"]
    elif cell["kpi"] == "reopen" and base == "W6":
        ceiling_seconds = contract["workloads"]["W6"]["use_timeout_s"]
    elif cell["kpi"] == "task":
        workload = contract["workloads"].get(base, {})
        ceiling_seconds = workload.get("timeout_s")
        if base in {"W3", "W5"}:
            ceiling_seconds = workload["offered_s"] + workload["drain_s"]
    if ceiling_seconds is not None:
        ceiling = ceiling_seconds * (1000 if cell["unit"] == "ms" else 1)
        if value > ceiling:
            raise ValidationError("measured duration exceeds frozen ceiling; require failed/censored evidence")
    if not all(attempt[name] for name in ("complete", "oracle_pass", "visible_pass")):
        raise ValidationError("incomplete/incorrect/invisible measured attempt")
    utc(attempt["started_utc"], "attempt.started_utc")
    times = attempt["timestamps"]
    keys(times, {"start_ns", "end_ns"}, "timestamps")
    if integer(times["end_ns"], "end_ns") < integer(times["start_ns"], "start_ns"):
        raise ValidationError("nonmonotonic raw timestamps")
    counts = attempt["counts"]
    keys(counts, {"input", "accepted", "applied", "visible", "expected"}, "counts")
    for name, count in counts.items():
        integer(count, f"counts.{name}", 1)
    if len(set(counts.values())) != 1:
        raise ValidationError("incomplete input/accepted/applied/visible counts")
    trace_count = len(artifacts.read(cell["config"]["trace"]).splitlines())
    if counts["expected"] != trace_count:
        raise ValidationError("semantic count differs from expanded trace")
    integer(attempt["sample_count"], "sample_count", 1)
    if (cell["scenario"].startswith("W3/")
            and cell["config"]["operation"] == "loaded-probe"
            and attempt["sample_count"] != contract["workloads"]["W3"]["probes"]):
        raise ValidationError("loaded-probe sample count differs from frozen 240 observations")
    if integer(attempt["loss"], "loss") != 0:
        raise ValidationError("lost work")
    if integer(attempt["queue_peak"], "queue_peak") > contract["limits"]["queue_batches"]:
        raise ValidationError("queue bound exceeded")
    oracle = artifacts.json(attempt["oracle"])
    keys(oracle, {"expected_sha256", "actual_sha256", "pass"}, "oracle evidence")
    if (oracle["pass"] is not True
            or oracle["actual_sha256"] != artifacts.manifest[cell["config"]["oracle"]]
            or oracle["expected_sha256"] != oracle["actual_sha256"]):
        raise ValidationError("oracle evidence mismatch")
    artifacts.read(attempt["checkpoint"])
    ownership = artifacts.json(attempt["ownership"])
    keys(ownership, {"verified", "processes", "services", "counter_semantics",
                     "unresolved", "double_counted"}, "ownership")
    if (ownership["verified"] is not True or ownership["unresolved"]
            or ownership["double_counted"] or not ownership["processes"]):
        raise ValidationError("unresolved/double-counted resource attribution")
    text(ownership["counter_semantics"], "OS counter semantics")
    for process in ownership["processes"] + ownership["services"]:
        keys(process, {"pid", "created", "role"}, "owned process")
        integer(process["pid"], "pid", 1)
        text(process["created"], "process creation identity")
        text(process["role"], "process role")
    raw = artifacts.json(attempt["raw"])
    keys(raw, {"run_id", "session", "block", "framework", "scenario", "kpi",
               "unit", "endpoint", "sample_ids", "samples", "summary",
               "peak_memory_bytes", "disk_bytes", "order_position", "runtime",
               "host_id", "config_sha256"},
         "raw samples")
    if raw["run_id"] != attempt["run_id"]:
        raise ValidationError("raw run identity mismatch")
    for name in ("session", "block"):
        if raw[name] != attempt[name]:
            raise ValidationError(f"raw {name} identity mismatch")
    for name in ("framework", "scenario", "kpi", "unit", "endpoint"):
        if raw[name] != cell[name]:
            raise ValidationError(f"raw {name} identity mismatch")
    expected_runtime = {name: cell["provenance"][name] for name in (
        "framework_version", "backend_version", "renderer_version")}
    expected_runtime["renderer"] = cell["renderer"]
    expected_runtime["webview"] = (cell["provenance"]["tauri"]["webview"]
                                   if cell["framework"] == "tauri" else None)
    if raw["runtime"] != expected_runtime:
        raise ValidationError("observed runtime/renderer/webview differs from admitted cell")
    if raw["config_sha256"] != digest(canonical(cell["config"])):
        raise ValidationError("raw configuration/fixture identity mismatch")
    if (number(raw["peak_memory_bytes"], "peak memory") > contract["limits"]["memory_bytes"]
            or number(raw["disk_bytes"], "disk") > contract["limits"]["disk_bytes"]):
        raise ValidationError("resource ceiling exceeded")
    if not isinstance(raw["samples"], list):
        raise ValidationError("raw samples must be an array")
    if len(raw["samples"]) != attempt["sample_count"]:
        raise ValidationError("raw sample count mismatch")
    if raw["sample_ids"] != list(range(attempt["sample_count"])):
        raise ValidationError("incomplete/duplicate action sample identities")
    for sample_id in raw["sample_ids"]:
        integer(sample_id, "action sample ID")
    samples = [number(item, "raw sample") for item in raw["samples"]]
    if cell["kpi"] in {"memory", "lifecycle_slope"} and max(samples) > raw["peak_memory_bytes"]:
        raise ValidationError("retained/resident samples exceed declared group memory peak")
    if cell["statistic"] in {"p50", "p95", "p99"}:
        summary = nearest_rank(samples, int(cell["statistic"][1:]) / 100)
    elif cell["statistic"] == "slope":
        summary = lifecycle_slope(samples)
    elif cell["statistic"] == "exact":
        if len(samples) != 1:
            raise ValidationError("exact shipping bytes require one artifact")
        summary = samples[0]
    else:
        summary = statistics.median(samples)
    if value != summary or number(raw["summary"], "raw summary",
                                  signed=cell["kpi"] == "lifecycle_slope") != summary:
        raise ValidationError("summary not derived from immutable samples")
    if (cell["kpi"] in {"startup", "task", "reopen", "build"}
            and cell["statistic"] == "median" and attempt["sample_count"] == 1):
        elapsed = (times["end_ns"] - times["start_ns"]) / (
            1e9 if cell["unit"] == "s" else 1e6)
        if not math.isclose(value, elapsed, rel_tol=1e-12, abs_tol=1e-9):
            raise ValidationError("duration differs from raw endpoint timestamps")
    calibration = artifacts.json(attempt["calibration"])
    keys(calibration, {"method", "error_ms", "resolution_ms", "overhead_fraction",
                       "warmup_launches", "real_display"}, "calibration")
    error = number(calibration["error_ms"], "observer error")
    resolution = number(calibration["resolution_ms"], "observer resolution")
    overhead = number(calibration["overhead_fraction"], "observer overhead")
    issues = []
    if overhead > contract["sampling"]["observer_max_overhead_fraction"]:
        issues.append("observer overhead exceeds 1%")
    if error > contract["sampling"]["observer_max_error_ms"]:
        issues.append("clock/observer error exceeds 1 ms")
    if (calibration["method"] not in {"compositor-confirmed", "external-changed-region"}
            or calibration["real_display"] is not True):
        issues.append("presentation observation unresolved/offscreen")
    if calibration["warmup_launches"] != contract["sampling"]["warmup_launches"]:
        issues.append("warmup policy mismatch")
    if cell["statistic"] in {"p95", "p99"}:
        tail = 100 - int(cell["statistic"][1:])
        if attempt["sample_count"] < 1000 or attempt["sample_count"] * tail < 1000:
            issues.append("tail is exploratory: inadequate per-launch observations")
    if resolution == 0:
        issues.append("observer resolution must be positive")
    return issues


def generate(bundle: dict[str, Any], root: Path,
             contract: dict[str, Any], input_hash: str,
             aa_calibration: dict[str, Any] | None = None) -> dict[str, Any]:
    keys(bundle, {"schema", "synthetic", "contract_id", "contract_hashes",
                  "artifacts", "host", "sessions", "commands", "cells"}, "bundle")
    if bundle["schema"] != "BENCH-005/report-input/1":
        raise ValidationError("unknown reporting-local input schema")
    if type(bundle["synthetic"]) is not bool:
        raise ValidationError("synthetic: expected boolean")
    global_issues = []
    if bundle["contract_id"] != CONTRACT_ID or bundle["contract_hashes"] != FROZEN_HASHES:
        global_issues.append("contract identity/hash provenance mismatch")
    manifest_hash = None
    try:
        manifest_hash = verify_preregistration(contract)
    except ValidationError as error:
        global_issues.append(str(error))
    artifacts = Artifacts(root, bundle["artifacts"])
    global_issues.extend(artifacts.errors[name] for name in sorted(artifacts.errors))
    keys(bundle["host"], HOST, "host")
    for name, value in bundle["host"].items():
        if name in {"ram_bytes", "refresh_hz", "scale"}:
            if number(value, f"host.{name}") == 0:
                raise ValidationError(f"host.{name}: must be positive")
        elif name == "font":
            artifacts.read(value)
        else:
            text(value, f"host.{name}")
    keys(bundle["commands"], {"build", "replay", "analyze"}, "commands")
    for name, command in bundle["commands"].items():
        text(command, f"commands.{name}")
    if not isinstance(bundle["sessions"], list) or not isinstance(bundle["cells"], list):
        raise ValidationError("sessions/cells must be arrays")
    sessions = {}
    dates = set()
    ordinals = set()
    for session in bundle["sessions"]:
        keys(session, {"id", "ordinal", "started_utc", "orders", "pair_orders"}, "session")
        text(session["id"], "session.id")
        utc(session["started_utc"], "session.started_utc")
        ordinal = integer(session["ordinal"], "session.ordinal")
        if session["id"] in sessions or ordinal in ordinals:
            raise ValidationError("duplicate session identity/ordinal")
        sessions[session["id"]] = session
        ordinals.add(ordinal)
        dates.add(session["started_utc"])
        for name, frameworks in (("orders", contract["frameworks"]),
                                 ("pair_orders", ["native-gui", "tauri"])):
            expected = [expanded_order(frameworks, block, ordinal)
                        for block in range(contract["sampling"]["blocks"])]
            if session[name] != expected:
                global_issues.append(f"{session['id']}: expanded {name} mismatch")
    if (len(sessions) != contract["sampling"]["sessions"]
            or len(dates) != contract["sampling"]["sessions"] or ordinals != {0, 1}):
        global_issues.append("requires two distinct sessions, ordinals 0 and 1")
    cells = {}
    details = []
    run_ids: set[str] = set()
    for cell in bundle["cells"]:
        keys(cell, CELL, "cell")
        for name in ("id", "framework", "scenario", "kpi", "statistic"):
            text(cell[name], f"cell.{name}")
        keys(cell["config"], CONFIG, "config")
        for name in ("operation", "profile", "cache"):
            text(cell["config"][name], f"config.{name}")
        issues: list[str] = []
        records = []
        try:
            validate_cell(cell, contract, artifacts)
        except ValidationError as error:
            issues.append(str(error))
        if not isinstance(cell, dict):
            raise ValidationError("cell is not an object")
        identity = track(cell) + (cell.get("framework"),)
        if identity in cells:
            raise ValidationError(f"duplicate cell identity: {identity}")
        if any(detail["id"] == cell["id"] for detail in details):
            raise ValidationError(f"duplicate cell ID: {cell['id']}")
        counts: Counter[str] = Counter()
        censored = 0
        invalid_count = 0
        seen_pairs = set()
        for attempt in cell.get("attempts", []):
            attempt_issues = []
            try:
                attempt_issues = validate_attempt(attempt, cell, artifacts, contract)
                pair_id = (attempt["session"], attempt["block"])
                if (pair_id in seen_pairs or attempt["run_id"] in run_ids
                        or attempt["session"] not in sessions
                        or attempt["block"] >= contract["sampling"]["blocks"]):
                    raise ValidationError("duplicate/unknown run/session/block identity")
                if attempt["status"] == "measured":
                    session = sessions[attempt["session"]]
                    order_key = "pair_orders" if cell["scenario"].split("/")[0] in {
                        "W5", "W6"} else "orders"
                    order = session[order_key][attempt["block"]]
                    raw = artifacts.json(attempt["raw"])
                    if raw["host_id"] != bundle["host"]["id"]:
                        raise ValidationError("raw host identity mismatch")
                    if cell["framework"] not in order or raw["order_position"] != order.index(
                            cell["framework"]):
                        raise ValidationError("recorded launch order differs from frozen paired order")
                seen_pairs.add(pair_id)
                run_ids.add(attempt["run_id"])
            except (ValidationError, KeyError) as error:
                attempt_issues.append(str(error))
                invalid_count += 1
                issues.append(f"invalid attempt {attempt.get('run_id')}: {error}")
            status = attempt.get("status", "invalid")
            counts[status] += 1
            censored += attempt.get("censored") is True
            records.append({"record": attempt, "issues": attempt_issues})
        expected_count = contract["sampling"]["blocks"] * contract["sampling"]["sessions"]
        missing = max(0, expected_count - len(seen_pairs))
        detail = {"id": cell.get("id"), "identity": list(identity),
                  "issues": issues, "counts": dict(sorted(counts.items())),
                  "censored_count": censored, "missing_count": missing,
                  "validation_invalid_count": invalid_count,
                  "attempts": records, "cell": cell}
        cells[identity] = detail
        details.append(detail)
    comparisons = []
    # Include the entire frozen headline family, even when no cell was supplied.
    slots = set(SLOTS)
    slots.update(identity[:6] for identity in cells)
    for scenario, kpi_id, statistic, operation, profile, cache in sorted(slots):
        kpi = next((k for k in contract["kpis"] if k["id"] == kpi_id), None)
        for comparator in contract["frameworks"][1:]:
            identity = (scenario, kpi_id, statistic, operation, profile, cache)
            left = cells.get(identity + ("native-gui",))
            right = cells.get(identity + (comparator,))
            for session_id in sorted(sessions):
                identifier = ":".join((*identity, comparator, session_id))
                reasons = list(global_issues)
                row = {"id": identifier, "scenario": scenario, "kpi": kpi_id,
                       "statistic": statistic, "comparator": comparator,
                       "operation": operation, "profile": profile, "cache": cache,
                       "session": session_id, "family": "primary"
                       if identity in SLOTS else "exploratory",
                       "reasons": reasons, "statistics": None,
                       "mde": None, "aa_noise": None,
                       "practical": None, "verdict": "unscorable", "claim": False}
                comparisons.append(row)
                if not left or not right or kpi is None:
                    reasons.append("missing native-gui/comparator cell")
                    continue
                reasons.extend(left["issues"] + right["issues"])
                if left["cell"].get("config") != right["cell"].get("config"):
                    reasons.append("unequal workload/fixture/trace/profile/cache/optimization")
                if (left["cell"]["provenance"].get("component")
                        != right["cell"]["provenance"].get("component")):
                    reasons.append("component-backed and minimal tracks cannot be mixed")
                if left["cell"].get("config", {}).get("cache") != "process-cold/warm-filesystem":
                    reasons.append("diagnostic cache track, not primary")
                paired = []
                for detail in (left, right):
                    entries = {item["record"].get("block"): item
                               for item in detail["attempts"]
                               if item["record"].get("session") == session_id}
                    paired.append(entries)
                    for item in detail["attempts"]:
                        if item["record"].get("session") != session_id:
                            continue
                        reasons.extend(item["issues"])
                        if item["record"].get("status") != "measured":
                            reasons.append("non-measured/failed attempt retained")
                expected = set(range(contract["sampling"]["blocks"]))
                if any(set(entries) != expected for entries in paired):
                    reasons.append("inadequate independent paired blocks")
                fatal_reasons = [reason for reason in reasons
                                 if not reason.startswith("tail is exploratory:")]
                if fatal_reasons:
                    continue
                pairs = [(paired[0][block]["record"]["value"],
                          paired[1][block]["record"]["value"])
                         for block in sorted(expected)]
                result = paired_statistics(pairs, kpi, contract["sampling"])
                row["statistics"] = result
                row["mde"] = result.get("mde")
                row["aa_noise"] = aa_noise(
                    within_cell_aa_pairs(left["attempts"], session_id)
                    + within_cell_aa_pairs(right["attempts"], session_id),
                    host=bundle["host"],
                    source="within-cell-adjacent-block-proxy",
                    signed=kpi_id == "lifecycle_slope")
                row["practical"] = practical(result, kpi)
                if kpi["unit"] == "ms":
                    resolution = max(
                        artifacts.json(item["record"]["calibration"])["resolution_ms"]
                        for entries in paired for item in entries.values())
                    effect = abs(result["absolute_delta"])
                    if effect and resolution >= effect:
                        reasons.append("observer resolution not finer than claimed effect")
                row["verdict"] = "exploratory" if reasons else "inconclusive"
    for session_id in sessions:
        family = {row["id"]: row["statistics"]["p_value"]
                  if row["statistics"] and not row["reasons"] else 1.0
                  for row in comparisons
                  if row["session"] == session_id and row["family"] == "primary"}
        corrections = holm(family, contract["sampling"]["holm_alpha"])
        for row in comparisons:
            if row["id"] in corrections:
                row["holm"] = corrections[row["id"]]
    for row in comparisons:
        peers = [other for other in comparisons if all(
            other[key] == row[key] for key in (
                "scenario", "kpi", "statistic", "operation", "profile", "cache", "comparator"))]
        candidate = row["practical"]
        if row["statistics"] and not row["reasons"]:
            row["verdict"] = candidate if candidate in {"exploratory", "descriptive"} else "inconclusive"
        gate = (candidate in {"win", "loss", "practical-equivalence"}
                and len(peers) == contract["sampling"]["sessions"]
                and not global_issues and row["family"] == "primary"
                and all(not peer["reasons"] and peer["practical"] == candidate
                        and (candidate == "practical-equivalence"
                             or peer.get("holm", {}).get("reject", False))
                        for peer in peers))
        if gate:
            row["verdict"] = candidate
            row["claim"] = not bundle["synthetic"]
        if bundle["synthetic"]:
            row["claim"] = False
    feasibility = []
    scenarios = [entry["task"] for entry in contract["base_feasibility"]]
    scenarios.extend(f"W2-L/{entry['rows']}x{entry['columns']}/{entry['profile']}"
                     for entry in contract["grid_feasibility"])
    for scenario in scenarios:
        for framework in contract["frameworks"]:
            available = [detail for identity, detail in cells.items()
                         if identity[0] == scenario and identity[6] == framework]
            feasibility.append({
                "scenario": scenario, "framework": framework,
                "cells": [detail["id"] for detail in available],
                "reason": None if available else "missing artifact; no evidence inferred",
            })
    for detail in details:
        del detail["cell"]
    analysis_calibration = aa_calibration or {
        "schema": "BENCH-001/aa-noise/1", "source": "none",
        "status": "unmeasured", "pairs": 0, "required_pairs": AA_MIN_PAIRS,
        "host": bundle["host"]["id"],
        "reason": "no pre-campaign A/A calibration file supplied; no A/A "
                  "noise floor is inferred",
    }
    return {
        "schema": "BENCH-005/report/1", "contract_id": CONTRACT_ID,
        "generator_sha256": digest(Path(__file__).read_bytes()),
        "contract_hashes": FROZEN_HASHES, "input_sha256": input_hash,
        "analysis": {
            "preregistration_schema": PREREGISTRATION_SCHEMA,
            "preregistration_sha256": manifest_hash,
            "preregistration_verified": manifest_hash is not None,
            "mde": {
                "method": MDE_METHOD, "alpha": MDE_ALPHA, "power": MDE_POWER,
                "multiplier": (statistics.NormalDist().inv_cdf(1 - MDE_ALPHA / 2)
                               + statistics.NormalDist().inv_cdf(MDE_POWER)),
                "formula": "MDE_absolute = multiplier * sd(block differences) "
                           "/ sqrt(blocks); MDE_relative = MDE_absolute / comparator",
                "statement": "At 30 paired blocks, alpha 0.05 and power 0.80 the "
                             "design detects 0.5115 * sd; effects below the "
                             "computed MDE are not distinguishable from noise.",
            },
            "aa_calibration": analysis_calibration,
        },
        "synthetic": bundle["synthetic"], "publishable": False,
        "evidence_boundary": "Synthetic conformance only; not performance evidence."
        if bundle["synthetic"] else
        "Validated submitted artifacts, not independent reproduction or publication approval.",
        "global_issues": global_issues, "host": bundle["host"],
        "commands": bundle["commands"], "artifacts": bundle["artifacts"],
        "policy": contract["sampling"], "cells": sorted(details, key=lambda x: str(x["id"])),
        "feasibility": feasibility, "comparisons": comparisons,
        "family_policy": "30 predeclared primary tests per OS/session; absent tests use p=1. "
        "No exploratory-family correction or headline authorization is inferred.",
        "winner": None,
    }


def markdown(report: dict[str, Any]) -> bytes:
    def escape(value: Any) -> str:
        return str(value).replace("|", "\\|").replace("\n", " ")

    def display(value: Any) -> str:
        return "undefined" if value is None else f"{value:.8g}"

    lines = ["# BENCH-005 generated report", "", report["evidence_boundary"], "",
             f"Input SHA-256: `{report['input_sha256']}`",
             f"Contract: `{CONTRACT_ID}`", "", "No framework-wide winner is computed.",
             "", "## Validation", ""]
    lines.extend(f"- {escape(issue)}" for issue in report["global_issues"])
    analysis = report.get("analysis") or {}
    calibration = analysis.get("aa_calibration") or {}
    mde = analysis.get("mde") or {}
    lines.extend([
        "", "## Analysis calibration", "",
        f"- Pre-registration: `{escape(analysis.get('preregistration_schema'))}` "
        f"sha256 `{escape(analysis.get('preregistration_sha256'))}` "
        f"verified={analysis.get('preregistration_verified')}",
        f"- MDE: {escape(mde.get('method'))} alpha={mde.get('alpha')} "
        f"power={mde.get('power')} multiplier={display(mde.get('multiplier'))}",
        f"- A/A noise: status={escape(calibration.get('status'))} "
        f"pairs={calibration.get('pairs')} "
        f"required={calibration.get('required_pairs')} "
        f"relative p95={display(calibration.get('relative_p95'))} "
        f"source={escape(calibration.get('source'))}",
    ])
    if calibration.get("reason"):
        lines.append(f"- A/A note: {escape(calibration['reason'])}")
    lines.extend(["", "## Comparisons", "",
                  "| Scenario / KPI / operation / session | Comparator | N-C | Signed % | Duration speedup | Benefit 95% CI | Holm p | Verdict | Reasons |",
                  "|---|---|---:|---:|---:|---|---:|---|---|"])
    for row in report["comparisons"]:
        stats = row["statistics"] or {}
        lines.append("| " + " | ".join([
            escape(f"{row['scenario']} / {row['kpi']} / {row['operation']} / {row['session']}"),
            escape(row["comparator"]), display(stats.get("absolute_delta")),
            display(stats.get("signed_percent_delta")), display(stats.get("speedup")),
            escape(stats.get("intervals", {}).get("benefit")),
            display(row.get("holm", {}).get("adjusted_p")),
            escape(row["verdict"]), escape("; ".join(row["reasons"]))]) + " |")
        if stats:
            lines.append("")
            mde_row = row.get("mde") or {}
            noise_row = row.get("aa_noise") or {}
            lines.append(f"Paired intervals for `{escape(row['id'])}`: "
                         f"`{json.dumps(stats['intervals'], sort_keys=True)}`; "
                         f"p={stats['p_value']}; practical margin={stats.get('practical_margin')}; "
                         f"MDE={display(mde_row.get('absolute'))} "
                         f"(relative {display(mde_row.get('relative'))}); "
                         f"A/A relative p95={display(noise_row.get('relative_p95'))} "
                         f"({escape(noise_row.get('status'))}).")
            lines.append("")
    lines.extend(["", "## Attempts (failures are retained)", ""])
    for cell in report["cells"]:
        lines.append(f"- {escape(cell['id'])}: statuses={json.dumps(cell['counts'], sort_keys=True)}; "
                     f"missing={cell['missing_count']}; censored={cell['censored_count']}; "
                     f"validation-invalid={cell['validation_invalid_count']}; "
                     f"issues={escape('; '.join(cell['issues']))}")
        for item in cell["attempts"]:
            if item["issues"]:
                lines.append(f"  - {escape(item['record'].get('run_id'))}: "
                             f"{escape('; '.join(item['issues']))}")
    lines.extend(["", "## Feasibility / missing cells", ""])
    for cell in report["feasibility"]:
        lines.append(f"- {escape(cell['scenario'])} / {escape(cell['framework'])}: "
                     f"{escape(cell['reason'] or ', '.join(cell['cells']))}")
    lines.extend(["", "## Immutable provenance", ""])
    for name, checksum in sorted(report["artifacts"].items()):
        from urllib.parse import quote

        lines.append(f"- [{escape(name)}]({quote(name)}): `{checksum}`")
    lines.extend(["", report["family_policy"], ""])
    return "\n".join(lines).encode("utf-8")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path)
    parser.add_argument("--json", type=Path)
    parser.add_argument("--markdown", type=Path)
    parser.add_argument("--contract-dir", type=Path,
                        default=ROOT / "docs/prds/competitive-task-benchmarks")
    parser.add_argument("--aa-input", type=Path,
                        help="dedicated A/A null-pair calibration JSON for the "
                             "bundle host (>=20 measured pairs); without it the "
                             "report records an unmeasured noise floor")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check-contract", action="store_true",
                      help="verify the FROZEN_HASHES pins against the contract on "
                           "disk and exit; no report is generated")
    mode.add_argument("--print-hashes", action="store_true",
                      help="print the paste-ready FROZEN_HASHES block for the "
                           "contract on disk and exit (the re-pin step)")
    args = parser.parse_args(argv)
    try:
        if args.check_contract or args.print_hashes:
            if args.print_hashes:
                print(frozen_hashes_block(args.contract_dir))
                return 0
            load_contract(args.contract_dir)
            print(f"frozen contract pins OK: {len(FROZEN_HASHES)} file(s) in "
                  f"{args.contract_dir}")
            return 0
        if args.input is None or args.json is None or args.markdown is None:
            parser.error("--input, --json and --markdown are required unless "
                         "--check-contract or --print-hashes is used")
        paths = [args.input.resolve(), args.json.resolve(), args.markdown.resolve()]
        if len(set(paths)) != 3:
            raise ValidationError("input and output paths must be distinct")
        data = args.input.read_bytes()
        bundle = parse_json(data)
        contract = load_contract(args.contract_dir)
        calibration = (load_aa_calibration(args.aa_input, bundle["host"])
                       if args.aa_input is not None else None)
        report = generate(bundle, args.input.parent, contract, digest(data),
                          calibration)
        for output in paths[1:]:
            if output.exists():
                raise ValidationError(f"refusing to overwrite immutable output: {output}")
        with args.json.open("xb") as output:
            output.write(canonical(report))
        with args.markdown.open("xb") as output:
            output.write(markdown(report))
    except (ValidationError, OSError, ValueError, KeyError, TypeError) as error:
        print(f"BENCH-005 rejected: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
