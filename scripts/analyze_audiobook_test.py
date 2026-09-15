#!/usr/bin/env python3
"""Self-tests for ``scripts/analyze_audiobook.py``.

Fixtures are generated WAV/MP3 files plus a manifest dict in a temporary
directory, so the suite runs on a bare Python install (the MP3 cases are
skipped when ``lameenc`` is unavailable)::

    python scripts/analyze_audiobook_test.py
"""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
import wave
from pathlib import Path

sys.dont_write_bytecode = True

SCRIPT = Path(__file__).resolve().parent / "analyze_audiobook.py"
SPEC = importlib.util.spec_from_file_location("analyze_audiobook", SCRIPT)
analyze_audiobook = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
sys.modules[SPEC.name] = analyze_audiobook
SPEC.loader.exec_module(analyze_audiobook)

try:
    import lameenc as _lameenc_probe  # type: ignore[import-not-found]  # noqa: F401

    _HAS_LAMEENC = True
except ImportError:
    _HAS_LAMEENC = False


def write_wav(path: Path, seconds: float, *, amplitude: int = 4000, sample_rate: int = 24000) -> None:
    frames = int(seconds * sample_rate)
    value = int(amplitude).to_bytes(2, "little", signed=True)
    with wave.open(str(path), "wb") as writer:
        writer.setnchannels(1)
        writer.setsampwidth(2)
        writer.setframerate(sample_rate)
        writer.writeframes(value * frames)


def chapter_entry(index: int, output: str, *, seconds: float, words: int = 200, stats: dict | None = None) -> dict:
    entry = {
        "index": index,
        "title": f"Chapter {index}",
        "source": f"part-1/ch-{index}.md",
        "output": output,
        "duration_seconds": seconds,
        "words": words,
    }
    if stats is not None:
        entry["stats"] = stats
    return entry


def good_stats() -> dict:
    return {
        "peak": 20000,
        "rms": 3000.0,
        "silence_ratio": 0.2,
        "longest_silence_seconds": 1.2,
        "clipped_samples": 0,
        "sample_rate": 24000,
    }


