#!/usr/bin/env python3
"""Visual regression checker for the Native GUI screenshot lanes.

Compares the committed captures under ``docs/screenshots/<lane>/`` against
blessed baselines stored under ``docs/screenshots/baselines/<lane>.json`` using
a perceptual hash (pHash-DCT, 64 bits) plus an exact-dimension gate. The policy
- threat model, thresholds, update review flow, artifact retention, and
per-platform exceptions - lives in ``docs/quality/visual-regression.md``; ``--self-test``
parses that document's policy table and fails when the numbers drift, so the
policy and this tool cannot disagree silently. The platform lanes (Linux,
Windows, macOS) are pinned to that table; the headless Web and TUI lanes
(B-1193..B-1198) are additionally covered by default with lane-specific
tolerances - see ``LANE_THRESHOLDS``.

Design constraints (B-329 / B-429, superseding the ImageMagick/pHash-library
sketch in the backlog row):

* **stdlib only** - no Pillow, numpy, or ImageMagick, so CI needs no new
  installs and the checker runs anywhere Python runs.
* **Read-only captures** - the only writes are baseline JSONs (``--update``, a
  reviewed operation) and the failure report under ``--report-dir``.
* **SHA-256 fast path** - byte-identical captures pass without decoding, so a
  normal CI run only decodes the captures that actually changed.
* **Deterministic** - the pHash is a pure function of the pixels (32x32 box
  downsample, separable DCT-II, 8x8 low-frequency block, median reference).

Usage::

    python scripts/visual_regression.py               # check covered lanes
    python scripts/visual_regression.py --lanes web,tui
    python scripts/visual_regression.py --update --lanes web,tui  # re-bless
    python scripts/visual_regression.py --update      # re-bless platforms
    python scripts/visual_regression.py --self-test   # fixtures, no repo state
    python scripts/visual_regression.py --candidate-dir target/scratch

Exit codes: 0 = all compared captures pass, 1 = regression report contains
failures, 2 = configuration/usage error.
"""

import argparse
import hashlib
import io
import json
import math
import re
import struct
import sys
import tempfile
import zlib
from contextlib import redirect_stdout
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

ROOT = Path(__file__).resolve().parent.parent

SCHEMA = "native-gui-visual-baselines/1"
REPORT_SCHEMA = "native-gui-visual-regression-report/1"
TOOL = "scripts/visual_regression.py"
ALGORITHM = "phash-dct-64-g32"
GRAY_SIDE = 32
LOW_FREQ = 8
HASH_BITS = LOW_FREQ * LOW_FREQ
POLICY_DOC = ROOT / "docs" / "quality" / "visual-regression.md"

# ---------------------------------------------------------------------------
# Threshold policy (B-329 / B-429).
#
# These numbers MUST match the policy table in docs/quality/visual-regression.md.
# `--self-test` parses that table and fails when they drift, and CI runs the
# self-test before the comparison, so the document is the reviewed source of
# truth while the constants are the machine-enforced copy.
# ---------------------------------------------------------------------------
BLOCKING_LANES = ("linux", "windows", "macos")

# Headless capture lanes added by B-1193..B-1198. Web is a real headless
# browser render at the fixed 1280x800 viewport (clipped to the example
# window, B-1550), so it keeps the platform
# tolerance. TUI is an in-memory 80x24 cell grid rasterized by the runner with
# an embedded bitmap font (640x384), so identical pixels are expected across
# captures and a zero-bit tolerance is correct: any perceptual drift is a
# content regression, not antialiasing noise.
DETERMINISTIC_LANES = ("web", "tui")

# Everything the checker compares by default, including the headless lanes.
COVERED_LANES = BLOCKING_LANES + DETERMINISTIC_LANES

LANE_THRESHOLDS = {
    "linux": 6,
    "windows": 6,
    "macos": 6,
    "web": 6,
    "tui": 0,
}

# Per-platform exceptions. Rationale, reviewer, and re-instatement steps live
# in docs/quality/visual-regression.md; `--self-test` asserts each lane is named there.
EXEMPT_LANES = {
    "blog": "marketing composites, no automated capture pipeline (B-344)",
    "brand": "brand art, not application captures",
    "logs": "capture logs, not images",
}

FAILING_STATUSES = ("changed", "dimensions", "missing", "unreadable", "new")

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"


class VisualRegressionError(Exception):
    """Configuration or usage problem (exit code 2)."""


class PNGDecodeError(Exception):
    """A capture could not be decoded as an 8-bit non-interlaced PNG."""


# ---------------------------------------------------------------------------
# PNG decoding (8-bit, non-interlaced; color types 0/2/3/4/6)
# ---------------------------------------------------------------------------


class Image:
    """A decoded image: 8-bit RGB pixels, 3 bytes per pixel, row-major."""

    __slots__ = ("width", "height", "rgb")

    def __init__(self, width: int, height: int, rgb: bytes) -> None:
        self.width = width
        self.height = height
        self.rgb = rgb


