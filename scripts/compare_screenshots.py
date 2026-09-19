#!/usr/bin/env python3
"""Golden-baseline visual regression comparison for screenshot lanes.

IRB-003 / B-429 (and the DEFENSE-004 / B-329 revision it closes): the
repository has screenshots, but until now nothing compared a fresh capture
against a stored baseline, so a layout regression (half-size widget, clipped
text, wrong colours) could only be caught by a human eye. This tool adds the
missing regression signal.

Two independent measurements decide a pair:

* a 64-bit **dHash** (perceptual hash of a 9x8 grayscale reduction) — tolerant
  of anti-aliasing noise, sensitive to layout shifts, clipping, and glyph
  changes; compared by Hamming distance;
* the **MAD** (mean absolute difference) of 32x32 grayscale reductions — low
  individually but catches whole-frame brightness/theme drift the hash can
  miss.

A cell passes when the image dimensions match exactly, the hash distance is at
most ``--threshold-hash`` bits (default 10 of 64), and the MAD is at most
``--threshold-mad`` (default 12.0 of 255). ``--threshold-class CLASS=hash,mad``
overrides the defaults for one source subdirectory (for example ``apps=14,20``
for busier application windows).

Baselines live under ``docs/screenshots/golden/<lane>/`` as PNG copies plus a
``baselines.json`` provenance file (sha256, size, dHash, blessing host/date,
thresholds). Blessing is a review step: run ``--bless`` after inspecting the
captures, and the tool refuses images the content probe rejects (B-491) unless
``--force`` is passed.

Failures write ``<name>.current.png``, ``<name>.baseline.png`` and a
side-by-side ``<name>.diff.png`` under ``target/screenshot-diff/<lane>/`` and a
JSON report beside them, so a CI job can upload the directory as the failure
artifact.

Usage:
    python3 scripts/compare_screenshots.py --bless --lane linux \
        --source docs/screenshots/linux
    python3 scripts/compare_screenshots.py --check --lane linux
    python3 scripts/compare_screenshots.py --self-test
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import os
import platform
import shutil
import sys
import tempfile
from pathlib import Path

try:
    from PIL import Image, ImageChops
except ImportError:  # pragma: no cover - hosts without Pillow get a clear exit
    Image = None
    ImageChops = None

ROOT_DIR = Path(__file__).resolve().parent.parent
GOLDEN_DIR = ROOT_DIR / "docs" / "screenshots" / "golden"
ARTIFACT_DIR = ROOT_DIR / "target" / "screenshot-diff"

DEFAULT_HASH_THRESHOLD = 10
DEFAULT_MAD_THRESHOLD = 12.0
HASH_SIZE = 8  # 9x8 gradient samples -> 64 bits
MAD_SIZE = 32

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_screenshot_content import check as content_check  # noqa: E402


def require_pillow() -> None:
    if Image is None:
        sys.exit(
            "compare_screenshots.py needs Pillow (pip install pillow); "
            "hosts without it cannot run visual regression checks."
        )


def dhash(image: "Image.Image") -> int:
    """64-bit difference hash: each bit compares adjacent pixels in a row."""
    small = image.convert("L").resize((HASH_SIZE + 1, HASH_SIZE), Image.LANCZOS)
    pixels = list(small.getdata())
    bits = 0
    index = 0
    for row in range(HASH_SIZE):
        offset = row * (HASH_SIZE + 1)
        for column in range(HASH_SIZE):
            if pixels[offset + column] < pixels[offset + column + 1]:
                bits |= 1 << index
            index += 1
    return bits


def hash_distance(left: int, right: int) -> int:
    return bin(left ^ right).count("1")


def gray_grid(image: "Image.Image") -> list[int]:
    small = image.convert("L").resize((MAD_SIZE, MAD_SIZE), Image.LANCZOS)
    return list(small.getdata())


def mean_absolute_difference(left: list[int], right: list[int]) -> float:
    return sum(abs(a - b) for a, b in zip(left, right)) / len(left)


def measure(path: Path) -> dict:
    with Image.open(path) as image:
        image.load()
        return {
            "width": image.width,
            "height": image.height,
            "dhash": f"{dhash(image):016x}",
            "grid": gray_grid(image),
        }


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def parse_class_thresholds(specs: list[str]) -> dict[str, tuple[int, float]]:
    overrides: dict[str, tuple[int, float]] = {}
    for spec in specs:
        try:
            class_name, values = spec.split("=", 1)
            hash_bits, mad = values.split(",", 1)
            overrides[class_name.strip()] = (int(hash_bits), float(mad))
        except ValueError:
            sys.exit(f"--threshold-class expects CLASS=hash,mad, got {spec!r}")
    return overrides


def thresholds_for(
    relative: Path,
    class_overrides: dict[str, tuple[int, float]],
    default: tuple[int, float],
) -> tuple[int, float]:
    for part in relative.parts[:-1]:
        if part in class_overrides:
            return class_overrides[part]
    return default


def lane_dir(lane: str) -> Path:
    return GOLDEN_DIR / lane


def load_baselines(lane: str) -> dict:
    path = lane_dir(lane) / "baselines.json"
    if not path.is_file():
        sys.exit(
            f"no baseline store for lane {lane!r} at {path}; bless one with "
            f"--bless --lane {lane} --source <capture dir>"
        )
    with open(path) as handle:
        return json.load(handle)


def write_side_by_side_diff(current: Path, baseline: Path, destination: Path) -> None:
    with Image.open(baseline) as base, Image.open(current) as shot:
        base = base.convert("RGB")
        shot = shot.convert("RGB").resize(base.size)
        difference = ImageChops.difference(base, shot)
        difference = difference.point(lambda value: min(255, value * 4))
        gap = 8
        canvas = Image.new(
            "RGB", (base.width * 3 + gap * 2, base.height), (24, 24, 24)
        )
        canvas.paste(base, (0, 0))
        canvas.paste(shot, (base.width + gap, 0))
        canvas.paste(difference, (base.width * 2 + gap * 2, 0))
        canvas.save(destination)


def run_bless(args: argparse.Namespace) -> int:
    require_pillow()
    source = Path(args.source).resolve()
    if not source.is_dir():
        sys.exit(f"source directory not found: {source}")
    store = lane_dir(args.lane)
    store.mkdir(parents=True, exist_ok=True)

    images = sorted(p for p in source.rglob("*.png") if p.is_file())
    if args.glob:
        images = [p for p in images if p.match(args.glob)]
    if not images:
        sys.exit(f"no PNGs matched under {source}")

    baseline_records: dict[str, dict] = {}
    refused: list[tuple[Path, str]] = []
    for image_path in images:
        relative = image_path.relative_to(source)
        problem = content_check(
            image_path, allow_blank="gui_widget_window" in image_path.name
        )
        if problem and not args.force:
            refused.append((relative, problem))
            continue
        destination = store / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(image_path, destination)
        with Image.open(destination) as image:
            width, height = image.size
            record_hash = f"{dhash(image):016x}"
        baseline_records[relative.as_posix()] = {
            "sha256": sha256(destination),
            "width": width,
            "height": height,
            "dhash": record_hash,
            "blessed_from": os.path.relpath(image_path, ROOT_DIR),
        }

    thresholds = {
        "hash": args.threshold_hash
        if args.threshold_hash is not None
        else DEFAULT_HASH_THRESHOLD,
        "mad": args.threshold_mad
        if args.threshold_mad is not None
        else DEFAULT_MAD_THRESHOLD,
        **{
            f"class:{name}": {"hash": value[0], "mad": value[1]}
            for name, value in parse_class_thresholds(args.threshold_class).items()
        },
    }
    provenance = {
        "lane": args.lane,
        "tool": "scripts/compare_screenshots.py",
        "blessed_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "blessed_on": platform.node(),
        "source": os.path.relpath(source, ROOT_DIR),
        "thresholds": thresholds,
        "baselines": baseline_records,
    }
    with open(store / "baselines.json", "w") as handle:
        json.dump(provenance, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(f"blessed {len(baseline_records)} baseline(s) into {store}")
    for relative, problem in refused:
        print(f"  refused {relative}: {problem} (rerun with --force to bless)")
    if refused and not args.force:
        print(
            "note: refused cells are not in the store; regressions there stay "
            "unchecked until they capture cleanly."
        )
    return 0


def run_check(args: argparse.Namespace) -> int:
    require_pillow()
    store = lane_dir(args.lane)
    provenance = load_baselines(args.lane)
    defaults = (
        args.threshold_hash or provenance["thresholds"]["hash"],
        args.threshold_mad or provenance["thresholds"]["mad"],
    )
    class_overrides = parse_class_thresholds(args.threshold_class)
    for key, value in provenance["thresholds"].items():
        if key.startswith("class:"):
            class_overrides.setdefault(key.split(":", 1)[1], (value["hash"], value["mad"]))

    source = Path(args.source).resolve() if args.source else (
        ROOT_DIR / provenance["source"]
    ).resolve()
    artifacts = Path(args.artifacts).resolve() if args.artifacts else (
        ARTIFACT_DIR / args.lane
    )
    results = []
    failures = 0
    for name, record in sorted(provenance["baselines"].items()):
        current_path = source / name
        baseline_path = store / name
        entry = {"name": name, "baseline": os.path.relpath(baseline_path, ROOT_DIR)}
        if not current_path.is_file():
            entry.update(status="fail", reason="current capture missing")
            failures += 1
            results.append(entry)
            continue

        baseline = measure(baseline_path)
        current = measure(current_path)
        entry["baseline_size"] = [baseline["width"], baseline["height"]]
        entry["current_size"] = [current["width"], current["height"]]
        if (baseline["width"], baseline["height"]) != (
            current["width"],
            current["height"],
        ):
            entry.update(status="fail", reason="size mismatch")
            failures += 1
            results.append(entry)
        else:
            distance = hash_distance(
                int(baseline["dhash"], 16), int(current["dhash"], 16)
            )
            mad = mean_absolute_difference(baseline["grid"], current["grid"])
            hash_limit, mad_limit = thresholds_for(
                Path(name), class_overrides, defaults
            )
            entry["hash_distance"] = distance
            entry["mad"] = round(mad, 3)
            if distance <= hash_limit and mad <= mad_limit:
                entry["status"] = "pass"
            else:
                entry.update(
                    status="fail",
                    reason=(
                        f"hash distance {distance}/{hash_limit} bits, "
                        f"mad {mad:.1f}/{mad_limit}"
                    ),
                )
                failures += 1
            results.append(entry)

        if entry["status"] == "fail":
            artifacts.mkdir(parents=True, exist_ok=True)
            artifact_base = artifacts / name.replace("/", "__")
            artifact_base = artifact_base.with_suffix("")
            shutil.copyfile(current_path, artifact_base.with_suffix(".current.png"))
            shutil.copyfile(baseline_path, artifact_base.with_suffix(".baseline.png"))
            write_side_by_side_diff(
                current_path,
                baseline_path,
                artifact_base.with_suffix(".diff.png"),
            )

    report = {
        "lane": args.lane,
        "checked_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "source": os.path.relpath(source, ROOT_DIR),
        "baseline_store": os.path.relpath(store, ROOT_DIR),
        "defaults": {"hash": defaults[0], "mad": defaults[1]},
        "checked": len(results),
        "failures": failures,
        "results": results,
    }
    artifacts.mkdir(parents=True, exist_ok=True)
    report_path = artifacts / "report.json"
    with open(report_path, "w") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(
        f"golden check [{args.lane}]: {len(results) - failures}/{len(results)} "
        f"cell(s) unchanged"
    )
    for entry in results:
        if entry["status"] == "fail":
            print(f"  FAIL {entry['name']}: {entry.get('reason')}")
    print(f"report: {os.path.relpath(report_path, ROOT_DIR)}")
    if failures:
        print(f"failure artifacts: {os.path.relpath(artifacts, ROOT_DIR)}")
        return 1
    return 0


def run_self_test() -> int:
    require_pillow()
    from PIL import ImageDraw

    problems: list[str] = []
    with tempfile.TemporaryDirectory() as temporary:
        root = Path(temporary)
        baseline = root / "baseline.png"
        image = Image.new("RGB", (120, 80), (120, 120, 120))
        draw = ImageDraw.Draw(image)
        draw.rectangle((10, 10, 60, 30), fill=(30, 90, 200))
        draw.text((10, 45), "native-gui-rs", fill=(20, 20, 20))
        image.save(baseline)

        same = root / "same.png"
        shutil.copyfile(baseline, same)
        shifted = root / "shifted.png"
        altered = Image.new("RGB", (120, 80), (120, 120, 120))
        altered_draw = ImageDraw.Draw(altered)
        altered_draw.rectangle((16, 10, 66, 30), fill=(30, 90, 200))
        altered_draw.text((10, 45), "native-gui-rs", fill=(20, 20, 20))
        altered.save(shifted)
        brighter = root / "brighter.png"
        Image.eval(image, lambda value: min(255, value + 40)).save(brighter)
        resized = root / "resized.png"
        image.resize((130, 80)).save(resized)

        def verdict(left: Path, right: Path) -> tuple[str, int, float]:
            base = measure(left)
            other = measure(right)
            if (base["width"], base["height"]) != (other["width"], other["height"]):
                return "fail-size", 64, 255.0
            distance = hash_distance(int(base["dhash"], 16), int(other["dhash"], 16))
            mad = mean_absolute_difference(base["grid"], other["grid"])
            ok = distance <= 10 and mad <= 12.0
            return ("pass" if ok else "fail"), distance, mad

        status, distance, mad = verdict(baseline, same)
        if status != "pass":
            problems.append(f"identical images must pass (got {status} {distance} {mad:.2f})")
        status, _, mad = verdict(baseline, brighter)
        if status != "fail" or mad <= 12.0:
            problems.append(f"brightness shift must fail (got {status} mad {mad:.2f})")
        status, distance, _ = verdict(baseline, shifted)
        if status != "fail" or distance <= 10:
            problems.append(f"layout shift must fail (got {status} hash {distance})")
        status, _, _ = verdict(baseline, resized)
        if status != "fail-size":
            problems.append(f"size change must fail (got {status})")

        # Bless/check round trip, including a failure artifact.
        store = root / "golden"
        source = root / "source"
        source.mkdir()
        shutil.copyfile(baseline, source / "cell.png")
        bless_args = argparse.Namespace(
            lane="selftest",
            source=str(source),
            glob=None,
            force=True,
            threshold_hash=DEFAULT_HASH_THRESHOLD,
            threshold_mad=DEFAULT_MAD_THRESHOLD,
            threshold_class=[],
        )
        original_golden = globals()["GOLDEN_DIR"]
        globals()["GOLDEN_DIR"] = store
        try:
            run_bless(bless_args)
            check_args = argparse.Namespace(
                lane="selftest",
                source=None,
                artifacts=str(root / "artifacts"),
                threshold_hash=None,
                threshold_mad=None,
                threshold_class=[],
            )
            if run_check(check_args) != 0:
                problems.append("bless/check round trip must pass on identical cells")
            shutil.copyfile(brighter, source / "cell.png")
            if run_check(check_args) != 1:
                problems.append("bless/check round trip must fail after a change")
            if not (root / "artifacts" / "cell.diff.png").is_file():
                problems.append("failure artifacts must include the diff image")
            if not (root / "artifacts" / "report.json").is_file():
                problems.append("failure artifacts must include the JSON report")
        finally:
            globals()["GOLDEN_DIR"] = original_golden

    if problems:
        print("compare_screenshots self-test FAILED:")
        for problem in problems:
            print("  -", problem)
        return 1
    print("compare_screenshots self-test OK (hash/MAD thresholds, bless/check, artifacts)")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lane", help="lane label (baseline store name)")
    parser.add_argument(
        "--source",
        help="capture directory to bless or check (default: the lane's blessed source)",
    )
    parser.add_argument("--glob", help="only bless files matching this glob")
    parser.add_argument("--bless", action="store_true", help="write baselines")
    parser.add_argument("--check", action="store_true", help="compare against baselines")
    parser.add_argument("--self-test", action="store_true", help="run internal fixtures")
    parser.add_argument("--force", action="store_true", help="bless probe-refused cells")
    parser.add_argument(
        "--artifacts", help="artifact directory (default target/screenshot-diff/<lane>)"
    )
    parser.add_argument(
        "--threshold-hash",
        type=int,
        default=None,
        help=f"max Hamming distance in bits (default {DEFAULT_HASH_THRESHOLD})",
    )
    parser.add_argument(
        "--threshold-mad",
        type=float,
        default=None,
        help=f"max mean absolute difference (default {DEFAULT_MAD_THRESHOLD})",
    )
    parser.add_argument(
        "--threshold-class",
        action="append",
        default=[],
        help="per-class override CLASS=hash,mad (repeatable)",
    )
    args = parser.parse_args(argv)

    if args.self_test:
        return run_self_test()
    if not args.lane:
        parser.error("--lane is required with --bless/--check")
    if args.bless and args.check:
        parser.error("choose --bless or --check, not both")
    if args.bless:
        return run_bless(args)
    if args.check:
        return run_check(args)
    parser.error("nothing to do: pass --bless, --check, or --self-test")
    return 2


if __name__ == "__main__":
    sys.exit(main())