class AnalysisTests(unittest.TestCase):
    def _run(self, out_dir: Path, entries: list[dict]) -> dict:
        (out_dir / "manifest.json").write_text(
            json.dumps({"schema_version": 1, "book_title": "Test", "chapters": {
                e["source"]: e for e in entries
            }}),
            encoding="utf-8",
        )
        limits = analyze_audiobook.Thresholds()
        return analyze_audiobook.analyze(out_dir, out_dir / "no-book", limits)

    def test_healthy_chapter_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_wav(out / "01-chapter.wav", 60.0)
            report = self._run(out, [chapter_entry(1, "01-chapter.wav", seconds=60.0, stats=good_stats())])
            self.assertTrue(report["ok"])
            self.assertEqual(report["chapters"][0]["status"], "ok")
            self.assertAlmostEqual(report["chapters"][0]["measured_seconds"], 60.0, delta=0.5)
            self.assertAlmostEqual(report["totals"]["average_wpm"], 200.0, delta=1.0)

    def test_missing_file_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            report = self._run(out, [chapter_entry(1, "01-gone.wav", seconds=60.0, stats=good_stats())])
            self.assertFalse(report["ok"])
            self.assertEqual(report["chapters"][0]["status"], "fail")
            self.assertIn("missing file", report["issues"][0]["message"])

    def test_silent_chapter_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_wav(out / "01-quiet.wav", 60.0)
            stats = good_stats()
            stats.update(peak=10, rms=1.0, silence_ratio=0.95, longest_silence_seconds=30.0)
            report = self._run(out, [chapter_entry(1, "01-quiet.wav", seconds=60.0, stats=stats)])
            self.assertFalse(report["ok"])
            messages = " ".join(issue["message"] for issue in report["issues"])
            self.assertIn("mostly silent", messages)
            self.assertIn("continuous silence", messages)

    def test_duration_mismatch_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_wav(out / "01-short.wav", 30.0)
            report = self._run(out, [chapter_entry(1, "01-short.wav", seconds=60.0, stats=good_stats())])
            self.assertFalse(report["ok"])
            self.assertIn("duration mismatch", report["issues"][0]["message"])

    def test_orphan_audio_is_flagged(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_wav(out / "01-chapter.wav", 60.0)
            write_wav(out / "99-orphan.wav", 5.0)
            report = self._run(out, [chapter_entry(1, "01-chapter.wav", seconds=60.0, stats=good_stats())])
            self.assertTrue(report["ok"])
            self.assertTrue(any("orphan" in issue["message"] for issue in report["issues"]))

    def test_manifest_total_is_not_required(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_wav(out / "01-chapter.wav", 60.0)
            report = self._run(out, [chapter_entry(1, "01-chapter.wav", seconds=60.0)])
            # Missing signal stats are a warning, not a failure.
            self.assertTrue(report["ok"])
            self.assertIn("no signal statistics", " ".join(i["message"] for i in report["issues"]))

    def test_main_exit_codes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            self.assertEqual(
                analyze_audiobook.main(["--out-dir", str(out), "--book-dir", str(out / "no-book")]), 2
            )
            write_wav(out / "01-chapter.wav", 60.0)
            (out / "manifest.json").write_text(
                json.dumps({"schema_version": 1, "chapters": {
                    "part-1/ch-1.md": chapter_entry(1, "01-chapter.wav", seconds=60.0, stats=good_stats())
                }}),
                encoding="utf-8",
            )
            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                code = analyze_audiobook.main(
                    ["--out-dir", str(out), "--book-dir", str(out / "no-book"), "--json"]
                )
            self.assertEqual(code, 0)
            payload = json.loads(buffer.getvalue())
            self.assertTrue(payload["ok"])
            self.assertEqual(payload["totals"]["chapters"], 1)

    def test_manifest_missing_file_returns_failure(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            report = self._run(out, [chapter_entry(1, "01-gone.wav", seconds=60.0)])
            buffer = io.StringIO()
            with contextlib.redirect_stdout(buffer):
                code = analyze_audiobook.main(
                    ["--out-dir", str(out), "--book-dir", str(out / "no-book"), "--json"]
                )
            self.assertEqual(code, 1)
            self.assertFalse(report["ok"])


@unittest.skipUnless(_HAS_LAMEENC, "lameenc not installed")
class Mp3ProbeTests(unittest.TestCase):
    def test_mp3_frame_walk_measures_duration(self) -> None:
        generator = analyze_audiobook._load_generator()
        with tempfile.TemporaryDirectory() as tmp:
            wav_path = Path(tmp) / "tone.wav"
            mp3_path = Path(tmp) / "tone.mp3"
            write_wav(wav_path, 2.0)
            generator.LameencMp3Encoder().encode(wav_path, mp3_path)
            info = analyze_audiobook.mp3_info(mp3_path)
            self.assertIsNotNone(info)
            self.assertAlmostEqual(info["seconds"], 2.0, delta=0.15)
            self.assertEqual(info["sample_rate"], 24000)
            self.assertGreater(info["average_bitrate_kbps"], 24)
            self.assertLess(info["average_bitrate_kbps"], 320)

    def test_mp3_chapter_passes_analysis(self) -> None:
        generator = analyze_audiobook._load_generator()
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            wav_path = out / "tmp.wav"
            write_wav(wav_path, 30.0)
            generator.LameencMp3Encoder().encode(wav_path, out / "01-chapter.mp3")
            wav_path.unlink()
            (out / "manifest.json").write_text(
                json.dumps({"schema_version": 1, "chapters": {
                    "part-1/ch-1.md": chapter_entry(1, "01-chapter.mp3", seconds=30.0, stats=good_stats())
                }}),
                encoding="utf-8",
            )
            report = analyze_audiobook.analyze(out, out / "no-book", analyze_audiobook.Thresholds())
            self.assertTrue(report["ok"])
            self.assertAlmostEqual(report["chapters"][0]["measured_seconds"], 30.0, delta=1.0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
