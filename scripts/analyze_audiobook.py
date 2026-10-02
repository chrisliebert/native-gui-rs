#!/usr/bin/env python3
"""Quality analysis for a generated audiobook (``scripts/generate_audiobook.py``).

Reads ``manifest.json`` and the audio it references, then reports per-chapter
health plus corpus-level consistency:

* file presence and measured duration -- WAV via its header, MP3 via an MPEG
  frame walk (no decoder needed)
* agreement between measured and manifest durations
* narration pace (words per minute) outliers
* the signal statistics recorded at synthesis time: peak, RMS, silence ratio,
  longest silence run, clipping
* synthesis problems, orphaned audio files, and book coverage

Exit status is 0 when nothing failed, 1 when any FAIL is reported, 2 for usage
errors -- so it can gate release material.

    python scripts/analyze_audiobook.py                  # dist/audiobook
    python scripts/analyze_audiobook.py --json           # machine-readable
    python scripts/analyze_audiobook.py --out-dir target/audiobook-mp3-smoke
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import sys
import wave
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional, Sequence

sys.dont_write_bytecode = True

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT_DIR = REPO_ROOT / "dist" / "audiobook"
DEFAULT_BOOK_DIR = REPO_ROOT / "book"

# MPEG audio frame tables (Layer III).
_V1_BITRATES = [None, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, None]
_V2_BITRATES = [None, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, None]
_SAMPLE_RATES = {
    3: [44100, 48000, 32000, None],   # MPEG 1
    2: [22050, 24000, 16000, None],   # MPEG 2
    0: [11025, 12000, 8000, None],    # MPEG 2.5
}

FAIL = "fail"
WARN = "warn"


def _load_generator():
    """Import the sibling generator script (for SUMMARY book coverage)."""

    path = Path(__file__).resolve().parent / "generate_audiobook.py"
    spec = importlib.util.spec_from_file_location("generate_audiobook", path)
    module = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    sys.modules[spec.name] = module  # dataclasses resolve via sys.modules
    spec.loader.exec_module(module)
    return module


# ---------------------------------------------------------------------------
# Media probing
# ---------------------------------------------------------------------------


def wav_info(path: Path) -> Optional[dict]:
    """Sample rate / channels / frame count of a PCM WAV (None when unreadable)."""

    try:
        with wave.open(str(path), "rb") as reader:
            rate = reader.getframerate()
            frames = reader.getnframes()
            return {
                "seconds": frames / float(rate) if rate else 0.0,
                "sample_rate": rate,
                "channels": reader.getnchannels(),
                "sample_width": reader.getsampwidth(),
            }
    except (OSError, wave.Error):
        return None


def mp3_info(path: Path) -> Optional[dict]:
    """Duration and average bitrate of an MP3 by walking MPEG Layer III frames."""

    try:
        data = path.read_bytes()
    except OSError:
        return None
    if not data:
        return None
    position = 0
    if data[:3] == b"ID3" and len(data) >= 10:
        size = (
            ((data[6] & 0x7F) << 21)
            | ((data[7] & 0x7F) << 14)
            | ((data[8] & 0x7F) << 7)
            | (data[9] & 0x7F)
        )
        position = min(len(data), 10 + size)
    samples = 0
    frames = 0
    frame_bytes = 0
    sample_rate = 0
    while position + 4 <= len(data):
        if data[position] != 0xFF or (data[position + 1] & 0xE0) != 0xE0:
            position += 1
            continue
        version = (data[position + 1] >> 3) & 0x03
        layer = (data[position + 1] >> 1) & 0x03
        if layer != 0x01 or version == 0x01:  # Layer III only, reserved version
            position += 1
            continue
        bitrate_index = (data[position + 2] >> 4) & 0x0F
        rate_index = (data[position + 2] >> 2) & 0x03
        padding = (data[position + 2] >> 1) & 0x01
        if bitrate_index in (0, 15):
            position += 1
            continue
        rate = _SAMPLE_RATES[version][rate_index]
        if not rate:
            position += 1
            continue
        bitrate = (_V1_BITRATES if version == 3 else _V2_BITRATES)[bitrate_index]
        samples_per_frame = 1152 if version == 3 else 576
        length = (144 if version == 3 else 72) * bitrate * 1000 // rate + padding
        if length <= 4:
            position += 1
            continue
        samples += samples_per_frame
        frames += 1
        frame_bytes += length
        sample_rate = rate
        position += length
    if frames == 0 or not sample_rate:
        return None
    seconds = samples / float(sample_rate)
    return {
        "seconds": seconds,
        "sample_rate": sample_rate,
        "channels": 1,
        "frames": frames,
        "average_bitrate_kbps": round(frame_bytes * 8 / 1000 / seconds, 1) if seconds else 0.0,
    }


def media_info(path: Path) -> Optional[dict]:
    suffix = path.suffix.lower()
    if suffix == ".wav":
        return wav_info(path)
    if suffix == ".mp3":
        return mp3_info(path)
    return None


# ---------------------------------------------------------------------------
# Report model
# ---------------------------------------------------------------------------


@dataclass
class Thresholds:
    min_wpm: float = 90.0
    max_wpm: float = 220.0
    silence_warn: float = 0.55
    silence_fail: float = 0.75
    longest_silence_warn: float = 6.0
    longest_silence_fail: float = 20.0
    clipping_warn: int = 100
    peak_fail: int = 500
    duration_tolerance: float = 0.02


@dataclass
class ChapterReport:
    index: int
    title: str
    source: str
    output: str
    exists: bool = False
    measured_seconds: float = 0.0
    manifest_seconds: float = 0.0
    words: int = 0
    wpm: float = 0.0
    stats: dict = field(default_factory=dict)
    issues: list[tuple[str, str]] = field(default_factory=list)

    @property
    def status(self) -> str:
        if any(level == FAIL for level, _ in self.issues):
            return FAIL
        if any(level == WARN for level, _ in self.issues):
            return "warn"
        return "ok"


def analyze_chapter(
    entry: dict,
    out_dir: Path,
    limits: Thresholds,
    *,
    dry_run: bool = False,
) -> ChapterReport:
    report = ChapterReport(
        index=int(entry.get("index") or 0),
        title=str(entry.get("title") or "?"),
        source=str(entry.get("source") or "?"),
        output=str(entry.get("output") or ""),
        manifest_seconds=float(entry.get("duration_seconds") or 0.0),
        words=int(entry.get("words") or 0),
        stats=dict(entry.get("stats") or {}),
    )
    is_chapter_dry_run = dry_run or entry.get("dry_run") or (not report.output and bool(entry.get("text_file")))
    if is_chapter_dry_run:
        text_rel = entry.get("text_file") or (f"text/{report.output}" if report.output.endswith(".txt") else "")
        if not text_rel:
            report.issues.append((FAIL, "no narration text file recorded in the manifest"))
            return report
        report.output = text_rel
        text_path = out_dir / text_rel
        report.exists = text_path.is_file()
        if not report.exists:
            report.issues.append((FAIL, f"missing narration text file: {text_rel}"))
            return report
        try:
            content = text_path.read_text(encoding="utf-8")
            if not content.strip():
                report.issues.append((FAIL, f"narration text file is empty: {text_rel}"))
                return report
        except OSError as exc:
            report.issues.append((FAIL, f"cannot read narration text file {text_rel}: {exc}"))
            return report
        est_sec = float(entry.get("estimated_seconds") or (report.words / 155.0 * 60.0 if report.words else 0.0))
        report.measured_seconds = round(est_sec, 2)
        report.manifest_seconds = report.measured_seconds
        if report.words and report.measured_seconds > 0:
            report.wpm = report.words / (report.measured_seconds / 60.0)
        return report

    if not report.output:
        report.issues.append((FAIL, "no audio recorded in the manifest"))
        return report
    path = out_dir / report.output
    report.exists = path.is_file()
    if not report.exists:
        report.issues.append((FAIL, f"missing file: {report.output}"))
        return report

    info = media_info(path)
    if info is None:
        report.issues.append((FAIL, "file cannot be parsed as WAV or MP3"))
        return report
    report.measured_seconds = info["seconds"]
    if report.measured_seconds < 1.0:
        report.issues.append((FAIL, f"audio is {report.measured_seconds:.2f}s long"))
    if info.get("channels") not in (None, 1):
        report.issues.append((WARN, f"{info['channels']} channels (expected mono)"))

    tolerance = max(0.1, limits.duration_tolerance * 5)
    if report.manifest_seconds > 0:
        delta = abs(report.measured_seconds - report.manifest_seconds) / report.manifest_seconds
        if delta > tolerance:
            report.issues.append(
                (
                    FAIL,
                    f"duration mismatch: file {report.measured_seconds:.1f}s vs "
                    f"manifest {report.manifest_seconds:.1f}s",
                )
            )
        elif delta > limits.duration_tolerance:
            report.issues.append(
                (
                    WARN,
                    f"duration drift {delta * 100:.1f}% vs the manifest "
                    f"({report.measured_seconds:.1f}s vs {report.manifest_seconds:.1f}s)",
                )
            )

    if report.words and report.measured_seconds > 0:
        report.wpm = report.words / (report.measured_seconds / 60.0)
        if report.wpm < limits.min_wpm:
            report.issues.append((WARN, f"slow narration: {report.wpm:.0f} wpm"))
        elif report.wpm > limits.max_wpm:
            report.issues.append((WARN, f"fast narration: {report.wpm:.0f} wpm"))

    stats = report.stats
    if stats:
        silence = float(stats.get("silence_ratio") or 0.0)
        if silence > limits.silence_fail:
            report.issues.append((FAIL, f"mostly silent: {silence * 100:.0f}% below threshold"))
        elif silence > limits.silence_warn:
            report.issues.append((WARN, f"high silence share: {silence * 100:.0f}%"))
        longest = float(stats.get("longest_silence_seconds") or 0.0)
        if longest > limits.longest_silence_fail:
            report.issues.append((FAIL, f"{longest:.1f}s of continuous silence"))
        elif longest > limits.longest_silence_warn:
            report.issues.append((WARN, f"{longest:.1f}s continuous silence run"))
        peak = int(stats.get("peak") or 0)
        if peak < limits.peak_fail:
            report.issues.append((FAIL, f"near-silent audio (peak {peak})"))
        clipped = int(stats.get("clipped_samples") or 0)
        if clipped > limits.clipping_warn:
            report.issues.append((WARN, f"{clipped} clipped samples"))
    else:
        report.issues.append((WARN, "no signal statistics recorded at synthesis time"))

    problems = entry.get("problems") or []
    if problems:
        report.issues.append((WARN, f"{len(problems)} narration chunk(s) failed"))
    return report


def analyze(
    out_dir: Path,
    book_dir: Path,
    limits: Thresholds,
    *,
    dry_run: bool = False,
) -> dict:
    """Analyze an audiobook output directory; returns the report as plain data."""

    manifest_path = out_dir / "manifest.json"
    if not manifest_path.is_file():
        raise FileNotFoundError(f"no manifest at {manifest_path}; run the generator first")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    entries = manifest.get("chapters") or {}
    is_dry_run = dry_run or bool(manifest.get("dry_run"))

    chapters = [
        analyze_chapter(entry, out_dir, limits, dry_run=is_dry_run)
        for entry in sorted(entries.values(), key=lambda e: int(e.get("index") or 0))
    ]
    issues: list[tuple[str, str]] = []
    for chapter in chapters:
        for level, message in chapter.issues:
            issues.append((level, f"#{chapter.index} {chapter.title}: {message}"))

    referenced = {chapter.output for chapter in chapters if chapter.output}
    if is_dry_run:
        text_dir = out_dir / "text"
        if text_dir.is_dir():
            for path in sorted(text_dir.glob("*.txt")):
                rel_posix = f"text/{path.name}"
                if rel_posix not in referenced:
                    issues.append((WARN, f"orphan narration text file not in manifest: {rel_posix}"))
    else:
        for path in sorted(out_dir.glob("*")):
            if path.suffix.lower() not in (".mp3", ".wav") or path.name in referenced:
                continue
            if path.name[:2].isdigit():
                issues.append((WARN, f"orphan audio file not in the manifest: {path.name}"))

    expected = None
    try:
        generator = _load_generator()
        expected = len(generator.load_chapters(book_dir))
    except Exception:  # noqa: BLE001 - coverage is best-effort
        expected = None
    if expected and len(chapters) < expected:
        issues.append((WARN, f"partial run: {len(chapters)} of {expected} book chapters present"))
    elif expected and len(chapters) > expected:
        issues.append((WARN, f"manifest has {len(chapters)} chapters, book has {expected}"))

    total_seconds = sum(c.measured_seconds for c in chapters)
    total_words = sum(c.words for c in chapters)
    report = {
        "ok": not any(level == FAIL for level, _ in issues),
        "dry_run": is_dry_run,
        "out_dir": str(out_dir),
        "book_title": manifest.get("book_title"),
        "engine": manifest.get("engine"),
        "engine_detail": manifest.get("engine_detail"),
        "schema_version": manifest.get("schema_version"),
        "chapters": [
            {
                "index": c.index,
                "title": c.title,
                "source": c.source,
                "output": c.output,
                "status": c.status,
                "exists": c.exists,
                "measured_seconds": round(c.measured_seconds, 2),
                "manifest_seconds": c.manifest_seconds,
                "words": c.words,
                "wpm": round(c.wpm, 1),
                "stats": c.stats,
                "issues": [f"[{level}] {message}" for level, message in c.issues],
            }
            for c in chapters
        ],
        "issues": [{"level": level, "message": message} for level, message in issues],
        "totals": {
            "chapters": len(chapters),
            "expected_chapters": expected,
            "words": total_words,
            "audio_seconds": round(total_seconds, 1),
            "average_wpm": round(total_words / (total_seconds / 60.0), 1) if total_seconds else 0.0,
            "fails": sum(1 for level, _ in issues if level == FAIL),
            "warnings": sum(1 for level, _ in issues if level == WARN),
        },
    }
    return report


# ---------------------------------------------------------------------------
# Presentation
# ---------------------------------------------------------------------------


def _fmt_seconds(seconds: float) -> str:
    minutes, secs = divmod(int(round(seconds)), 60)
    hours, minutes = divmod(minutes, 60)
    return f"{hours}h {minutes:02d}m" if hours else f"{minutes}m {secs:02d}s"


def render_text(report: dict) -> None:
    totals = report["totals"]
    is_dry_run = report.get("dry_run", False)
    if is_dry_run:
        print(
            f"Audiobook analysis (dry-run text): {report.get('book_title') or '?'}  "
            f"({report['out_dir']})"
        )
        print("-" * 92)
        print(
            f"{'#':>3}  {'Title':<48} {'Words':>6}  {'EstDur':>8}  Status"
        )
        print("-" * 92)
        for chapter in report["chapters"]:
            title = chapter["title"]
            if len(title) > 48:
                title = title[:45] + "..."
            print(
                f"{chapter['index']:>3}  {title:<48} {chapter['words']:>6}  "
                f"{_fmt_seconds(chapter['measured_seconds']):>8}  {chapter['status']}"
            )
        print("-" * 92)
        hours = totals["audio_seconds"] / 3600.0
        print(
            f"{totals['chapters']} chapter(s)  |  {totals['words']:,} words  |  "
            f"{hours:.2f} h est. narration  |  {totals['average_wpm']:.0f} wpm average  |  "
            f"{totals['fails']} fail(s), {totals['warnings']} warning(s)"
        )
    else:
        print(
            f"Audiobook analysis: {report.get('book_title') or '?'}  "
            f"engine={report.get('engine') or '?'}  ({report['out_dir']})"
        )
        print("-" * 108)
        print(
            f"{'#':>3}  {'Title':<44} {'WPM':>5}  {'Dur':>8}  {'Peak':>6}  {'RMS':>7}  "
            f"{'Sil%':>5}  {'MaxSil':>6}  Status"
        )
        print("-" * 108)
        for chapter in report["chapters"]:
            stats = chapter.get("stats") or {}
            title = chapter["title"]
            if len(title) > 44:
                title = title[:41] + "..."
            silence = float(stats.get("silence_ratio") or 0.0) * 100
            print(
                f"{chapter['index']:>3}  {title:<44} {chapter['wpm']:>5.0f}  "
                f"{chapter['measured_seconds']:>7.1f}s  {int(stats.get('peak') or 0):>6}  "
                f"{float(stats.get('rms') or 0):>7.1f}  {silence:>4.0f}%  "
                f"{float(stats.get('longest_silence_seconds') or 0):>5.1f}s  {chapter['status']}"
            )
        print("-" * 108)
        hours = totals["audio_seconds"] / 3600.0
        print(
            f"{totals['chapters']} chapter(s)  |  {totals['words']:,} words  |  "
            f"{hours:.2f} h audio  |  {totals['average_wpm']:.0f} wpm average  |  "
            f"{totals['fails']} fail(s), {totals['warnings']} warning(s)"
        )
    by_severity = [FAIL, WARN]
    for severity in by_severity:
        for issue in report["issues"]:
            if issue["level"] == severity:
                print(f"  [{severity}] {issue['message']}")
    if report["ok"]:
        msg = "PASS -- dry-run narration text verified" if is_dry_run else "PASS -- no failed checks"
        print(f"RESULT: {msg}")


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="analyze_audiobook.py",
        description="Quality analysis for a generated audiobook output directory.",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter,
    )
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR,
                        help="output directory containing manifest.json")
    parser.add_argument("--book-dir", type=Path, default=DEFAULT_BOOK_DIR,
                        help="manuscript root (used for coverage checks)")
    parser.add_argument("--json", action="store_true",
                        help="print the machine-readable report instead of a table")
    parser.add_argument("--dry-run", action="store_true",
                        help="analyze dry-run narration text files instead of audio")
    parser.add_argument("--min-wpm", type=float, default=90.0, help="slow-narration threshold")
    parser.add_argument("--max-wpm", type=float, default=220.0, help="fast-narration threshold")
    parser.add_argument("--silence-warn", type=float, default=0.55,
                        help="warn above this share of near-silent samples")
    parser.add_argument("--silence-fail", type=float, default=0.75,
                        help="fail above this share of near-silent samples")
    parser.add_argument("--longest-silence-warn", type=float, default=6.0,
                        help="warn above this longest silence run, in seconds")
    parser.add_argument("--longest-silence-fail", type=float, default=20.0,
                        help="fail above this longest silence run, in seconds")
    parser.add_argument("--clipping-warn", type=int, default=100,
                        help="warn above this many clipped samples per chapter")
    parser.add_argument("--duration-tolerance", type=float, default=0.02,
                        help="warn above this relative duration drift vs the manifest")
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        try:
            sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        except (OSError, ValueError):
            pass
    args = build_parser().parse_args(argv)
    limits = Thresholds(
        min_wpm=args.min_wpm,
        max_wpm=args.max_wpm,
        silence_warn=args.silence_warn,
        silence_fail=args.silence_fail,
        longest_silence_warn=args.longest_silence_warn,
        longest_silence_fail=args.longest_silence_fail,
        clipping_warn=args.clipping_warn,
        duration_tolerance=args.duration_tolerance,
    )
    try:
        report = analyze(args.out_dir, args.book_dir, limits, dry_run=args.dry_run)
    except FileNotFoundError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        render_text(report)
    return 0 if report["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