def _iter_png_chunks(data: bytes):
    if data[:8] != PNG_SIGNATURE:
        raise PNGDecodeError("not a PNG file (bad signature)")
    pos = 8
    while pos + 12 <= len(data):
        (length,) = struct.unpack_from(">I", data, pos)
        ctype = data[pos + 4:pos + 8]
        start = pos + 8
        end = start + length
        if end + 4 > len(data):
            raise PNGDecodeError(f"truncated {ctype.decode('latin-1')} chunk")
        yield ctype, data[start:end]
        pos = end + 4
        if ctype == b"IEND":
            return
    raise PNGDecodeError("PNG ended before IEND")


def _unfilter_rows(raw: bytes, height: int, stride: int, channels: int) -> List[bytearray]:
    rows: List[bytearray] = []
    pos = 0
    prev = bytearray(stride)
    for _y in range(height):
        if pos >= len(raw):
            raise PNGDecodeError("pixel data shorter than expected")
        ftype = raw[pos]
        pos += 1
        if pos + stride > len(raw):
            raise PNGDecodeError("pixel data shorter than expected")
        line = bytearray(raw[pos:pos + stride])
        pos += stride
        if ftype == 0:
            pass
        elif ftype == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 0xFF
        elif ftype == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif ftype == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + prev[i]) >> 1)) & 0xFF
        elif ftype == 4:
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = prev[i]
                c = prev[i - channels] if i >= channels else 0
                p = a + b - c
                pa = abs(p - a)
                pb = abs(p - b)
                pc = abs(p - c)
                if pa <= pb and pa <= pc:
                    pr = a
                elif pb <= pc:
                    pr = b
                else:
                    pr = c
                line[i] = (line[i] + pr) & 0xFF
        else:
            raise PNGDecodeError(f"unknown scanline filter type {ftype}")
        rows.append(line)
        prev = line
    return rows


def decode_png(data: bytes) -> Image:
    """Decode an 8-bit, non-interlaced PNG into 8-bit RGB pixels."""
    header: Optional[bytes] = None
    palette = bytearray()
    idat = bytearray()
    for ctype, payload in _iter_png_chunks(data):
        if ctype == b"IHDR":
            header = payload
        elif ctype == b"PLTE":
            palette = bytearray(payload)
        elif ctype == b"IDAT":
            idat += payload

    if header is None or len(header) != 13:
        raise PNGDecodeError("missing or malformed IHDR")
    width, height, depth, color_type, compression, filter_method, interlace = struct.unpack(
        ">IIBBBBB", header
    )
    if width == 0 or height == 0:
        raise PNGDecodeError("zero-sized image")
    if depth != 8 and not (color_type == 3 and depth in (1, 2, 4)):
        raise PNGDecodeError(f"unsupported bit depth {depth} (only 8-bit or 1/2/4-bit palette)")
    if interlace != 0:
        raise PNGDecodeError("interlaced PNGs are not supported")
    if compression != 0 or filter_method != 0:
        raise PNGDecodeError("unsupported PNG compression/filter method")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}.get(color_type)
    if channels is None:
        raise PNGDecodeError(f"unsupported PNG color type {color_type}")
    if color_type == 3 and len(palette) < 3:
        raise PNGDecodeError("palette image without a usable PLTE chunk")
    if not idat:
        raise PNGDecodeError("no IDAT data")

    try:
        raw = zlib.decompress(bytes(idat))
    except zlib.error as exc:
        raise PNGDecodeError(f"IDAT inflate failed: {exc}") from exc

    stride = (width * depth * channels + 7) // 8 if depth < 8 else width * channels
    rows = _unfilter_rows(raw, height, stride, channels)

    rgb = bytearray(width * height * 3)
    if color_type == 2:
        for y, line in enumerate(rows):
            rgb[y * width * 3:(y + 1) * width * 3] = line
    elif color_type == 0:
        for y, line in enumerate(rows):
            row = bytearray(width * 3)
            row[0::3] = line
            row[1::3] = line
            row[2::3] = line
            rgb[y * width * 3:(y + 1) * width * 3] = row
    elif color_type == 4:
        for y, line in enumerate(rows):
            gray = line[0::2]
            row = bytearray(width * 3)
            row[0::3] = gray
            row[1::3] = gray
            row[2::3] = gray
            rgb[y * width * 3:(y + 1) * width * 3] = row
    elif color_type == 6:
        for y, line in enumerate(rows):
            row = bytearray(width * 3)
            row[0::3] = line[0::4]
            row[1::3] = line[1::4]
            row[2::3] = line[2::4]
            rgb[y * width * 3:(y + 1) * width * 3] = row
    else:  # color_type == 3
        for y, line in enumerate(rows):
            if depth == 8:
                indices = line[:width]
            elif depth == 4:
                unpacked = bytearray()
                for b in line:
                    unpacked.append(b >> 4)
                    unpacked.append(b & 0x0F)
                indices = unpacked[:width]
            elif depth == 2:
                unpacked = bytearray()
                for b in line:
                    unpacked.append((b >> 6) & 3)
                    unpacked.append((b >> 4) & 3)
                    unpacked.append((b >> 2) & 3)
                    unpacked.append(b & 3)
                indices = unpacked[:width]
            elif depth == 1:
                unpacked = bytearray()
                for b in line:
                    for shift in range(7, -1, -1):
                        unpacked.append((b >> shift) & 1)
                indices = unpacked[:width]
            row = bytearray(width * 3)
            for x, idx in enumerate(indices):
                p = idx * 3
                if p + 3 > len(palette):
                    raise PNGDecodeError("palette index outside the PLTE chunk")
                row[x * 3:x * 3 + 3] = palette[p:p + 3]
            rgb[y * width * 3:(y + 1) * width * 3] = row

    return Image(width, height, bytes(rgb))


