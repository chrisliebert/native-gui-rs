#!/usr/bin/env python3
"""Generate the versioned public benchmark page from immutable publish bundles.

The page is rendered twice from one in-memory model: Markdown is the source of
truth and ``index.html`` is a dependency-free static mirror. Nothing is
measured here; every value is read from a pinned raw artifact and every claim
carries the SHA-256 of the artifact it came from.

Design rules
------------
* A publish bundle is ``bundle.json`` plus ``manifest.json`` in one directory.
  The manifest pins every artifact *and* every component source by SHA-256.
* A measurement artifact hash mismatch is a hard error: a stale, tampered, or
  partially updated bundle never publishes.
* Component sources are hashed with CRLF line endings read as LF, so a
  Windows and a Linux checkout of the same commit pin the same digest.
* A component-source hash mismatch does not abort the page; it marks the
  affected claims ``INVALIDATED`` so the page stays available while making the
  stale claim explicit. Recorded component updates work the same way.
* Claims older than ``stale_after_days`` (from ``page.json``) are marked
  ``STALE``.
* Output is deterministic. The evaluation date comes from ``page.json`` or
  ``--as-of``, never from the wall clock, so ``--check`` is a stable CI gate.

Usage
-----
    python3 scripts/benchmarks/publish/generate_public_page.py
    python3 scripts/benchmarks/publish/generate_public_page.py --check
    python3 scripts/benchmarks/publish/generate_public_page.py --as-of 2027-01-01 --check
    python3 scripts/benchmarks/publish/generate_public_page.py --fail-on-stale

Exit codes: 0 success, 2 a bundle/output is invalid or ``--check`` found drift.
"""

from __future__ import annotations

import argparse
import hashlib
import html
import json
import os
import random
import re
import statistics
import sys
import tempfile
from dataclasses import dataclass, field
from datetime import date, datetime, timezone
from pathlib import Path
from typing import Iterable

BUNDLE_SCHEMA = "nrg-bench-publish-bundle/1"
MANIFEST_SCHEMA = "nrg-bench-publish-manifest/1"
PAGE_SCHEMA = "nrg-bench-publish-page/1"
UPDATES_SCHEMA = "nrg-bench-component-updates/1"

DEFAULT_BUNDLES_DIR = "docs/benchmarks/public/bundles"
DEFAULT_PAGE_CONFIG = "docs/benchmarks/public/page.json"
DEFAULT_UPDATES = "docs/benchmarks/public/component-updates.json"
DEFAULT_MARKDOWN = "docs/benchmarks/public/benchmarks.md"
DEFAULT_HTML = "docs/benchmarks/public/index.html"
DEFAULT_CHECKSUMS = "docs/benchmarks/public/SHA256SUMS"

BOOTSTRAP_RESAMPLES = 10_000
BOOTSTRAP_SEED = 0
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")


class PublishError(Exception):
    """A bundle, configuration, or generated output failed validation."""


# ---------------------------------------------------------------------------
# Small helpers
# ---------------------------------------------------------------------------


def _load_json(path: Path, what: str) -> dict:
    try:
        with path.open("r", encoding="utf-8") as handle:
            value = json.load(handle)
    except FileNotFoundError as exc:
        raise PublishError(f"{what} not found: {path}") from exc
    except (OSError, json.JSONDecodeError) as exc:
        raise PublishError(f"{what} is unreadable: {path}: {exc}") from exc
    if not isinstance(value, dict):
        raise PublishError(f"{what} must be a JSON object: {path}")
    return value


def _require(condition: bool, message: str) -> None:
    if not condition:
        raise PublishError(message)


def _sha256_source(path: Path) -> str:
    """SHA-256 of a component source with CRLF line endings read as LF.

    Component sources are ordinary checked-out text files, and the repository
    has no ``.gitattributes`` rule for them, so a Windows checkout and a Linux
    checkout of the same commit differ only in line endings. Normalizing them
    keeps the pin stable across hosts while any real edit still changes it.
    """
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise PublishError(f"cannot read component source {path}: {exc}") from exc
    return hashlib.sha256(data.replace(b"\r\n", b"\n")).hexdigest()


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    try:
        with path.open("rb") as handle:
            for chunk in iter(lambda: handle.read(1024 * 1024), b""):
                digest.update(chunk)
    except OSError as exc:
        raise PublishError(f"cannot read pinned artifact {path}: {exc}") from exc
    return digest.hexdigest()


def _resolve_inside(repo_root: Path, relative: str, what: str) -> Path:
    """Resolve a repo-relative path, refusing absolute paths and escapes."""
    _require(isinstance(relative, str) and relative != "", f"{what} path must be a non-empty string")
    candidate = Path(relative)
    _require(not candidate.is_absolute(), f"{what} path must be repo-relative: {relative}")
    resolved = (repo_root / candidate).resolve()
    root = repo_root.resolve()
    try:
        resolved.relative_to(root)
    except ValueError as exc:
        raise PublishError(f"{what} path escapes the repository: {relative}") from exc
    return resolved


def _parse_day(value: object, what: str) -> date:
    _require(isinstance(value, str) and value, f"{what} must be an ISO date string")
    try:
        return date.fromisoformat(value)
    except ValueError as exc:
        raise PublishError(f"{what} is not an ISO date (YYYY-MM-DD): {value}") from exc


def _parse_instant(value: object, what: str) -> datetime:
    _require(isinstance(value, str) and value, f"{what} must be an ISO-8601 timestamp")
    text = value.replace("Z", "+00:00")
    try:
        parsed = datetime.fromisoformat(text)
    except ValueError as exc:
        raise PublishError(f"{what} is not ISO-8601: {value}") from exc
    if parsed.tzinfo is None:
        parsed = parsed.replace(tzinfo=timezone.utc)
    return parsed.astimezone(timezone.utc)


def _markdown_cell(value: object) -> str:
    text = str(value).replace("\r", " ").replace("\n", " ")
    return text.replace("|", "\\|")


