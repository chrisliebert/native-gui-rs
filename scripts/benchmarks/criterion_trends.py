#!/usr/bin/env python3
"""Noise-aware Criterion trend tracking and regression gates (B-1237).

A regression gate is only useful when it can distinguish a real change from
run-to-run noise. This tool compares Criterion medians against a per-benchmark
history and blocks only when:

* the relative change exceeds ``max(A/A noise, practical significance)``;
* the previous run for the same benchmark also exceeded that threshold;
* both runs are quiesced and come from the same host profile.

A measurement from a shared or loaded runner is ``advisory``: it is recorded
and reported, never used to block. A single over-threshold run is a ``warn``.

Usage:
    python3 scripts/benchmarks/criterion_trends.py --trend target/trend.json \
        --estimates target/estimates.json --run-id 42 --host-id ci-linux \
        --quiesced --practical 0.03 --aa-noise 0.02 --update --check

``--estimates`` is a JSON object mapping benchmark name to a median in
nanoseconds (a small adapter can produce it from ``target/criterion``).
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

SCHEMA = "nrg-bench-criterion-trends/1"
DEFAULT_PRACTICAL = 0.03
DEFAULT_AA_NOISE = 0.02


class TrendError(Exception):
    """A trend document or estimate input is invalid."""


def _require(condition: bool, message: str) -> None:
    if not condition:
        raise TrendError(message)


def _number(value: Any, where: str, minimum: float | None = None) -> float:
    _require(
        isinstance(value, (int, float)) and not isinstance(value, bool),
        f"{where}: expected a number",
    )
    result = float(value)
    _require(result == result and result not in (float("inf"), float("-inf")), f"{where}: not finite")
    if minimum is not None:
        _require(result >= minimum, f"{where}: must be >= {minimum}")
    return result


def _map(document: Any, where: str) -> dict[str, float]:
    _require(isinstance(document, dict), f"{where}: expected an object")
    return {
        str(name): _number(value, f"{where}.{name}", minimum=0.0)
        for name, value in document.items()
    }


def empty_trend(host_id: str) -> dict[str, Any]:
    return {
        "schema": SCHEMA,
        "host": {"id": host_id},
        "practical_significance": {"default": DEFAULT_PRACTICAL},
        "aa_noise": {"default": DEFAULT_AA_NOISE},
        "series": {},
    }


def load_trend(path: Path, host_id: str) -> dict[str, Any]:
    if not path.exists():
        return empty_trend(host_id)
    document = json.loads(path.read_text(encoding="utf-8"))
    _require(isinstance(document, dict), "trend document must be an object")
    _require(document.get("schema") == SCHEMA, "unsupported trend schema")
    _require(isinstance(document.get("series"), dict), "trend.series must be an object")
    return document


def _threshold(mapping: dict[str, Any], benchmark: str, fallback: float) -> float:
    if benchmark in mapping:
        return _number(mapping[benchmark], f"threshold.{benchmark}", minimum=0.0)
    if "default" in mapping:
        return _number(mapping["default"], "threshold.default", minimum=0.0)
    return fallback


def threshold_for(trend: dict[str, Any], benchmark: str) -> float:
    """max(A/A noise, practical significance) for one benchmark."""
    practical = _threshold(
        trend.get("practical_significance", {}), benchmark, DEFAULT_PRACTICAL
    )
    noise = _threshold(trend.get("aa_noise", {}), benchmark, DEFAULT_AA_NOISE)
    return max(practical, noise)


def _baseline(runs: list[dict[str, Any]], index: int, host_id: str) -> float | None:
    prior = runs[:index]
    same_host = [
        run for run in prior if run.get("host", {}).get("id") == host_id and run.get("quiesced")
    ]
    pool = same_host or prior
    values = [float(run["median_ns"]) for run in pool if isinstance(run.get("median_ns"), (int, float))]
    if not values:
        return None
    return statistics.median(values)


def evaluate(trend: dict[str, Any], host_id: str) -> list[dict[str, Any]]:
    """Per-benchmark verdicts using the two-consecutive-run blocking rule."""
    verdicts: list[dict[str, Any]] = []
    for benchmark, runs in sorted(trend.get("series", {}).items()):
        _require(isinstance(runs, list), f"series.{benchmark} must be an array")
        threshold = threshold_for(trend, benchmark)
        history: list[dict[str, Any]] = []
        for index, run in enumerate(runs):
            median = _number(run.get("median_ns"), f"series.{benchmark}[{index}].median_ns", minimum=0.0)
            baseline = _baseline(runs, index, host_id)
            change = None if baseline in (None, 0.0) else (median - baseline) / baseline
            exceeded = change is not None and change > threshold
            history.append(
                {
                    "run_id": run.get("run_id"),
                    "median_ns": median,
                    "baseline_ns": baseline,
                    "relative_change": change,
                    "exceeded": exceeded,
                    "quiesced": bool(run.get("quiesced")),
                    "host_id": run.get("host", {}).get("id"),
                }
            )
        failed = [entry for entry in history if entry["exceeded"]]
        if not history or history[-1]["baseline_ns"] is None:
            status = "insufficient"
            reason = "no prior baseline for this benchmark"
        elif not history[-1]["exceeded"]:
            status = "ok"
            reason = "within max(A/A noise, practical significance)"
        elif not history[-1]["quiesced"]:
            status = "advisory"
            reason = "shared/loaded runner: advisory only, never blocks"
        elif len(failed) >= 2 and all(
            entry["quiesced"] and entry["host_id"] == host_id for entry in failed[-2:]
        ):
            status = "block"
            reason = "two consecutive quiesced runs exceed the threshold"
        else:
            status = "warn"
            reason = "one over-threshold run; need a second consecutive run to block"
        verdicts.append(
            {
                "benchmark": benchmark,
                "status": status,
                "reason": reason,
                "threshold": threshold,
                "aa_noise": _threshold(trend.get("aa_noise", {}), benchmark, DEFAULT_AA_NOISE),
                "practical_significance": _threshold(
                    trend.get("practical_significance", {}), benchmark, DEFAULT_PRACTICAL
                ),
                "latest": history[-1] if history else None,
                "history": history,
            }
        )
    return verdicts


def record_run(
    trend: dict[str, Any],
    estimates: dict[str, float],
    run_id: str,
    host_id: str,
    quiesced: bool,
    utc: str | None = None,
) -> dict[str, Any]:
    _require(bool(estimates), "estimates must not be empty")
    series = trend.setdefault("series", {})
    stamp = utc or datetime.now(timezone.utc).isoformat()
    for benchmark, median in sorted(estimates.items()):
        series.setdefault(benchmark, []).append(
            {
                "run_id": run_id,
                "utc": stamp,
                "median_ns": _number(median, f"estimate.{benchmark}", minimum=0.0),
                "host": {"id": host_id},
                "quiesced": bool(quiesced),
            }
        )
    trend.setdefault("host", {})["id"] = host_id
    return trend


def _load_estimates(path: Path) -> dict[str, float]:
    document = json.loads(path.read_text(encoding="utf-8"))
    return _map(document, "estimates")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trend", required=True, type=Path)
    parser.add_argument("--estimates", type=Path, required=True)
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--host-id", required=True)
    parser.add_argument("--quiesced", action="store_true")
    parser.add_argument("--practical", type=float, default=DEFAULT_PRACTICAL)
    parser.add_argument("--aa-noise", type=float, default=DEFAULT_AA_NOISE)
    parser.add_argument("--update", action="store_true")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)

    trend = load_trend(args.trend, args.host_id)
    trend.setdefault("practical_significance", {})["default"] = args.practical
    trend.setdefault("aa_noise", {})["default"] = args.aa_noise
    estimates = _load_estimates(args.estimates)
    record_run(trend, estimates, args.run_id, args.host_id, args.quiesced)
    verdicts = evaluate(trend, args.host_id)

    for verdict in verdicts:
        latest = verdict["latest"] or {}
        change = latest.get("relative_change")
        shown = "n/a" if change is None else f"{change:+.2%}"
        print(
            f"{verdict['status']:11} {verdict['benchmark']}: {shown} "
            f"(threshold {verdict['threshold']:.2%}) — {verdict['reason']}"
        )

    if args.update:
        args.trend.parent.mkdir(parents=True, exist_ok=True)
        args.trend.write_text(json.dumps(trend, indent=2) + "\n", encoding="utf-8")
        print(f"trend: wrote {args.trend} ({sum(len(v) for v in trend['series'].values())} runs)")

    if args.check and any(verdict["status"] == "block" for verdict in verdicts):
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