# ---------------------------------------------------------------------------
# Perceptual hash (pHash-DCT)
# ---------------------------------------------------------------------------

_ROW_MAP_CACHE: Dict[int, List[int]] = {}
_DCT_COS: List[List[float]] = [
    [math.cos((2 * i + 1) * k * math.pi / (2 * GRAY_SIDE)) for i in range(GRAY_SIDE)]
    for k in range(GRAY_SIDE)
]
_DCT_SCALE: List[float] = [
    math.sqrt(1.0 / GRAY_SIDE) if k == 0 else math.sqrt(2.0 / GRAY_SIDE)
    for k in range(GRAY_SIDE)
]


def _gray_grid(image: Image) -> Tuple[List[List[float]], float]:
    """Box-average the image into a 32x32 luminance grid (single pixel pass)."""
    width, height, rgb = image.width, image.height, image.rgb
    col_map = [min(GRAY_SIDE - 1, (x * GRAY_SIDE) // width) for x in range(width)]
    row_map = [min(GRAY_SIDE - 1, (y * GRAY_SIDE) // height) for y in range(height)]
    sums = [0.0] * (GRAY_SIDE * GRAY_SIDE)
    counts = [0] * (GRAY_SIDE * GRAY_SIDE)
    total = 0
    for y in range(height):
        g_row = row_map[y] * GRAY_SIDE
        base = y * width * 3
        for x in range(width):
            i = base + x * 3
            gray = (77 * rgb[i] + 150 * rgb[i + 1] + 29 * rgb[i + 2]) >> 8
            cell = g_row + col_map[x]
            sums[cell] += gray
            counts[cell] += 1
            total += gray
    grid: List[List[float]] = []
    for gy in range(GRAY_SIDE):
        row: List[float] = []
        for gx in range(GRAY_SIDE):
            cell = gy * GRAY_SIDE + gx
            row.append(sums[cell] / counts[cell] if counts[cell] else 0.0)
        grid.append(row)
    mean_gray = total / (width * height)
    return grid, mean_gray


def _dct2(grid: List[List[float]]) -> List[List[float]]:
    """Separable DCT-II over a square grid (row pass then column pass)."""
    n = GRAY_SIDE
    tmp: List[List[float]] = []
    for row in grid:
        out: List[float] = []
        for k in range(n):
            ck = _DCT_COS[k]
            s = 0.0
            for i in range(n):
                s += row[i] * ck[i]
            out.append(s * _DCT_SCALE[k])
        tmp.append(out)
    result: List[List[float]] = []
    for k in range(n):
        ck = _DCT_COS[k]
        row_out: List[float] = []
        for x in range(n):
            s = 0.0
            for i in range(n):
                s += tmp[i][x] * ck[i]
            row_out.append(s * _DCT_SCALE[k])
        result.append(row_out)
    return result


def _phash_from_grid(grid: List[List[float]]) -> int:
    """64-bit pHash: the 8x8 low-frequency DCT block vs its median."""
    coeffs = _dct2(grid)
    block = [coeffs[r][c] for r in range(LOW_FREQ) for c in range(LOW_FREQ)]
    reference = sorted(block[1:])  # exclude DC from the median reference
    median = reference[len(reference) // 2]
    value = 0
    for i, coeff in enumerate(block):
        if coeff > median:
            value |= 1 << i
    return value


def hamming_distance(a: int, b: int) -> int:
    return (a ^ b).bit_count()


# ---------------------------------------------------------------------------
# Baselines
# ---------------------------------------------------------------------------


def _lane_files(lane_dir: Path) -> List[Path]:
    return sorted(
        p for p in lane_dir.rglob("*") if p.is_file() and p.suffix.lower() == ".png"
    )


def build_lane_baseline(lane_dir: Path) -> Dict[str, Dict[str, Any]]:
    """Fingerprint every PNG under a lane directory (sorted, stable paths)."""
    files: Dict[str, Dict[str, Any]] = {}
    for path in _lane_files(lane_dir):
        rel = path.relative_to(lane_dir).as_posix()
        data = path.read_bytes()
        try:
            image = decode_png(data)
        except PNGDecodeError as exc:
            raise VisualRegressionError(f"cannot fingerprint {path}: {exc}") from exc
        grid, mean_gray = _gray_grid(image)
        files[rel] = {
            "sha256": hashlib.sha256(data).hexdigest(),
            "width": image.width,
            "height": image.height,
            "phash": format(_phash_from_grid(grid), "016x"),
            "mean_gray": round(mean_gray, 1),
        }
    return files


def write_baseline(path: Path, lane: str, files: Dict[str, Dict[str, Any]], generated: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    document = {
        "schema": SCHEMA,
        "lane": lane,
        "algorithm": ALGORITHM,
        "threshold_bits": LANE_THRESHOLDS.get(lane),
        "generated": generated,
        "generator": TOOL,
        "files": files,
    }
    path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def load_baseline(path: Path) -> Dict[str, Any]:
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        raise VisualRegressionError(f"cannot read baseline {path}: {exc}") from exc
    if not isinstance(document, dict) or document.get("schema") != SCHEMA:
        raise VisualRegressionError(
            f"unrecognized baseline schema in {path} (expected {SCHEMA!r})"
        )
    if not isinstance(document.get("files"), dict):
        raise VisualRegressionError(f"baseline {path} has no 'files' map")
    return document


def compare_lane(
    lane: str,
    baseline: Dict[str, Any],
    candidate_dir: Path,
    threshold: int,
    allow_new: bool,
) -> List[Dict[str, Any]]:
    """Compare one lane's captures against its baseline (read-only)."""
    results: List[Dict[str, Any]] = []
    files = baseline["files"]
    for rel in sorted(files):
        entry = files[rel]
        record: Dict[str, Any] = {
            "path": rel,
            "status": "pass",
            "hamming": None,
            "threshold": threshold,
            "detail": "",
        }
        candidate = candidate_dir / rel
        if not candidate.is_file():
            record["status"] = "missing"
            record["detail"] = "capture missing on disk"
            results.append(record)
            continue
        data = candidate.read_bytes()
        if hashlib.sha256(data).hexdigest() == entry.get("sha256"):
            record["detail"] = "byte-identical"
            results.append(record)
            continue
        try:
            image = decode_png(data)
        except PNGDecodeError as exc:
            record["status"] = "unreadable"
            record["detail"] = str(exc)
            results.append(record)
            continue
        record["width"] = image.width
        record["height"] = image.height
        record["baseline_width"] = entry.get("width")
        record["baseline_height"] = entry.get("height")
        if (image.width, image.height) != (entry.get("width"), entry.get("height")):
            record["status"] = "dimensions"
            record["detail"] = (
                f"{image.width}x{image.height} vs baseline "
                f"{entry.get('width')}x{entry.get('height')}"
            )
            results.append(record)
            continue
        grid, mean_gray = _gray_grid(image)
        candidate_hash = _phash_from_grid(grid)
        hamming = hamming_distance(candidate_hash, int(entry["phash"], 16))
        record["hamming"] = hamming
        record["mean_gray"] = round(mean_gray, 1)
        if hamming > threshold:
            record["status"] = "changed"
            record["detail"] = (
                f"pHash hamming {hamming}/{HASH_BITS} exceeds threshold {threshold}"
            )
        else:
            record["detail"] = f"pHash hamming {hamming}/{HASH_BITS}"
        results.append(record)

    known = set(files)
    for path in _lane_files(candidate_dir):
        rel = path.relative_to(candidate_dir).as_posix()
        if rel not in known:
            results.append(
                {
                    "path": rel,
                    "status": "new",
                    "hamming": None,
                    "threshold": threshold,
                    "detail": "not in baseline; review the capture and re-bless"
                    + ("" if allow_new else ""),
                }
            )
    return results


# ---------------------------------------------------------------------------
# Reporting
# ---------------------------------------------------------------------------


def _failure_count(results: List[Dict[str, Any]], allow_new: bool) -> int:
    count = 0
    for record in results:
        if record["status"] == "pass":
            continue
        if record["status"] == "new" and allow_new:
            continue
        count += 1
    return count


def _write_report(
    report_dir: Path,
    lane_reports: List[Dict[str, Any]],
    generated: str,
    threshold_note: str,
) -> Tuple[Path, Path]:
    report_dir.mkdir(parents=True, exist_ok=True)
    json_path = report_dir / "report.json"
    md_path = report_dir / "report.md"

    total = sum(lane["checked"] for lane in lane_reports)
    failures = sum(lane["failures"] for lane in lane_reports)
    overall = "pass" if failures == 0 else "fail"

    payload = {
        "schema": REPORT_SCHEMA,
        "generated": generated,
        "result": overall,
        "totals": {"checked": total, "failures": failures},
        "thresholds": threshold_note,
        "lanes": lane_reports,
    }
    json_path.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    lines = [
        "# Visual regression report",
        "",
        f"- Generated: {generated}",
        f"- Lanes: {', '.join(lane['lane'] for lane in lane_reports)}",
        f"- Result: **{'PASS' if overall == 'pass' else 'FAIL'}** "
        f"({failures} failure(s) of {total} compared capture(s))",
        f"- Thresholds: {threshold_note}",
        f"- Policy: `docs/quality/visual-regression.md`; tool: `{TOOL}`",
        "",
    ]
    for lane in lane_reports:
        lines.append(f"## `{lane['lane']}` ({lane['checked']} checked, {lane['failures']} failure(s))")
        lines.append("")
        failures_in_lane = [r for r in lane["results"] if r["status"] != "pass"]
        if not failures_in_lane:
            lines.append("All compared captures match the blessed baseline.")
            lines.append("")
            continue
        lines.append("| Path | Status | pHash hamming | Detail |")
        lines.append("|---|---|---|---|")
        for record in failures_in_lane:
            hamming = record.get("hamming")
            lines.append(
                f"| `{record['path']}` | {record['status']} | "
                f"{hamming if hamming is not None else '-'} | {record['detail']} |"
            )
        lines.append("")
    lines.append(
        "> Blessing a new baseline is a reviewed change: see the update review flow in "
        "`docs/quality/visual-regression.md`."
    )
    md_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return md_path, json_path


# ---------------------------------------------------------------------------
# Policy pinning (self-test)
# ---------------------------------------------------------------------------

_BLOCKING_ROW_RE = re.compile(r"^\|\s*[`*]*([a-z]+)[`*]*\s*\|\s*blocking\s*\|\s*(\d+)\s*\|")


def _check_policy_doc() -> Tuple[bool, str]:
    """Assert the policy document exists and its table matches the constants."""
    if not POLICY_DOC.is_file():
        return False, f"policy doc missing: {POLICY_DOC}"
    text = POLICY_DOC.read_text(encoding="utf-8")
    table: Dict[str, int] = {}
    for line in text.splitlines():
        match = _BLOCKING_ROW_RE.match(line)
        if match:
            table[match.group(1)] = int(match.group(2))
    problems: List[str] = []
    for lane in BLOCKING_LANES:
        if table.get(lane) != LANE_THRESHOLDS[lane]:
            problems.append(
                f"{lane}: doc={table.get(lane)} script={LANE_THRESHOLDS[lane]}"
            )
    for lane in EXEMPT_LANES:
        if lane not in text:
            problems.append(f"exempt lane '{lane}' not named in the policy doc")
    if problems:
        return False, "; ".join(problems)
    return True, f"{len(BLOCKING_LANES)} blocking lane(s) pinned to the doc"


# ---------------------------------------------------------------------------
# Self-test fixtures
# ---------------------------------------------------------------------------


def _png_chunk(ctype: bytes, payload: bytes) -> bytes:
    return (
        struct.pack(">I", len(payload))
        + ctype
        + payload
        + struct.pack(">I", zlib.crc32(ctype + payload) & 0xFFFFFFFF)
    )


def encode_png_rgb(width: int, height: int, rgb: bytes) -> bytes:
    """Encode 8-bit RGB pixels as a filter-0 truecolor PNG (fixtures only)."""
    stride = width * 3
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw += rgb[y * stride:(y + 1) * stride]
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (
        PNG_SIGNATURE
        + _png_chunk(b"IHDR", ihdr)
        + _png_chunk(b"IDAT", zlib.compress(bytes(raw), 6))
        + _png_chunk(b"IEND", b"")
    )


def encode_png_gray(width: int, height: int, gray: bytes) -> bytes:
    stride = width
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw += gray[y * stride:(y + 1) * stride]
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 0, 0, 0, 0)
    return (
        PNG_SIGNATURE
        + _png_chunk(b"IHDR", ihdr)
        + _png_chunk(b"IDAT", zlib.compress(bytes(raw), 6))
        + _png_chunk(b"IEND", b"")
    )


def encode_png_palette(width: int, height: int, indices: bytes, palette: bytes) -> bytes:
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        raw += indices[y * width:(y + 1) * width]
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 3, 0, 0, 0)
    return (
        PNG_SIGNATURE
        + _png_chunk(b"IHDR", ihdr)
        + _png_chunk(b"PLTE", palette)
        + _png_chunk(b"IDAT", zlib.compress(bytes(raw), 6))
        + _png_chunk(b"IEND", b"")
    )


def _synth_image(width: int, height: int, seed: int = 1) -> bytes:
    """Deterministic fixture: gradient background plus two high-contrast blocks."""
    rgb = bytearray(width * height * 3)
    for y in range(height):
        for x in range(width):
            i = (y * width + x) * 3
            base = (x * 4 + y * 2 + seed) % 128
            rgb[i] = base
            rgb[i + 1] = base
            rgb[i + 2] = base
    for y in range(height // 8, height // 2):
        for x in range(width // 8, width // 3):
            i = (y * width + x) * 3
            rgb[i] = 250
            rgb[i + 1] = 250
            rgb[i + 2] = 250
    for y in range(height * 5 // 8, height * 7 // 8):
        for x in range(width * 5 // 8, width * 7 // 8):
            i = (y * width + x) * 3
            rgb[i] = 20
            rgb[i + 1] = 20
            rgb[i + 2] = 20
    return bytes(rgb)


def _flip_horizontal(rgb: bytes, width: int, height: int) -> bytes:
    out = bytearray(len(rgb))
    stride = width * 3
    for y in range(height):
        row = rgb[y * stride:(y + 1) * stride]
        out[y * stride:(y + 1) * stride] = b"".join(
            row[x * 3:x * 3 + 3] for x in range(width - 1, -1, -1)
        )
    return bytes(out)


def _crop(rgb: bytes, width: int, height: int, new_width: int, new_height: int) -> bytes:
    stride = width * 3
    out = bytearray()
    for y in range(new_height):
        out += rgb[y * stride:y * stride + new_width * 3]
    return bytes(out)


def run_self_test() -> int:
    """Fixture suite: decoder, hash properties, CLI mode A/B, policy pin."""
    failures = 0

    def check(name: str, condition: bool, detail: str = "") -> None:
        nonlocal failures
        if condition:
            print(f"  [PASS] {name}")
        else:
            failures += 1
            print(f"  [FAIL] {name}" + (f" - {detail}" if detail else ""))

    print(f"visual_regression self-test ({ALGORITHM})")

    # 1. Round trips for the three color types present in the capture lanes.
    rgb = _synth_image(96, 64)
    decoded = decode_png(encode_png_rgb(96, 64, rgb))
    check(
        "PNG round-trip (truecolor) preserves pixels",
        decoded.width == 96 and decoded.height == 64 and decoded.rgb == rgb,
    )

    gray = bytes(((x * 3 + y * 5) % 256) for y in range(40) for x in range(48))
    decoded_gray = decode_png(encode_png_gray(48, 40, gray))
    gray_rgb_ok = (
        decoded_gray.width == 48
        and decoded_gray.height == 40
        and decoded_gray.rgb[0:3] == bytes([gray[0]] * 3)
        and decoded_gray.rgb[-3:] == bytes([gray[-1]] * 3)
    )
    check("PNG round-trip (grayscale) expands to RGB", gray_rgb_ok)

    palette = bytes([10, 20, 30, 200, 210, 220, 0, 0, 0, 255, 255, 255])
    indices = bytes(((x + y) % 4) for y in range(20) for x in range(24))
    decoded_palette = decode_png(encode_png_palette(24, 20, indices, palette))
    palette_ok = (
        decoded_palette.rgb[0:3] == bytes([10, 20, 30])
        and decoded_palette.rgb[3:6] == bytes([200, 210, 220])
    )
    check("PNG round-trip (palette) resolves PLTE entries", palette_ok)

    # 2. Hash properties.
    base_hash = _phash_from_grid(_gray_grid(decoded)[0])
    rehash = _phash_from_grid(_gray_grid(decode_png(encode_png_rgb(96, 64, rgb)))[0])
    check("pHash is deterministic across decode/encode cycles", base_hash == rehash)
    check("identical images have hamming distance 0", hamming_distance(base_hash, rehash) == 0)

    flipped = _flip_horizontal(rgb, 96, 64)
    flip_hash = _phash_from_grid(_gray_grid(decode_png(encode_png_rgb(96, 64, flipped)))[0])
    flip_distance = hamming_distance(base_hash, flip_hash)
    threshold = LANE_THRESHOLDS["linux"]
    check(
        f"horizontal flip is detected (hamming {flip_distance} > {threshold})",
        flip_distance > threshold,
        f"hamming={flip_distance}",
    )

    cropped = _crop(rgb, 96, 64, 72, 48)
    decoded_crop = decode_png(encode_png_rgb(72, 48, cropped))
    check("crop changes dimensions", (decoded_crop.width, decoded_crop.height) == (72, 48))

    # 3. End-to-end CLI: mode A (unchanged) passes, mode B (seeded defects) fails.
    with tempfile.TemporaryDirectory(prefix="native-gui-visual-selftest-") as tmp:
        tmp_root = Path(tmp)
        lane_dir = tmp_root / "linux"
        lane_dir.mkdir()
        fixtures = {
            "a.png": _synth_image(80, 60, seed=3),
            "b.png": _synth_image(80, 60, seed=5),
            "c.png": _synth_image(80, 60, seed=7),
        }
        for name, pixels in fixtures.items():
            (lane_dir / name).write_bytes(encode_png_rgb(80, 60, pixels))

        baseline_dir = tmp_root / "baselines"
        files = build_lane_baseline(lane_dir)
        write_baseline(baseline_dir / "linux.json", "linux", files, "self-test")
        check("baseline fingerprints every capture", len(files) == 3)

        common_args = [
            "--screenshots-dir",
            str(tmp_root),
            "--baseline-dir",
            str(baseline_dir),
            "--lanes",
            "linux",
            "--report-dir",
            str(tmp_root / "report"),
        ]

        captured = io.StringIO()
        with redirect_stdout(captured):
            code_a = main(common_args + ["--json"])
        check("mode A: unchanged inputs pass (exit 0)", code_a == 0, f"exit={code_a}")

        def seed_scratch(name: str) -> Path:
            lane = tmp_root / name / "linux"
            lane.mkdir(parents=True)
            for file_name, pixels in fixtures.items():
                (lane / file_name).write_bytes(encode_png_rgb(80, 60, pixels))
            return tmp_root / name

        def run_check(root: Path, extra: Optional[List[str]] = None) -> Tuple[int, Dict[str, str]]:
            captured = io.StringIO()
            with redirect_stdout(captured):
                code = main(
                    common_args + ["--candidate-dir", str(root), "--json"] + (extra or [])
                )
            report = json.loads(
                (tmp_root / "report" / "report.json").read_text(encoding="utf-8")
            )
            statuses = {
                record["path"]: record["status"] for record in report["lanes"][0]["results"]
            }
            return code, statuses

        defect_root = seed_scratch("scratch-defects")
        (defect_root / "linux" / "a.png").write_bytes(
            encode_png_rgb(80, 60, _flip_horizontal(fixtures["a.png"], 80, 60))
        )
        (defect_root / "linux" / "b.png").write_bytes(
            encode_png_rgb(60, 45, _crop(fixtures["b.png"], 80, 60, 60, 45))
        )
        code_b, statuses_b = run_check(defect_root)
        check("mode B: seeded flip/crop fails (exit 1)", code_b == 1, f"exit={code_b}")
        check(
            "mode B: flipped capture reported as changed",
            statuses_b.get("a.png") == "changed",
            str(statuses_b.get("a.png")),
        )
        check(
            "mode B: cropped capture reported as dimension mismatch",
            statuses_b.get("b.png") == "dimensions",
            str(statuses_b.get("b.png")),
        )

        missing_root = seed_scratch("scratch-missing")
        (missing_root / "linux" / "c.png").unlink()
        code_c, statuses_c = run_check(missing_root)
        check("mode B: removed capture fails (exit 1)", code_c == 1, f"exit={code_c}")
        check(
            "mode B: missing capture reported",
            statuses_c.get("c.png") == "missing",
            str(statuses_c.get("c.png")),
        )

        extra_root = seed_scratch("scratch-extra")
        (extra_root / "linux" / "d.png").write_bytes(
            encode_png_rgb(80, 60, _synth_image(80, 60, seed=11))
        )
        code_d, statuses_d = run_check(extra_root)
        check(
            "mode B: unbaselined capture fails review gate",
            code_d == 1 and statuses_d.get("d.png") == "new",
            f"exit={code_d} status={statuses_d.get('d.png')}",
        )
        code_e, _ = run_check(extra_root, ["--allow-new"])
        check(
            "--allow-new downgrades only the unbaselined capture",
            code_e == 0,
            f"exit={code_e}",
        )

    # 4. Policy document pin: thresholds and exception lanes must match.
    ok, detail = _check_policy_doc()
    check("policy doc thresholds match script defaults", ok, detail)
    check(
        "covered lanes and thresholds cover the same lanes",
        set(COVERED_LANES) == set(LANE_THRESHOLDS),
    )
    check(
        "deterministic lanes are no looser than the platform tolerance",
        all(
            LANE_THRESHOLDS[lane] <= LANE_THRESHOLDS["linux"]
            for lane in DETERMINISTIC_LANES
        ),
    )

    if failures:
        print(f"visual_regression self-test: FAIL ({failures} check(s))")
        return 1
    print("visual_regression self-test: PASS")
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _parse_lanes(raw: str) -> List[str]:
    lanes = [lane.strip() for lane in raw.split(",") if lane.strip()]
    if not lanes:
        raise VisualRegressionError("--lanes needs at least one lane name")
    known = set(COVERED_LANES) | set(EXEMPT_LANES)
    unknown = [lane for lane in lanes if lane not in known]
    if unknown:
        raise VisualRegressionError(
            f"unknown lane(s) {', '.join(unknown)}; known: {', '.join(sorted(known))}"
        )
    return lanes


def _utc_now() -> str:
    import datetime

    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def _print_human(lane_reports: List[Dict[str, Any]], totals: Dict[str, int]) -> None:
    for lane in lane_reports:
        print(
            f"  {lane['lane']}: {lane['checked']} compared, "
            f"{lane['checked'] - lane['failures']} pass, {lane['failures']} failure(s)"
        )
        for record in lane["results"]:
            if record["status"] == "pass":
                continue
            hamming = record.get("hamming")
            hamming_note = f" [hamming {hamming}/{HASH_BITS}]" if hamming is not None else ""
            print(f"    {record['status'].upper():<11} {record['path']}{hamming_note}: {record['detail']}")


def main(argv: Optional[List[str]] = None) -> int:
    parser = argparse.ArgumentParser(
        description="Compare screenshot captures against blessed pHash baselines "
        "(policy: docs/quality/visual-regression.md)"
    )
    parser.add_argument(
        "--screenshots-dir",
        type=Path,
        default=ROOT / "docs" / "screenshots",
        help="screenshot root containing <lane>/ directories (default: docs/screenshots)",
    )
    parser.add_argument(
        "--baseline-dir",
        type=Path,
        default=None,
        help="baseline directory (default: <screenshots-dir>/baselines)",
    )
    parser.add_argument(
        "--lanes",
        default="",
        help=f"comma-separated lanes (default: {','.join(COVERED_LANES)})",
    )
    parser.add_argument(
        "--update",
        action="store_true",
        help="re-bless baselines from the current captures (reviewed operation)",
    )
    parser.add_argument(
        "--candidate-dir",
        type=Path,
        default=None,
        help="compare a scratch tree (<candidate-dir>/<lane>/...) instead of the committed captures",
    )
    parser.add_argument(
        "--threshold",
        type=int,
        default=None,
        help="override the pHash hamming threshold (bits of 64)",
    )
    parser.add_argument(
        "--report-dir",
        type=Path,
        default=ROOT / "target" / "visual-regression",
        help="where report.md / report.json are written (default: target/visual-regression)",
    )
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    parser.add_argument(
        "--allow-new",
        action="store_true",
        help="local only: do not fail on captures missing from the baseline",
    )
    parser.add_argument("--self-test", action="store_true", help="run the fixture suite")
    args = parser.parse_args(argv)

    try:
        return _run(args)
    except VisualRegressionError as exc:
        print(f"visual-regression: error: {exc}", file=sys.stderr)
        return 2


def _run(args: argparse.Namespace) -> int:
    if args.self_test:
        return run_self_test()

    screenshots_dir: Path = args.screenshots_dir
    baseline_dir: Path = args.baseline_dir or (screenshots_dir / "baselines")
    lanes = _parse_lanes(args.lanes) if args.lanes else list(COVERED_LANES)
    if args.threshold is not None and args.threshold < 0:
        raise VisualRegressionError("--threshold must be >= 0")
    if args.update and args.candidate_dir is not None:
        raise VisualRegressionError("--update always reads the committed captures; drop --candidate-dir")

    generated = _utc_now()

    if args.update:
        for lane in lanes:
            lane_dir = screenshots_dir / lane
            if not lane_dir.is_dir():
                raise VisualRegressionError(f"lane directory not found: {lane_dir}")
            files = build_lane_baseline(lane_dir)
            if not files:
                raise VisualRegressionError(
                    f"no PNGs under {lane_dir}; refusing to write an empty baseline"
                )
            target = baseline_dir / f"{lane}.json"
            write_baseline(target, lane, files, generated)
            print(f"visual-regression: wrote {target} ({len(files)} fingerprint(s))")
        return 0

    candidate_root: Path = args.candidate_dir or screenshots_dir
    lane_reports: List[Dict[str, Any]] = []
    threshold_notes: List[str] = []

    for lane in lanes:
        baseline_path = baseline_dir / f"{lane}.json"
        if not baseline_path.is_file():
            raise VisualRegressionError(
                f"no baseline for lane '{lane}' at {baseline_path}; "
                "bless one with --update after review (see docs/quality/visual-regression.md)"
            )
        baseline = load_baseline(baseline_path)
        threshold = args.threshold
        if threshold is None:
            threshold = LANE_THRESHOLDS.get(lane)
        if threshold is None:
            threshold = baseline.get("threshold_bits")
        if threshold is None:
            raise VisualRegressionError(
                f"no threshold for lane '{lane}'; pass --threshold or re-bless the baseline"
            )
        candidate_dir = candidate_root / lane
        if not candidate_dir.is_dir():
            print(
                f"visual-regression: warning: lane directory missing: {candidate_dir}",
                file=sys.stderr,
            )
        results = compare_lane(lane, baseline, candidate_dir, threshold, args.allow_new)
        failures = _failure_count(results, args.allow_new)
        lane_reports.append(
            {
                "lane": lane,
                "checked": len(results),
                "failures": failures,
                "threshold_bits": threshold,
                "results": results,
            }
        )
        threshold_notes.append(f"{lane} <= {threshold}/{HASH_BITS} bits")

    md_path, json_path = _write_report(
        args.report_dir, lane_reports, generated, "; ".join(threshold_notes)
    )
    totals = {
        "checked": sum(lane["checked"] for lane in lane_reports),
        "failures": sum(lane["failures"] for lane in lane_reports),
    }

    if args.json:
        print(json.dumps(json.loads(json_path.read_text(encoding="utf-8")), indent=2))
    else:
        print(
            f"visual-regression: {len(lane_reports)} lane(s), {totals['checked']} capture(s) "
            f"compared, {totals['failures']} failure(s)"
        )
        _print_human(lane_reports, totals)
        print(f"visual-regression: report: {md_path}")

    return 0 if totals["failures"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