def _slug(value: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", value.lower()).strip("-")
    _require(slug != "", f"cannot slugify empty value: {value!r}")
    return slug


def _format_bytes(value: int) -> str:
    if value < 524288:
        return f"{value:,} B ({value / 1024:.2f} KiB)"
    return f"{value:,} B ({value / 1048576:.2f} MiB)"


def _format_ms(value: float) -> str:
    return f"{value:,.1f} ms"


def _is_number(value: object) -> bool:
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def _bootstrap_median_ci(samples: list[float]) -> tuple[float, float]:
    """Deterministic 95% percentile-bootstrap CI for the median."""
    _require(len(samples) >= 2, "a confidence interval needs at least two samples")
    rng = random.Random(BOOTSTRAP_SEED)
    medians: list[float] = []
    for _ in range(BOOTSTRAP_RESAMPLES):
        medians.append(statistics.median(samples[rng.randrange(len(samples))] for _ in range(len(samples))))
    medians.sort()
    low = medians[int(0.025 * BOOTSTRAP_RESAMPLES)]
    high = medians[int(0.975 * BOOTSTRAP_RESAMPLES) - 1]
    return low, high


def _relative_link(repo_root: Path, output_path: Path, target: str) -> str:
    """Convert a repo-relative path (optionally with ``#anchor``) to a page link."""
    path_part, _, anchor = target.partition("#")
    absolute = _resolve_inside(repo_root, path_part, "link target")
    relative = os.path.relpath(absolute, start=output_path.parent)
    relative = relative.replace(os.sep, "/")
    return relative + (f"#{anchor}" if anchor else "")


# ---------------------------------------------------------------------------
# Model
# ---------------------------------------------------------------------------


@dataclass
class Claim:
    claim_id: str
    bundle_id: str
    framework: str
    task: str
    metric: str
    value: str
    host: str
    measured: str
    interval: str
    base_status: str
    flags: tuple[str, ...]
    reproduction_link: str
    raw_link: str

    @property
    def status(self) -> str:
        return " · ".join((self.base_status, *self.flags))


@dataclass
class Bundle:
    bundle_id: str
    title: str
    task: str
    campaign: str
    measured_at: datetime
    measured_day: date
    host: dict
    conditions: str
    source: dict
    components: dict[str, str]
    measurements_artifact: str
    reproduction: dict
    bundle_dir: Path
    artifact_hashes: dict[str, str]
    component_drift: list[dict[str, str]] = field(default_factory=list)
    measurement_notes: list[str] = field(default_factory=list)
    claims: list[Claim] = field(default_factory=list)

    @property
    def measured_label(self) -> str:
        return self.measured_day.isoformat()


@dataclass
class Page:
    page_version: str
    as_of: date
    stale_after_days: int
    bundles: list[Bundle]
    claims: list[Claim]
    markdown: str
    html: str
    checksums: str

    @property
    def flagged_claims(self) -> list[Claim]:
        return [claim for claim in self.claims if claim.flags]


# ---------------------------------------------------------------------------
# Bundle loading and verification
# ---------------------------------------------------------------------------


def _load_manifest(repo_root: Path, bundle_dir: Path, bundle_id: str) -> tuple[dict[str, str], list[tuple[str, str, str]]]:
    manifest_path = bundle_dir / "manifest.json"
    manifest = _load_json(manifest_path, "bundle manifest")
    _require(manifest.get("schema") == MANIFEST_SCHEMA, f"{manifest_path}: unsupported manifest schema")
    _require(manifest.get("bundle_id") == bundle_id, f"{manifest_path}: bundle_id does not match bundle.json")

    artifacts = manifest.get("artifacts")
    _require(isinstance(artifacts, list) and artifacts, f"{manifest_path}: artifacts must be a non-empty list")
    hashes: dict[str, str] = {}
    for index, entry in enumerate(artifacts):
        _require(isinstance(entry, dict), f"{manifest_path}: artifact #{index} must be an object")
        relative = entry.get("path")
        expected = entry.get("sha256")
        _require(isinstance(relative, str) and relative, f"{manifest_path}: artifact #{index} has no path")
        _require(isinstance(expected, str) and SHA256_RE.match(expected), f"{manifest_path}: artifact {relative} has no valid sha256")
        _require(relative not in hashes, f"{manifest_path}: duplicate artifact {relative}")
        absolute = _resolve_inside(repo_root, relative, "artifact")
        _require(absolute.is_file(), f"{manifest_path}: artifact is missing: {relative}")
        actual = _sha256_file(absolute)
        _require(
            actual == expected,
            f"stale bundle {bundle_id}: artifact hash mismatch for {relative} "
            f"(manifest {expected}, actual {actual}); regenerate or restore the raw artifact",
        )
        hashes[relative] = actual

    sources = manifest.get("component_sources", [])
    _require(isinstance(sources, list), f"{manifest_path}: component_sources must be a list")
    source_entries: list[tuple[str, str, str]] = []
    seen: set[str] = set()
    for index, entry in enumerate(sources):
        _require(isinstance(entry, dict), f"{manifest_path}: component source #{index} must be an object")
        component = entry.get("component")
        relative = entry.get("path")
        expected = entry.get("sha256")
        _require(isinstance(component, str) and component, f"{manifest_path}: component source #{index} has no component")
        _require(isinstance(relative, str) and relative, f"{manifest_path}: component source #{index} has no path")
        _require(isinstance(expected, str) and SHA256_RE.match(expected), f"{manifest_path}: component source {relative} has no valid sha256")
        _require(relative not in seen, f"{manifest_path}: duplicate component source {relative}")
        seen.add(relative)
        source_entries.append((component, relative, expected))
    return hashes, source_entries


def _component_drift(repo_root: Path, sources: Iterable[tuple[str, str, str]]) -> list[dict[str, str]]:
    drift: list[dict[str, str]] = []
    for component, relative, expected in sources:
        absolute = _resolve_inside(repo_root, relative, "component source")
        if not absolute.is_file():
            drift.append({
                "component": component,
                "message": f"component source missing: {component} ({relative})",
            })
            continue
        actual = _sha256_source(absolute)
        if actual != expected:
            drift.append({
                "component": component,
                "message": f"component source changed: {component} ({relative})",
            })
    return drift


def _record_number(record: dict, key: str, where: str) -> int:
    value = record.get(key)
    _require(isinstance(value, int) and not isinstance(value, bool) and value >= 0, f"{where}: {key} must be a non-negative integer")
    return value


def _claims_from_record(bundle: Bundle, record: dict, raw_relative: str, index: int) -> list[Claim]:
    where = f"{bundle.bundle_id} record #{index}"
    framework = record.get("name")
    _require(isinstance(framework, str) and framework, f"{where}: name must be a non-empty string")
    base_status = record.get("status")
    _require(isinstance(base_status, str) and base_status, f"{where}: status must be a non-empty string")

    claims: list[Claim] = []

    def add(metric_key: str, metric: str, value: str, interval: str) -> None:
        claims.append(
            Claim(
                claim_id=f"{bundle.bundle_id}:{_slug(framework)}--{metric_key}",
                bundle_id=bundle.bundle_id,
                framework=framework,
                task=bundle.task,
                metric=metric,
                value=value,
                host=bundle.host["short"],
                measured=bundle.measured_label,
                interval=interval,
                base_status=base_status,
                flags=(),
                reproduction_link="",
                raw_link=raw_relative,
            )
        )

    if record.get("size") is not None:
        add("release-exe", "release executable size", _format_bytes(_record_number(record, "size", where)), "n/a (n=1)")
    if record.get("runtime_bytes") is not None:
        add("runtime-payload", "runtime payload size", _format_bytes(_record_number(record, "runtime_bytes", where)), "n/a (n=1)")
    if record.get("payload_bytes") is not None:
        add("app-payload", "app payload size", _format_bytes(_record_number(record, "payload_bytes", where)), "n/a (n=1)")
    if record.get("exe_bytes") is not None:
        add("launcher-exe", "launcher executable size", _format_bytes(_record_number(record, "exe_bytes", where)), "n/a (n=1)")

    ttw = record.get("ttw")
    if ttw is not None:
        _require(isinstance(ttw, dict), f"{where}: ttw must be an object or null")
        median = ttw.get("median_ms")
        samples = ttw.get("samples_ms")
        _require(_is_number(median), f"{where}: ttw.median_ms must be a number")
        _require(isinstance(samples, list) and len(samples) >= 2, f"{where}: ttw.samples_ms must have at least two samples")
        _require(all(_is_number(sample) for sample in samples), f"{where}: ttw.samples_ms must contain only numbers")
        recomputed = statistics.median(samples)
        _require(
            abs(float(median) - float(recomputed)) <= 1e-9,
            f"{where}: ttw.median_ms {median} disagrees with the samples median {recomputed}",
        )
        low, high = _bootstrap_median_ci([float(sample) for sample in samples])
        interval = f"95% bootstrap CI: [{_format_ms(low)}, {_format_ms(high)}] (n={len(samples)})"
        p10 = ttw.get("p10_ms")
        p90 = ttw.get("p90_ms")
        if p10 is not None or p90 is not None:
            _require(_is_number(p10) and _is_number(p90), f"{where}: ttw.p10_ms and ttw.p90_ms must both be numbers")
            _require(
                min(samples) <= p10 <= float(median) <= p90 <= max(samples),
                f"{where}: ttw.p10_ms/p90_ms must bracket the median within the sample range",
            )
            interval += f"; P10–P90: [{_format_ms(float(p10))}, {_format_ms(float(p90))}]"
        add("time-to-window", "time-to-window (median)", _format_ms(float(median)), interval)

    ws = record.get("ws")
    if ws is not None:
        _require(isinstance(ws, dict), f"{where}: ws must be an object or null")
        if ws.get("working_set_bytes") is not None:
            add("working-set", "working set after show", _format_bytes(_record_number(ws, "working_set_bytes", where)), "n/a (n=1)")
        if ws.get("peak_working_set_bytes") is not None:
            add("peak-working-set", "peak working set", _format_bytes(_record_number(ws, "peak_working_set_bytes", where)), "n/a (n=1)")
        if ws.get("tree_working_set_bytes") is not None:
            add("tree-working-set", "process-tree working set", _format_bytes(_record_number(ws, "tree_working_set_bytes", where)), "n/a (n=1)")

    _require(claims, f"{where}: no publishable metrics (expected size/ttw/ws/runtime fields)")
    return claims


def _measurement_note(record: dict) -> str | None:
    name = record.get("name")
    note = record.get("note")
    runtime = record.get("runtime")
    if not isinstance(note, str) or not note:
        return None
    suffix = f" Runtime: {runtime}." if isinstance(runtime, str) and runtime else ""
    return f"{name}: {note}.{suffix}"


def _load_bundle(repo_root: Path, bundle_dir: Path) -> Bundle:
    bundle_path = bundle_dir / "bundle.json"
    data = _load_json(bundle_path, "publish bundle")
    _require(data.get("schema") == BUNDLE_SCHEMA, f"{bundle_path}: unsupported bundle schema {data.get('schema')!r}")
    bundle_id = data.get("bundle_id")
    _require(isinstance(bundle_id, str) and bundle_id, f"{bundle_path}: bundle_id must be a non-empty string")
    _require(re.fullmatch(r"[a-z0-9][a-z0-9-]*", bundle_id) is not None, f"{bundle_path}: bundle_id must be lowercase kebab-case")
    _require(bundle_id == bundle_dir.name, f"{bundle_path}: bundle_id must match its directory name")

    title = data.get("title")
    task = data.get("task")
    campaign = data.get("campaign")
    _require(isinstance(title, str) and title, f"{bundle_path}: title must be a non-empty string")
    _require(isinstance(task, str) and task, f"{bundle_path}: task must be a non-empty string")
    _require(isinstance(campaign, str) and campaign, f"{bundle_path}: campaign must be a non-empty string")

    measured_at = _parse_instant(data.get("measured_at"), f"{bundle_path}: measured_at")
    host = data.get("host")
    _require(isinstance(host, dict), f"{bundle_path}: host must be an object")
    for key in ("short", "label", "os", "arch"):
        _require(isinstance(host.get(key), str) and host[key], f"{bundle_path}: host.{key} must be a non-empty string")
    _require(isinstance(host.get("quiesced"), bool), f"{bundle_path}: host.quiesced must be a boolean")

    conditions = data.get("conditions")
    _require(isinstance(conditions, str) and conditions, f"{bundle_path}: conditions must be a non-empty string")
    source = data.get("source")
    _require(isinstance(source, dict), f"{bundle_path}: source must be an object")
    for key in ("runner", "narrative"):
        _require(isinstance(source.get(key), str) and source[key], f"{bundle_path}: source.{key} must be a non-empty string")

    components = data.get("components")
    _require(isinstance(components, dict) and components, f"{bundle_path}: components must be a non-empty object")
    for name, version in components.items():
        _require(
            isinstance(name, str) and name and isinstance(version, str) and version,
            f"{bundle_path}: components must map names to version strings",
        )

    measurements_artifact = data.get("measurements_artifact")
    _require(
        isinstance(measurements_artifact, str) and measurements_artifact,
        f"{bundle_path}: measurements_artifact must be a repo-relative path",
    )

    reproduction = data.get("reproduction")
    _require(isinstance(reproduction, dict), f"{bundle_path}: reproduction must be an object")
    _require(isinstance(reproduction.get("doc"), str) and reproduction["doc"], f"{bundle_path}: reproduction.doc is required")
    _require(isinstance(reproduction.get("command"), str) and reproduction["command"], f"{bundle_path}: reproduction.command is required")

    artifact_hashes, component_sources = _load_manifest(repo_root, bundle_dir, bundle_id)
    _require(measurements_artifact in artifact_hashes, f"{bundle_path}: measurements_artifact is not pinned by manifest.json")

    absolute_measurements = _resolve_inside(repo_root, measurements_artifact, "measurements artifact")
    try:
        with absolute_measurements.open("r", encoding="utf-8") as handle:
            records = json.load(handle)
    except (OSError, json.JSONDecodeError) as exc:
        raise PublishError(f"measurements artifact is unreadable: {measurements_artifact}: {exc}") from exc
    _require(isinstance(records, list) and records, f"{measurements_artifact}: expected a non-empty JSON array")

    bundle = Bundle(
        bundle_id=bundle_id,
        title=title,
        task=task,
        campaign=campaign,
        measured_at=measured_at,
        measured_day=measured_at.date(),
        host=host,
        conditions=conditions,
        source=source,
        components={str(name): str(version) for name, version in components.items()},
        measurements_artifact=measurements_artifact,
        reproduction=reproduction,
        bundle_dir=bundle_dir,
        artifact_hashes=artifact_hashes,
        component_drift=_component_drift(repo_root, component_sources),
    )

    seen_frameworks: set[str] = set()
    seen_claims: set[str] = set()
    for index, record in enumerate(records):
        _require(isinstance(record, dict), f"{measurements_artifact}: record #{index} must be an object")
        framework = record.get("name")
        _require(isinstance(framework, str) and framework, f"{measurements_artifact}: record #{index} has no framework name")
        _require(framework not in seen_frameworks, f"{measurements_artifact}: duplicate framework {framework!r}")
        seen_frameworks.add(framework)
        note = _measurement_note(record)
        if note:
            bundle.measurement_notes.append(note)
        for claim in _claims_from_record(bundle, record, measurements_artifact, index):
            _require(claim.claim_id not in seen_claims, f"{measurements_artifact}: duplicate claim id {claim.claim_id}")
            seen_claims.add(claim.claim_id)
            bundle.claims.append(claim)
    _require(bundle.claims, f"{measurements_artifact}: no publishable claims")
    return bundle


def _load_updates(repo_root: Path, updates_path: Path) -> list[dict]:
    del repo_root  # kept for signature symmetry and future provenance checks
    data = _load_json(updates_path, "component updates log")
    _require(data.get("schema") == UPDATES_SCHEMA, f"{updates_path}: unsupported schema")
    updates = data.get("updates")
    _require(isinstance(updates, list), f"{updates_path}: updates must be a list")
    validated: list[dict] = []
    for index, update in enumerate(updates):
        where = f"{updates_path}: update #{index}"
        _require(isinstance(update, dict), f"{where} must be an object")
        component = update.get("component")
        version = update.get("version")
        _require(isinstance(component, str) and component, f"{where} has no component")
        _require(isinstance(version, str) and version, f"{where} has no version")
        effective = _parse_day(update.get("effective"), f"{where} effective")
        reason = update.get("reason")
        _require(isinstance(reason, str) and reason, f"{where} has no reason")
        validated.append({"component": component, "version": version, "effective": effective, "reason": reason})
    return validated


# ---------------------------------------------------------------------------
# Page generation
# ---------------------------------------------------------------------------


def _apply_flags(bundle: Bundle, updates: list[dict], as_of: date, stale_after_days: int) -> None:
    age_days = (as_of - bundle.measured_day).days
    stale = age_days > stale_after_days
    for claim in bundle.claims:
        flags: list[str] = []
        if stale:
            flags.append(f"STALE ({age_days} d old; threshold {stale_after_days} d)")
        for drift in bundle.component_drift:
            if drift["component"] != claim.framework:
                continue
            flags.append(f"INVALIDATED: {drift['message']}")
        for update in updates:
            if update["component"] != claim.framework:
                continue
            if update["component"] not in bundle.components:
                continue
            if update["effective"] > as_of:
                continue
            measured = bundle.components[update["component"]]
            if measured == update["version"]:
                continue
            flags.append(
                f"INVALIDATED: {update['component']} {measured} -> {update['version']} "
                f"(recorded {update['effective'].isoformat()})"
            )
        claim.flags = tuple(dict.fromkeys(flags))


def _load_page_config(repo_root: Path, path: Path, as_of_override: str | None) -> tuple[str, date, int]:
    del repo_root
    config = _load_json(path, "page config")
    _require(config.get("schema") == PAGE_SCHEMA, f"{path}: unsupported schema")
    version = config.get("page_version")
    _require(isinstance(version, str) and version, f"{path}: page_version must be a non-empty string")
    as_of = _parse_day(as_of_override or config.get("as_of"), f"{path}: as_of")
    stale_after = config.get("stale_after_days")
    _require(
        isinstance(stale_after, int) and not isinstance(stale_after, bool) and stale_after > 0,
        f"{path}: stale_after_days must be a positive integer",
    )
    return version, as_of, stale_after


def _render_markdown(
    repo_root: Path,
    output_path: Path,
    page_version: str,
    as_of: date,
    stale_after_days: int,
    bundles: list[Bundle],
    claims: list[Claim],
) -> str:
    lines: list[str] = []
    lines.append("# Public benchmark claims")
    lines.append("")
    lines.append("<!-- Generated by `scripts/benchmarks/publish/generate_public_page.py`. Do not edit by hand. -->")
    lines.append("")
    lines.append(
        "**Page version:** "
        f"`{page_version}` · **Evaluation date:** `{as_of.isoformat()}` · "
        f"**Stale threshold:** {stale_after_days} days"
    )
    lines.append("")
    lines.append(
        "This page is rendered from immutable publish bundles. Every claim below is derived from a "
        "pinned raw artifact whose SHA-256 is verified before rendering; a mismatch aborts the page "
        "instead of publishing a stale number. Markdown is the source of truth; "
        "[index.html](index.html) is a static mirror of this same model."
    )
    lines.append("")
    lines.append("## Status vocabulary")
    lines.append("")
    lines.append("- **measured** — the raw record reports a measured value. It is not an estimate.")
    lines.append("- **not-run** — the raw record intentionally did not exercise the cell; no value is shown.")
    lines.append(f"- **STALE** — the claim is older than {stale_after_days} days as of the evaluation date.")
    lines.append(
        "- **INVALIDATED** — a recorded component update or a pinned component-source change "
        "post-dates the measurement. The value is retained for audit but must not be cited as current."
    )
    lines.append("")
    lines.append("## Confidence intervals")
    lines.append("")
    lines.append(
        "Only the time-to-window cells have repeated samples. Their interval is a deterministic 95% "
        f"percentile-bootstrap confidence interval for the median ({BOOTSTRAP_RESAMPLES:,} resamples, "
        f"seed {BOOTSTRAP_SEED}). Single-observation cells report `n/a (n=1)`: a point value with no "
        "interval is not evidence of run-to-run stability. When the raw record also reports P10 and P90 "
        "launch times, the cell adds that range, which shows the spread of individual launches rather than "
        "the uncertainty of the median."
    )
    lines.append("")

    if claims and all(not claim.flags for claim in claims):
        lines.append(
            f"All {len(claims)} claims are within the {stale_after_days}-day window and match their "
            "pinned component sources on the evaluation date."
        )
        lines.append("")

    for bundle in bundles:
        lines.append(f"## {bundle.title}")
        lines.append("")
        lines.append(
            f"- **Bundle:** [`{bundle.bundle_id}`](bundles/{bundle.bundle_id}/bundle.json) · "
            f"**Campaign:** {bundle.campaign}"
        )
        lines.append(f"- **Measured:** `{bundle.measured_label}` (UTC) · **Evaluation age:** {(as_of - bundle.measured_day).days} days")
        lines.append(f"- **Host:** `{bundle.host['short']}` — {bundle.host['label']} · {bundle.host['os']} / {bundle.host['arch']}")
        lines.append(f"- **Conditions:** {bundle.conditions}")
        component_text = "; ".join(f"{name} `{version}`" for name, version in bundle.components.items())
        lines.append(f"- **Components:** {component_text}")
        raw_link = _relative_link(repo_root, output_path, bundle.measurements_artifact)
        raw_hash = bundle.artifact_hashes[bundle.measurements_artifact]
        lines.append(f"- **Raw artifact:** [{bundle.measurements_artifact}]({raw_link}) — `sha256:{raw_hash}`")
        manifest_path = f"{bundle.bundle_dir.relative_to(repo_root).as_posix()}/manifest.json"
        manifest_link = _relative_link(repo_root, output_path, manifest_path)
        lines.append(f"- **Pinned manifest:** [manifest.json]({manifest_link})")
        reproduction_link = _relative_link(repo_root, output_path, bundle.reproduction["doc"])
        lines.append(f"- **Reproduce:** [{bundle.reproduction['command']}]({reproduction_link})")
        if bundle.component_drift:
            lines.append(
                "- **Component-source drift:** "
                + "; ".join(drift["message"] for drift in bundle.component_drift)
            )
        lines.append("")

        lines.append("| Framework | Task | Metric | Value | Host | Date | Interval | Status | Reproduce |")
        lines.append("|---|---|---|---|---|---|---|---|---|")
        for claim in bundle.claims:
            lines.append(
                "| "
                + " | ".join(
                    (
                        _markdown_cell(claim.framework),
                        _markdown_cell(claim.task),
                        _markdown_cell(claim.metric),
                        _markdown_cell(claim.value),
                        _markdown_cell(claim.host),
                        _markdown_cell(claim.measured),
                        _markdown_cell(claim.interval),
                        _markdown_cell(claim.status),
                        f"[repro]({claim.reproduction_link}) · [raw]({claim.raw_link})",
                    )
                )
                + " |"
            )
        lines.append("")
        if bundle.measurement_notes:
            lines.append("**Measurement notes.**")
            lines.append("")
            for note in bundle.measurement_notes:
                lines.append(f"- {note}")
            lines.append("")
        if not bundle.host["quiesced"]:
            lines.append(
                "The host was not quiesced. Cross-framework timing differences below the campaign's "
                "stated noise floor are unproven; interval width reflects the observed samples, not a "
                "dedicated-runner guarantee."
            )
            lines.append("")

    lines.append("## Reproduction")
    lines.append("")
    for bundle in bundles:
        link = _relative_link(repo_root, output_path, bundle.reproduction["doc"])
        lines.append(f"- **{bundle.bundle_id}:** [{bundle.reproduction['command']}]({link})")
    lines.append("")
    lines.append("## Reproduction and discrepancies")
    lines.append("")
    lines.append(
        "- [Reproduction package](reproduction.md) - reproduce one cell, or record why this host is not comparable."
    )
    lines.append(
        "- [Public discrepancy log](discrepancies.md) - external reruns, confirmations, and contradictions."
    )
    lines.append("")
    lines.append("## Limits")
    lines.append("")
    lines.append("- This page does not run benchmarks. It is an auditable projection of committed raw artifacts.")
    lines.append("- Mock microbenchmarks are engine-regression evidence and are never published here as native performance claims.")
    lines.append(
        f"- Staleness is evaluated against the declared page date (`{as_of.isoformat()}`), not the wall clock, "
        "so generated output stays deterministic."
    )
    lines.append("- Invalidation is a signal, not a re-measurement. A replacement bundle is required to clear it.")
    lines.append("")
    lines.append(
        "Generated by [`scripts/benchmarks/publish/generate_public_page.py`]"
        "(../../../scripts/benchmarks/publish/generate_public_page.py) from the bundles above."
    )
    lines.append("")
    return "\n".join(lines)


def _render_html(
    repo_root: Path,
    output_path: Path,
    page_version: str,
    as_of: date,
    stale_after_days: int,
    bundles: list[Bundle],
    claims: list[Claim],
) -> str:
    def e(value: object) -> str:
        return html.escape(str(value), quote=True)

    def link(target: str) -> str:
        return e(_relative_link(repo_root, output_path, target))

    out: list[str] = []
    out.append("<!DOCTYPE html>")
    out.append('<html lang="en">')
    out.append("<head>")
    out.append('<meta charset="utf-8">')
    out.append('<meta name="viewport" content="width=device-width, initial-scale=1">')
    out.append('<meta name="generator" content="scripts/benchmarks/publish/generate_public_page.py">')
    out.append("<title>Native GUI public benchmark claims</title>")
    out.append(
        "<style>"
        "body{font-family:system-ui,-apple-system,Segoe UI,sans-serif;max-width:72rem;margin:2rem auto;padding:0 1rem;line-height:1.5}"
        "table{border-collapse:collapse;width:100%;margin:1rem 0;font-size:.9rem}"
        "th,td{border:1px solid #ccc;padding:.4rem .5rem;text-align:left;vertical-align:top}"
        "th{background:#f3f3f3}code{font-size:.9em}"
        ".stale{color:#8a4b00;font-weight:600}.invalid{color:#9b1c1c;font-weight:600}"
        "nav{margin-bottom:1rem}"
        "</style>"
    )
    out.append("</head>")
    out.append("<body>")
    out.append('<nav><a href="benchmarks.md">Markdown source of truth</a></nav>')
    out.append("<h1>Public benchmark claims</h1>")
    out.append(
        f"<p><strong>Page version:</strong> <code>{e(page_version)}</code> · "
        f"<strong>Evaluation date:</strong> <code>{e(as_of.isoformat())}</code> · "
        f"<strong>Stale threshold:</strong> {stale_after_days} days</p>"
    )
    out.append(
        "<p>This page is rendered from immutable publish bundles. Every claim is derived from a "
        "pinned raw artifact whose SHA-256 is verified before rendering; a mismatch aborts the page. "
        "Markdown is the source of truth; this HTML file is a static mirror of the same model.</p>"
    )
    out.append("<h2>Status vocabulary</h2>")
    out.append("<ul>")
    out.append("<li><strong>measured</strong> — the raw record reports a measured value. It is not an estimate.</li>")
    out.append("<li><strong>not-run</strong> — the raw record intentionally did not exercise the cell; no value is shown.</li>")
    out.append(f"<li><strong>STALE</strong> — the claim is older than {stale_after_days} days as of the evaluation date.</li>")
    out.append(
        "<li><strong>INVALIDATED</strong> — a recorded component update or pinned component-source change "
        "post-dates the measurement. The value is retained for audit but must not be cited as current.</li>"
    )
    out.append("</ul>")
    out.append("<h2>Confidence intervals</h2>")
    out.append(
        "<p>Only the time-to-window cells have repeated samples. Their interval is a deterministic "
        f"95% percentile-bootstrap confidence interval for the median ({BOOTSTRAP_RESAMPLES:,} resamples, "
        f"seed {BOOTSTRAP_SEED}). Single-observation cells report <code>n/a (n=1)</code>: a point value "
        "with no interval is not evidence of run-to-run stability. When the raw record also reports P10 "
        "and P90 launch times, the cell adds that range, which shows the spread of individual launches "
        "rather than the uncertainty of the median.</p>"
    )

    if claims and all(not claim.flags for claim in claims):
        out.append(
            f"<p>All {len(claims)} claims are within the {stale_after_days}-day window and match their "
            "pinned component sources on the evaluation date.</p>"
        )

    for bundle in bundles:
        out.append(f"<h2>{e(bundle.title)}</h2>")
        out.append("<ul>")
        bundle_meta = f"docs/benchmarks/public/bundles/{bundle.bundle_id}/bundle.json"
        out.append(
            f'<li><strong>Bundle:</strong> <a href="{link(bundle_meta)}"><code>{e(bundle.bundle_id)}</code></a> · '
            f"<strong>Campaign:</strong> {e(bundle.campaign)}</li>"
        )
        out.append(
            f"<li><strong>Measured:</strong> <code>{e(bundle.measured_label)}</code> (UTC) · "
            f"<strong>Evaluation age:</strong> {(as_of - bundle.measured_day).days} days</li>"
        )
        out.append(
            f"<li><strong>Host:</strong> <code>{e(bundle.host['short'])}</code> — {e(bundle.host['label'])} · "
            f"{e(bundle.host['os'])} / {e(bundle.host['arch'])}</li>"
        )
        out.append(f"<li><strong>Conditions:</strong> {e(bundle.conditions)}</li>")
        components = "; ".join(f"{name} <code>{e(version)}</code>" for name, version in bundle.components.items())
        out.append(f"<li><strong>Components:</strong> {components}</li>")
        out.append(
            f'<li><strong>Raw artifact:</strong> <a href="{link(bundle.measurements_artifact)}">'
            f"<code>{e(bundle.measurements_artifact)}</code></a> — "
            f"<code>sha256:{e(bundle.artifact_hashes[bundle.measurements_artifact])}</code></li>"
        )
        manifest = f"docs/benchmarks/public/bundles/{bundle.bundle_id}/manifest.json"
        out.append(f'<li><strong>Pinned manifest:</strong> <a href="{link(manifest)}">manifest.json</a></li>')
        out.append(
            f'<li><strong>Reproduce:</strong> <a href="{link(bundle.reproduction["doc"])}">'
            f"<code>{e(bundle.reproduction['command'])}</code></a></li>"
        )
        if bundle.component_drift:
            drift_text = "; ".join(drift["message"] for drift in bundle.component_drift)
            out.append(f"<li><strong>Component-source drift:</strong> {e(drift_text)}</li>")
        out.append("</ul>")

        out.append("<table>")
        out.append(
            "<thead><tr><th>Framework</th><th>Task</th><th>Metric</th><th>Value</th><th>Host</th>"
            "<th>Date</th><th>Interval</th><th>Status</th><th>Reproduce</th></tr></thead>"
        )
        out.append("<tbody>")
        for claim in bundle.claims:
            status_class = ""
            if any(flag.startswith("INVALIDATED") for flag in claim.flags):
                status_class = ' class="invalid"'
            elif claim.flags:
                status_class = ' class="stale"'
            out.append(
                "<tr>"
                f"<td>{e(claim.framework)}</td>"
                f"<td>{e(claim.task)}</td>"
                f"<td>{e(claim.metric)}</td>"
                f"<td>{e(claim.value)}</td>"
                f"<td><code>{e(claim.host)}</code></td>"
                f"<td>{e(claim.measured)}</td>"
                f"<td>{e(claim.interval)}</td>"
                f"<td{status_class}>{e(claim.status)}</td>"
                f'<td><a href="{e(claim.reproduction_link)}">repro</a> · '
                f'<a href="{e(claim.raw_link)}">raw</a></td>'
                "</tr>"
            )
        out.append("</tbody>")
        out.append("</table>")
        if bundle.measurement_notes:
            out.append("<p><strong>Measurement notes.</strong></p>")
            out.append("<ul>")
            for note in bundle.measurement_notes:
                out.append(f"<li>{e(note)}</li>")
            out.append("</ul>")
        if not bundle.host["quiesced"]:
            out.append(
                "<p>The host was not quiesced. Cross-framework timing differences below the "
                "campaign's stated noise floor are unproven; interval width reflects the observed "
                "samples, not a dedicated-runner guarantee.</p>"
            )

    out.append("<h2>Reproduction</h2>")
    out.append("<ul>")
    for bundle in bundles:
        out.append(
            f"<li><strong>{e(bundle.bundle_id)}:</strong> "
            f'<a href="{link(bundle.reproduction["doc"])}"><code>{e(bundle.reproduction["command"])}</code></a></li>'
        )
    out.append("</ul>")
    out.append("<h2>Reproduction and discrepancies</h2>")
    out.append("<ul>")
    out.append(
        '<li><a href="reproduction.md">Reproduction package</a> - reproduce one cell, '
        "or record why this host is not comparable.</li>"
    )
    out.append(
        '<li><a href="discrepancies.md">Public discrepancy log</a> - external reruns, '
        "confirmations, and contradictions.</li>"
    )
    out.append("</ul>")
    out.append("<h2>Limits</h2>")
    out.append("<ul>")
    out.append("<li>This page does not run benchmarks. It is an auditable projection of committed raw artifacts.</li>")
    out.append("<li>Mock microbenchmarks are engine-regression evidence and are never published here as native performance claims.</li>")
    out.append(
        f"<li>Staleness is evaluated against the declared page date (<code>{e(as_of.isoformat())}</code>), "
        "not the wall clock, so generated output stays deterministic.</li>"
    )
    out.append("<li>Invalidation is a signal, not a re-measurement. A replacement bundle is required to clear it.</li>")
    out.append("</ul>")
    out.append(
        '<p>Generated by <a href="../../../scripts/benchmarks/publish/generate_public_page.py">'
        "<code>scripts/benchmarks/publish/generate_public_page.py</code></a> from the bundles above.</p>"
    )
    out.append("</body>")
    out.append("</html>")
    out.append("")
    return "\n".join(out)


def _checksums_text(markdown: str, html_text: str) -> str:
    markdown_hash = hashlib.sha256(markdown.encode("utf-8")).hexdigest()
    html_hash = hashlib.sha256(html_text.encode("utf-8")).hexdigest()
    return f"{markdown_hash}  benchmarks.md\n{html_hash}  index.html\n"


def build_page(
    repo_root: Path,
    *,
    bundles_dir: str | Path | None = None,
    page_config: str | Path | None = None,
    updates_path: str | Path | None = None,
    markdown_path: str | Path | None = None,
    html_path: str | Path | None = None,
    as_of: str | None = None,
) -> Page:
    repo_root = repo_root.resolve()
    bundles_dir = _resolve_inside(repo_root, str(bundles_dir or DEFAULT_BUNDLES_DIR), "bundles directory")
    page_config_path = _resolve_inside(repo_root, str(page_config or DEFAULT_PAGE_CONFIG), "page config")
    updates = _resolve_inside(repo_root, str(updates_path or DEFAULT_UPDATES), "component updates log")
    output_md = _resolve_inside(repo_root, str(markdown_path or DEFAULT_MARKDOWN), "markdown output")
    output_html = _resolve_inside(repo_root, str(html_path or DEFAULT_HTML), "html output")

    page_version, as_of_day, stale_after_days = _load_page_config(repo_root, page_config_path, as_of)

    _require(bundles_dir.is_dir(), f"bundles directory not found: {bundles_dir}")
    bundle_dirs = sorted(path.parent for path in bundles_dir.glob("*/bundle.json"))
    _require(bundle_dirs, f"no publish bundles found under {bundles_dir}")

    bundles: list[Bundle] = []
    seen_bundle_ids: set[str] = set()
    for bundle_dir in bundle_dirs:
        bundle = _load_bundle(repo_root, bundle_dir)
        _require(bundle.bundle_id not in seen_bundle_ids, f"duplicate bundle_id: {bundle.bundle_id}")
        seen_bundle_ids.add(bundle.bundle_id)
        bundles.append(bundle)

    bundles.sort(key=lambda item: (item.measured_at, item.bundle_id))
    recorded_updates = _load_updates(repo_root, updates)

    all_claims: list[Claim] = []
    for bundle in bundles:
        for claim in bundle.claims:
            claim.reproduction_link = _relative_link(repo_root, output_md, bundle.reproduction["doc"])
            claim.raw_link = _relative_link(repo_root, output_md, bundle.measurements_artifact)
            all_claims.append(claim)
        _apply_flags(bundle, recorded_updates, as_of_day, stale_after_days)

    seen_claim_ids: set[str] = set()
    for claim in all_claims:
        _require(claim.claim_id not in seen_claim_ids, f"duplicate claim id across bundles: {claim.claim_id}")
        seen_claim_ids.add(claim.claim_id)

    markdown = _render_markdown(repo_root, output_md, page_version, as_of_day, stale_after_days, bundles, all_claims)
    html_text = _render_html(repo_root, output_html, page_version, as_of_day, stale_after_days, bundles, all_claims)
    return Page(
        page_version=page_version,
        as_of=as_of_day,
        stale_after_days=stale_after_days,
        bundles=bundles,
        claims=all_claims,
        markdown=markdown,
        html=html_text,
        checksums=_checksums_text(markdown, html_text),
    )


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _write_atomic(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    handle, temporary = tempfile.mkstemp(prefix=f".{path.name}.", dir=path.parent, text=True)
    try:
        with os.fdopen(handle, "w", encoding="utf-8", newline="\n") as stream:
            stream.write(text)
        os.replace(temporary, path)
    except BaseException:
        try:
            os.unlink(temporary)
        except OSError:
            pass
        raise


def _compare_output(path: Path, expected: str) -> str | None:
    try:
        actual = path.read_text(encoding="utf-8")
    except FileNotFoundError:
        return f"missing generated output: {path}"
    except OSError as exc:
        return f"cannot read generated output {path}: {exc}"
    if actual == expected:
        return None
    expected_lines = expected.splitlines()
    actual_lines = actual.splitlines()
    for number, (left, right) in enumerate(zip(actual_lines, expected_lines), start=1):
        if left != right:
            return f"generated output is stale: {path}: first difference at line {number}"
    return f"generated output is stale: {path}: line count differs"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Generate the public benchmark page from immutable publish bundles.")
    parser.add_argument("--repo-root", type=Path, default=Path(__file__).resolve().parents[3])
    parser.add_argument("--bundles-dir", default=DEFAULT_BUNDLES_DIR)
    parser.add_argument("--page-config", default=DEFAULT_PAGE_CONFIG)
    parser.add_argument("--updates", default=DEFAULT_UPDATES)
    parser.add_argument("--markdown", default=DEFAULT_MARKDOWN)
    parser.add_argument("--html", default=DEFAULT_HTML)
    parser.add_argument("--checksums", default=DEFAULT_CHECKSUMS)
    parser.add_argument("--as-of", default=None, help="ISO evaluation date; defaults to page.json")
    parser.add_argument("--check", action="store_true", help="verify bundles and fail if generated output is stale")
    parser.add_argument("--fail-on-stale", action="store_true", help="exit 2 when any claim is stale or invalidated")
    args = parser.parse_args(argv)

    repo_root = args.repo_root.resolve()
    try:
        page = build_page(
            repo_root,
            bundles_dir=args.bundles_dir,
            page_config=args.page_config,
            updates_path=args.updates,
            markdown_path=args.markdown,
            html_path=args.html,
            as_of=args.as_of,
        )
        checksums_path = _resolve_inside(repo_root, args.checksums, "checksums output")
        markdown_path = _resolve_inside(repo_root, args.markdown, "markdown output")
        html_path = _resolve_inside(repo_root, args.html, "html output")

        if args.fail_on_stale and page.flagged_claims:
            for claim in page.flagged_claims:
                print(f"stale-claim gate: {claim.claim_id}: {claim.status}", file=sys.stderr)
            return 2

        if args.check:
            problems = [
                problem
                for problem in (
                    _compare_output(markdown_path, page.markdown),
                    _compare_output(html_path, page.html),
                    _compare_output(checksums_path, page.checksums),
                )
                if problem
            ]
            if problems:
                for problem in problems:
                    print(problem, file=sys.stderr)
                print("regenerate with: python3 scripts/benchmarks/publish/generate_public_page.py", file=sys.stderr)
                return 2
            print(
                f"public page check: {len(page.bundles)} bundles, {len(page.claims)} claims, "
                f"{len(page.flagged_claims)} flagged; output matches pinned bundles"
            )
            return 0

        _write_atomic(markdown_path, page.markdown)
        _write_atomic(html_path, page.html)
        _write_atomic(checksums_path, page.checksums)
        print(
            f"public page: {len(page.bundles)} bundles, {len(page.claims)} claims, "
            f"{len(page.flagged_claims)} flagged"
        )
        print(
            f"  markdown: {markdown_path.relative_to(repo_root).as_posix()} "
            f"sha256:{hashlib.sha256(page.markdown.encode()).hexdigest()}"
        )
        print(
            f"  html:     {html_path.relative_to(repo_root).as_posix()} "
            f"sha256:{hashlib.sha256(page.html.encode()).hexdigest()}"
        )
        print(f"  sums:     {checksums_path.relative_to(repo_root).as_posix()}")
        return 0
    except PublishError as error:
        print(f"publish error: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
