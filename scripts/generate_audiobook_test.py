#!/usr/bin/env python3
"""Self-tests for ``scripts/generate_audiobook.py``.

Fixtures are inline strings plus temporary directories, and the book-conversion
tests read the real ``book/`` tree when it is present, so the suite runs on a
bare Python install from any directory and in the CI hygiene job::

    python scripts/generate_audiobook_test.py
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import importlib.util
import io
import json
import os
import shutil
import sys
import tempfile
import types
import unittest
import wave
from pathlib import Path

# Keep the import from rewriting scripts/__pycache__.
sys.dont_write_bytecode = True

SCRIPT = Path(__file__).resolve().parent / "generate_audiobook.py"
SPEC = importlib.util.spec_from_file_location("generate_audiobook", SCRIPT)
generate_audiobook = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
sys.modules[SPEC.name] = generate_audiobook  # dataclasses resolve via sys.modules
SPEC.loader.exec_module(generate_audiobook)

BOOK_DIR = SCRIPT.parent.parent / "book"

try:
    import lameenc as _lameenc_probe  # type: ignore[import-not-found]  # noqa: F401

    _HAS_LAMEENC = True
except ImportError:
    _HAS_LAMEENC = False

SUMMARY_FIXTURE = """\
# Summary

[The Native Contract](front/00-title.md)
[Preface](front/01-preface.md)

# Part I — Foundations

- [Part I — Foundations](part-1-foundations/00-part-intro.md)
- [Chapter 1: Why Native](part-1-foundations/ch-01-why-native.md)
- [Chapter 2: The Rust GUI Landscape](part-1-foundations/ch-02-rust-gui-landscape.md)

# Appendices

- [Appendix A: Widget Quick Reference](appendices/ap-a-widget-quick-reference.md)
- [Maintenance log](meta/polish-log.md)
"""


class SummaryTests(unittest.TestCase):
    def _build_book(self, files: list[str]) -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for rel in files:
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("# stub\n", encoding="utf-8")
        return root

    def test_parse_summary_reads_reading_order_and_parts(self) -> None:
        root = self._build_book([
            "front/00-title.md",
            "front/01-preface.md",
            "part-1-foundations/00-part-intro.md",
            "part-1-foundations/ch-01-why-native.md",
            "part-1-foundations/ch-02-rust-gui-landscape.md",
            "appendices/ap-a-widget-quick-reference.md",
            "meta/polish-log.md",
        ])
        chapters = generate_audiobook.parse_summary(SUMMARY_FIXTURE, root)
        self.assertEqual([c.index for c in chapters], [1, 2, 3, 4, 5, 6])
        self.assertEqual(chapters[0].title, "The Native Contract")
        self.assertEqual(chapters[0].part, "")
        self.assertEqual(chapters[3].title, "Chapter 1: Why Native")
        self.assertEqual(chapters[3].part, "Part I — Foundations")
        self.assertEqual(chapters[5].rel, "appendices/ap-a-widget-quick-reference.md")
        # meta/ is maintenance material, not narration.
        self.assertNotIn("meta/polish-log.md", [c.rel for c in chapters])

    def test_missing_files_are_skipped(self) -> None:
        root = self._build_book(["front/00-title.md"])
        chapters = generate_audiobook.parse_summary(SUMMARY_FIXTURE, root)
        self.assertEqual([c.rel for c in chapters], ["front/00-title.md"])

    def test_selection_ranges_and_open_ended(self) -> None:
        parse = generate_audiobook.parse_chapter_selection
        self.assertEqual(parse("1-3,7", 10), [1, 2, 3, 7])
        self.assertEqual(parse("8-", 10), [8, 9, 10])
        self.assertEqual(parse(" 2 , 2 ", 5), [2])
        self.assertEqual(parse("", 5), [])
        with self.assertRaises(generate_audiobook.AudiobookError):
            parse("nope", 5)

    def test_voice_rotation_changes_at_book_part_boundaries(self) -> None:
        chapters = [
            generate_audiobook.Chapter(1, "Title", "front/title.md", Path("title.md"), ""),
            generate_audiobook.Chapter(2, "Preface", "front/preface.md", Path("preface.md"), ""),
            generate_audiobook.Chapter(3, "Part I", "part-1/intro.md", Path("intro.md"), "Part I"),
            generate_audiobook.Chapter(4, "Chapter 1", "part-1/one.md", Path("one.md"), "Part I"),
            generate_audiobook.Chapter(5, "Part II", "part-2/intro.md", Path("intro.md"), "Part II"),
            generate_audiobook.Chapter(6, "Appendix", "appendices/a.md", Path("a.md"), "Appendices"),
        ]
        plan = generate_audiobook.chapter_voice_plan(chapters, "kokoro-onnx", None, "")
        self.assertEqual(
            list(plan.values()),
            ["af_bella", "af_bella", "am_fenrir", "am_fenrir", "bf_emma", "bm_george"],
        )

    def test_explicit_kokoro_voice_disables_rotation(self) -> None:
        chapter = generate_audiobook.Chapter(
            1, "Title", "front/title.md", Path("title.md"), ""
        )
        plan = generate_audiobook.chapter_voice_plan(
            [chapter], "kokoro-onnx", "am_fenrir", ""
        )
        self.assertEqual(plan, {chapter.rel: "am_fenrir"})


class MarkdownTests(unittest.TestCase):
    def convert(self, text: str, **kwargs):
        return generate_audiobook.markdown_to_blocks(text, **kwargs)

    def joined(self, text: str, **kwargs) -> str:
        return "\n".join(b.text for b in self.convert(text, **kwargs))

    def test_code_and_tables_are_dropped(self) -> None:
        md = (
            "Prose before.\n\n"
            "```rust\nlet code_line = 1;\n```\n\n"
            "```mermaid\nflowchart LR\n  A --> B\n```\n\n"
            "| Group | Variants |\n|---|---|\n| Text | `Label` |\n\n"
            "Prose after.\n"
        )
        text = self.joined(md)
        self.assertIn("Prose before.", text)
        self.assertIn("Prose after.", text)
        self.assertNotIn("code_line", text)
        self.assertNotIn("flowchart", text)
        self.assertNotIn("Group", text)

    def test_read_code_keeps_code_but_not_mermaid(self) -> None:
        md = "```rust\nlet keep = 1;\n```\n\n```mermaid\nflowchart LR\n```\n"
        text = self.joined(md, read_code=True)
        self.assertIn("let keep = 1;", text)
        self.assertNotIn("flowchart", text)

    def test_links_images_and_footnotes(self) -> None:
        md = (
            "See [the roadmap](docs/x.md) and ![a diagram](img.png) for detail.[^1]\n\n"
            "[^1]: footnote body text.\n"
        )
        text = self.joined(md)
        self.assertIn("the roadmap", text)
        self.assertNotIn("docs/x.md", text)
        self.assertNotIn("a diagram", text)
        self.assertNotIn("footnote body", text)
        self.assertNotIn("[^1]", text)

    def test_emphasis_and_identifiers(self) -> None:
        md = "Use **bold** and *italic* and `set_background_color` and _emph_ words.\n"
        text = self.joined(md)
        self.assertIn("bold", text)
        self.assertIn("italic", text)
        self.assertIn("emph", text)
        self.assertNotIn("*", text)
        self.assertNotIn("`", text)
        self.assertIn("set_background_color", text)

    def test_headings_become_blocks_and_roman_numerals(self) -> None:
        blocks = generate_audiobook.markdown_to_blocks(
            "# Part I — Foundations\n\nThe text.\n"
        )
        self.assertEqual(blocks[0].kind, "heading")
        self.assertEqual(blocks[0].text, "Part one, Foundations.")

    def test_symbols_and_dashes(self) -> None:
        text = self.joined(
            "Ranges B-154–B-157 and P0–P2, the seam — the trait, Ui::new, "
            "~5 MB, 50% and e.g. lists.\n"
        )
        self.assertIn("B-154 to B-157", text)
        self.assertIn("P0 to P2", text)
        self.assertIn("the seam, the trait", text)
        self.assertIn("Ui new", text)
        self.assertIn("approximately 5 MB", text)
        self.assertIn("50 percent", text)
        self.assertIn("for example", text)

    def test_sources_line_skipped_by_default(self) -> None:
        md = "Body text.\n\n*Sources:* src/widgets.rs, src/ui.rs.\n"
        self.assertNotIn("Sources", self.joined(md))
        self.assertIn("Sources", self.joined(md, skip_sources=False))

    def test_list_items_and_blockquotes(self) -> None:
        md = "- First item\n- Second item\n\n> **Platform note.** GTK paints via CSS.\n"
        blocks = self.convert(md)
        self.assertEqual([b.kind for b in blocks], ["item", "item", "paragraph"])
        self.assertIn("Platform note.", blocks[2].text)

    def test_frontmatter_and_html_comments(self) -> None:
        md = "---\ntitle: x\n---\n\n<!-- comment -->\n\nReal text.\n"
        self.assertEqual(self.joined(md).strip(), "Real text.")

    def test_title_matching_suppresses_duplicate_announcement(self) -> None:
        matches = generate_audiobook._titles_match
        speak = generate_audiobook._speakable
        self.assertTrue(matches(speak("Chapter 1: Why Native"), speak("Chapter 1 — Why Native")))
        self.assertTrue(matches(speak("Part I — Foundations"), speak("Part I: Foundations")))
        self.assertFalse(matches(speak("Preface"), speak("Chapter 1, Why Native")))


class ChunkingTests(unittest.TestCase):
    def test_chunks_stay_under_budget_and_keep_words(self) -> None:
        sentence = "This is a deliberately ordinary sentence for chunking. "
        text = (sentence * 40).strip()
        chunks = generate_audiobook.chunk_text(text, max_chars=200)
        self.assertTrue(chunks)
        for chunk in chunks:
            self.assertLessEqual(len(chunk), 200)
        self.assertEqual(" ".join(chunks).split(), text.split())

    def test_long_sentence_is_repacked(self) -> None:
        text = ("alpha, " * 200).strip()
        chunks = generate_audiobook.chunk_text(text, max_chars=120)
        self.assertGreater(len(chunks), 1)
        for chunk in chunks:
            self.assertLessEqual(len(chunk), 120)
        self.assertEqual(" ".join(chunks).split(), text.split())

    def test_slugify_is_windows_safe(self) -> None:
        slugify = generate_audiobook.slugify
        self.assertEqual(
            slugify("Chapter 5 — The Widget Model: Ui::new"),
            "chapter-5-the-widget-model-ui-new",
        )
        self.assertEqual(slugify("   "), "chapter")
        self.assertLessEqual(len(slugify("x" * 200)), 60)


class StubEngine(generate_audiobook.TtsEngine):
    """Deterministic engine double: 0.1 s of constant audible PCM per chunk."""

    name = "stub"
    sample_rate = 8000

    def __init__(self, fail_all: bool = False) -> None:
        self.fail_all = fail_all
        self.calls: list[str] = []

    def synthesize(self, text: str) -> bytes:
        self.calls.append(text)
        if self.fail_all:
            raise RuntimeError("stub failure")
        return int(1000).to_bytes(2, "little", signed=True) * 800


class AssemblyTests(unittest.TestCase):
    def test_write_chapter_audio_produces_wav_with_gaps(self) -> None:
        blocks = [
            generate_audiobook.NarrationBlock("First paragraph here.", "paragraph"),
            generate_audiobook.NarrationBlock("A heading", "heading"),
            generate_audiobook.NarrationBlock("Second paragraph here.", "paragraph"),
        ]
        engine = StubEngine()
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "01-test.wav"
            result = generate_audiobook.write_chapter_audio(
                engine,
                blocks,
                target,
                paragraph_gap_ms=100,
                heading_gap_ms=200,
                max_chars=400,
            )
            self.assertFalse(result.skipped)
            self.assertTrue(target.is_file())
            self.assertEqual(result.words, 8)
            with wave.open(str(target)) as handle:
                frames = handle.getnframes()
                rate = handle.getframerate()
                self.assertEqual(handle.getnchannels(), 1)
            # 3 chunks * 0.1 s of speech + a 0.1 s and a 0.2 s gap.
            self.assertAlmostEqual(frames / rate, 0.6, delta=0.02)

    def test_all_failed_synthesis_is_reported_not_silence(self) -> None:
        blocks = [generate_audiobook.NarrationBlock("Will fail.", "paragraph")]
        engine = StubEngine(fail_all=True)
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "01-test.wav"
            result = generate_audiobook.write_chapter_audio(
                engine,
                blocks,
                target,
                paragraph_gap_ms=100,
                heading_gap_ms=200,
                max_chars=400,
            )
            self.assertTrue(result.skipped)
            self.assertFalse(target.exists())
            self.assertTrue(result.problems)

    def test_write_chapter_audio_records_speech_stats(self) -> None:
        blocks = [generate_audiobook.NarrationBlock("Stats check here.", "paragraph")]
        engine = StubEngine()
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "01-stats.wav"
            result = generate_audiobook.write_chapter_audio(
                engine,
                blocks,
                target,
                paragraph_gap_ms=100,
                heading_gap_ms=200,
                max_chars=400,
            )
            self.assertFalse(result.skipped)
            self.assertEqual(result.stats["peak"], 1000)
            self.assertEqual(result.stats["sample_rate"], 8000)
            self.assertLess(result.stats["silence_ratio"], 0.01)

    def test_all_silent_synthesis_is_not_shipped(self) -> None:
        class SilentEngine(generate_audiobook.TtsEngine):
            name = "silent"
            sample_rate = 8000

            def synthesize(self, text: str) -> bytes:
                return b"\x00\x00" * 800

        blocks = [generate_audiobook.NarrationBlock("Silent output.", "paragraph")]
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp) / "01-silent.wav"
            result = generate_audiobook.write_chapter_audio(
                SilentEngine(),
                blocks,
                target,
                paragraph_gap_ms=100,
                heading_gap_ms=200,
                max_chars=400,
            )
            self.assertTrue(result.skipped)
            self.assertFalse(target.exists())


class EncoderAndResumeTests(unittest.TestCase):
    def test_default_output_format_is_mp3(self) -> None:
        args = generate_audiobook.build_parser().parse_args([])
        self.assertEqual(args.format, "mp3")
        self.assertEqual(args.jobs, 1)
        self.assertIsNone(args.voice)

    def test_wav_duration_reads_frame_count(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "tone.wav"
            with wave.open(str(path), "wb") as writer:
                writer.setnchannels(1)
                writer.setsampwidth(2)
                writer.setframerate(8000)
                writer.writeframes(b"\x00\x01" * 4000)
            self.assertAlmostEqual(
                generate_audiobook._wav_duration(path), 0.5, delta=0.001
            )

    def test_chapter_needs_render_respects_existing_outputs(self) -> None:
        chapter = generate_audiobook.Chapter(
            index=3, title="Test Chapter", rel="part-1/t.md", path=Path("t.md"), part="Part I"
        )
        args = argparse.Namespace(force=False, format="mp3")
        narration_hash = generate_audiobook.narration_sha256(
            [generate_audiobook.NarrationBlock("Test narration.")]
        )
        manifest = {"chapters": {chapter.rel: {"narration_sha256": narration_hash}}}
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            self.assertTrue(generate_audiobook._chapter_needs_render(chapter, args, out))
            wav_name = generate_audiobook._chapter_output_name(chapter, "wav")
            (out / wav_name).write_bytes(b"RIFF")
            self.assertFalse(
                generate_audiobook._chapter_needs_render(
                    chapter, args, out, manifest, narration_hash
                )
            )
            (out / generate_audiobook._chapter_output_name(chapter, "mp3")).write_bytes(b"ID3")
            self.assertFalse(
                generate_audiobook._chapter_needs_render(
                    chapter, args, out, manifest, narration_hash
                )
            )
            args.force = True
            self.assertTrue(generate_audiobook._chapter_needs_render(chapter, args, out))

    def test_chapter_needs_render_requires_matching_narration_hash(self) -> None:
        chapter = generate_audiobook.Chapter(
            index=3, title="Test Chapter", rel="part-1/t.md", path=Path("t.md"), part="Part I"
        )
        args = argparse.Namespace(force=False, format="mp3")
        blocks = [generate_audiobook.NarrationBlock("Current narration.")]
        narration_hash = generate_audiobook.narration_sha256(blocks)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            (out / "03-test-chapter.mp3").write_bytes(b"ID3")
            stale_manifest = {"chapters": {chapter.rel: {"narration_sha256": "old"}}}
            self.assertTrue(
                generate_audiobook._chapter_needs_render(
                    chapter, args, out, stale_manifest, narration_hash
                )
            )
            current_manifest = {"chapters": {chapter.rel: {"narration_sha256": narration_hash}}}
            self.assertFalse(
                generate_audiobook._chapter_needs_render(
                    chapter, args, out, current_manifest, narration_hash
                )
            )

    def test_chapter_needs_render_requires_matching_voice(self) -> None:
        chapter = generate_audiobook.Chapter(
            index=3, title="Test Chapter", rel="part-1/t.md", path=Path("t.md"), part="Part I"
        )
        args = argparse.Namespace(force=False, format="mp3")
        narration_hash = generate_audiobook.narration_sha256(
            [generate_audiobook.NarrationBlock("Test narration.")]
        )
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            (out / "03-test-chapter.mp3").write_bytes(b"ID3")
            manifest = {
                "chapters": {
                    chapter.rel: {
                        "narration_sha256": narration_hash,
                        "voice": "af_bella",
                    }
                }
            }
            self.assertTrue(
                generate_audiobook._chapter_needs_render(
                    chapter, args, out, manifest, narration_hash, "am_fenrir"
                )
            )
            self.assertFalse(
                generate_audiobook._chapter_needs_render(
                    chapter, args, out, manifest, narration_hash, "af_bella"
                )
            )

    def test_chapter_needs_render_adopts_newer_legacy_output(self) -> None:
        args = argparse.Namespace(force=False, format="mp3")
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            source = out / "chapter.md"
            source.write_text("# Test\n", encoding="utf-8")
            chapter = generate_audiobook.Chapter(
                index=3, title="Test Chapter", rel="part-1/t.md", path=source, part="Part I"
            )
            output = out / "03-test-chapter.mp3"
            output.write_bytes(b"ID3")
            self.assertFalse(generate_audiobook._chapter_needs_render(chapter, args, out))

    def test_select_mp3_encoder_requires_an_encoder(self) -> None:
        if shutil.which("ffmpeg") is not None or _HAS_LAMEENC:
            self.skipTest("an MP3 encoder is installed")
        with self.assertRaises(generate_audiobook.AudiobookError):
            generate_audiobook.select_mp3_encoder()

    def test_effective_threads_splits_cores_across_jobs(self) -> None:
        import os as os_module

        auto = generate_audiobook._effective_threads(
            argparse.Namespace(threads=0, jobs=1)
        )
        self.assertEqual(auto, 0)
        split = generate_audiobook._effective_threads(
            argparse.Namespace(threads=0, jobs=3)
        )
        self.assertEqual(split, max(2, (os_module.cpu_count() or 4) // 3))
        explicit = generate_audiobook._effective_threads(
            argparse.Namespace(threads=5, jobs=3)
        )
        self.assertEqual(explicit, 5)


class StubPiperEngine(generate_audiobook.TtsEngine):
    """Piper double: no piper-tts needed to exercise engine selection."""

    name = "piper"

    def __init__(self, model_path: Path, speed: float) -> None:
        self.model_path = Path(model_path)
        self.speed = speed

    def describe(self) -> str:
        return f"piper model={self.model_path.name} speed={self.speed}"


class EngineFallbackTests(unittest.TestCase):
    """B-996: ``--engine auto`` falls back to piper on model-acquisition
    failure, while an explicit engine request still fails hard."""

    def _stub_import(self, name: str, module_type: object) -> None:
        previous = sys.modules.get(name, None)
        sys.modules[name] = module_type  # type: ignore[assignment]
        if previous is None:
            self.addCleanup(sys.modules.pop, name, None)
        else:
            self.addCleanup(sys.modules.__setitem__, name, previous)

    def _stub_piper_engine(self) -> None:
        original = generate_audiobook.PiperEngine
        generate_audiobook.PiperEngine = StubPiperEngine
        self.addCleanup(setattr, generate_audiobook, "PiperEngine", original)

    def _run_build_engine(self, extra: list[str], cache: Path):
        args = generate_audiobook.build_parser().parse_args(
            ["--no-download", *extra]
        )
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            engine = generate_audiobook.build_engine(args, cache)
        return engine, output.getvalue()

    def _piper_model(self, root: Path) -> Path:
        root.mkdir(parents=True, exist_ok=True)
        model = root / "en_US-lessac-medium.onnx"
        model.write_bytes(b"stub")
        return model

    def test_auto_falls_back_to_piper_when_kokoro_model_files_are_missing(self) -> None:
        self._stub_import("kokoro_onnx", types.ModuleType("kokoro_onnx"))
        self._stub_import("piper", types.ModuleType("piper"))
        self._stub_piper_engine()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            model = self._piper_model(root / "piper-cache")
            cache = root / "empty-kokoro-cache"
            engine, output = self._run_build_engine(
                ["--engine", "auto", "--cache-dir", str(cache), "--piper-model", str(model)],
                cache,
            )
        self.assertEqual(engine.name, "piper")
        self.assertIn("Skipping kokoro-onnx (--engine auto): model files not found", output)
        self.assertIn("Engine: piper model=en_US-lessac-medium.onnx", output)

    def test_auto_falls_back_to_piper_when_kokoro_is_not_importable(self) -> None:
        # ``None`` in sys.modules makes ``import kokoro_onnx`` raise ImportError
        # no matter what is installed in the running interpreter.
        self._stub_import("kokoro_onnx", None)
        self._stub_import("piper", types.ModuleType("piper"))
        self._stub_piper_engine()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            model = self._piper_model(root / "piper-cache")
            engine, output = self._run_build_engine(
                [
                    "--engine", "auto", "--cache-dir", str(root / "cache"),
                    "--piper-model", str(model),
                ],
                root,
            )
        self.assertEqual(engine.name, "piper")
        self.assertIn("Skipping kokoro-onnx (--engine auto): kokoro-onnx not installed", output)

    def test_explicit_kokoro_still_raises_when_model_files_are_missing(self) -> None:
        self._stub_import("kokoro_onnx", types.ModuleType("kokoro_onnx"))
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp) / "empty-cache"
            args = generate_audiobook.build_parser().parse_args(
                ["--engine", "kokoro-onnx", "--no-download", "--cache-dir", str(cache)]
            )
            with self.assertRaises(generate_audiobook.AudiobookError) as caught:
                generate_audiobook.build_engine(args, cache)
        message = str(caught.exception)
        self.assertIn("model files not found and --no-download is set", message)
        self.assertIn("kokoro-v1.0.onnx", message)
        self.assertNotIsInstance(caught.exception, generate_audiobook.EngineUnavailable)

    def test_auto_reports_a_skip_when_no_candidate_can_start(self) -> None:
        self._stub_import("kokoro_onnx", types.ModuleType("kokoro_onnx"))
        self._stub_import("piper", None)  # not importable, whatever is installed
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp) / "empty-cache"
            cache.mkdir()
            args = generate_audiobook.build_parser().parse_args(
                ["--engine", "auto", "--no-download", "--cache-dir", str(cache)]
            )
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                with self.assertRaises(generate_audiobook.AudiobookError) as caught:
                    generate_audiobook.build_engine(args, cache)
        self.assertIn(
            "Skipping kokoro-onnx (--engine auto): model files not found",
            output.getvalue(),
        )
        message = str(caught.exception)
        self.assertIn("no usable TTS engine found", message)
        self.assertIn("- kokoro-onnx: model files not found", message)
        self.assertIn("- piper: piper-tts not installed", message)


MINI_SUMMARY = """\
# Summary

[The Native Contract](front/00-title.md)
[Preface](front/01-preface.md)
"""


class DigestMp3Encoder(generate_audiobook.Mp3Encoder):
    """Encoder double: records calls and fingerprints the source WAV bytes."""

    name = "digest"

    def __init__(self) -> None:
        self.calls: list[str] = []

    def encode(self, wav_path: Path, mp3_path: Path) -> None:
        self.calls.append(wav_path.name)
        digest = hashlib.sha256(wav_path.read_bytes()).hexdigest()
        mp3_path.write_bytes(b"ID3" + digest.encode("ascii"))


class SequentialEncoderGuardTests(unittest.TestCase):
    """B-538: the --jobs 1 path must never leave a stale MP3 behind."""

    def _mini_book(self, preface_text: str) -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name) / "book"
        (root / "front").mkdir(parents=True)
        (root / "SUMMARY.md").write_text(MINI_SUMMARY, encoding="utf-8")
        (root / "front" / "00-title.md").write_text(
            "# The Native Contract\n\nA tiny smoke manuscript.\n", encoding="utf-8"
        )
        (root / "front" / "01-preface.md").write_text(preface_text, encoding="utf-8")
        return root

    def _patch_engine_and_encoder(self, engine, encoder) -> None:
        original = (generate_audiobook.build_engine, generate_audiobook.select_mp3_encoder)
        generate_audiobook.build_engine = lambda args, cache: engine
        generate_audiobook.select_mp3_encoder = lambda: encoder

        def restore() -> None:
            generate_audiobook.build_engine, generate_audiobook.select_mp3_encoder = original

        self.addCleanup(restore)

    def _make_out_dir(self) -> Path:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        return Path(tmp.name) / "out"

    def test_sequential_rerun_reencodes_chapter_with_stale_mp3(self) -> None:
        book = self._mini_book("# Preface\n\nOriginal narration text.\n")
        out = self._make_out_dir()
        engine = StubEngine()
        encoder = DigestMp3Encoder()
        self._patch_engine_and_encoder(engine, encoder)

        def run(chapters: str) -> int:
            return generate_audiobook.main(
                ["--book-dir", str(book), "--out-dir", str(out), "--chapters", chapters]
            )

        self.assertEqual(run("1-2"), 0)
        self.assertEqual(encoder.calls, ["01-the-native-contract.wav", "02-preface.wav"])
        stale_mp3 = (out / "02-preface.mp3").read_bytes()
        kept_mp3 = (out / "01-the-native-contract.mp3").read_bytes()

        # A narration change must replace the previous MP3, not sit behind it.
        (book / "front" / "01-preface.md").write_text(
            "# Preface\n\nOriginal narration text.\n\nA new closing paragraph arrives.\n",
            encoding="utf-8",
        )
        encoder.calls.clear()
        self.assertEqual(run("1-2"), 0)

        self.assertIn("02-preface.wav", encoder.calls)
        self.assertNotIn("01-the-native-contract.wav", encoder.calls)  # unchanged: cached
        self.assertNotEqual((out / "02-preface.mp3").read_bytes(), stale_mp3)
        self.assertEqual((out / "01-the-native-contract.mp3").read_bytes(), kept_mp3)
        manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
        entry = manifest["chapters"]["front/01-preface.md"]
        self.assertEqual(entry["output"], "02-preface.mp3")

    def _interrupted_state(self, book: Path, out: Path, *, wav_age: float, mp3_age: float):
        """Leave a chapter WAV behind and drop its manifest output record.

        ``wav_age``/``mp3_age`` are seconds in the past, so the MP3 can be
        placed before or after the WAV to simulate the two recovery states.
        """

        chapter = next(
            c for c in generate_audiobook.load_chapters(book) if c.rel == "front/01-preface.md"
        )
        wav_path = out / generate_audiobook._chapter_output_name(chapter, "wav")
        mp3_path = out / generate_audiobook._chapter_output_name(chapter, "mp3")
        blocks = [generate_audiobook.NarrationBlock("Leftover narration audio.", "paragraph")]
        generate_audiobook.write_chapter_audio(
            StubEngine(), blocks, wav_path, paragraph_gap_ms=100, heading_gap_ms=200, max_chars=400
        )
        now = os.path.getmtime(mp3_path) + 1.0
        os.utime(wav_path, (now - wav_age, now - wav_age))
        os.utime(mp3_path, (now - mp3_age, now - mp3_age))
        manifest_path = out / "manifest.json"
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
        manifest["chapters"][chapter.rel].pop("output", None)
        manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        return wav_path, mp3_path

    def test_sequential_resume_keeps_mp3_encoded_after_its_wav(self) -> None:
        book = self._mini_book("# Preface\n\nOriginal narration text.\n")
        out = self._make_out_dir()
        engine = StubEngine()
        encoder = DigestMp3Encoder()
        self._patch_engine_and_encoder(engine, encoder)

        def run(chapters: str) -> int:
            return generate_audiobook.main(
                ["--book-dir", str(book), "--out-dir", str(out), "--chapters", chapters]
            )

        self.assertEqual(run("1-2"), 0)

        # MP3 newer than its leftover WAV: the encode from that WAV already ran.
        wav_path, mp3_path = self._interrupted_state(book, out, wav_age=10.0, mp3_age=5.0)
        before = mp3_path.read_bytes()
        encoder.calls.clear()
        self.assertEqual(run("2"), 0)

        self.assertEqual(encoder.calls, [])
        self.assertEqual(mp3_path.read_bytes(), before)
        self.assertFalse(wav_path.exists())  # consumed, not orphaned
        manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["chapters"]["front/01-preface.md"]["output"], "02-preface.mp3")

    def test_sequential_reuse_reencodes_when_mp3_predates_leftover_wav(self) -> None:
        book = self._mini_book("# Preface\n\nOriginal narration text.\n")
        out = self._make_out_dir()
        engine = StubEngine()
        encoder = DigestMp3Encoder()
        self._patch_engine_and_encoder(engine, encoder)

        def run(chapters: str) -> int:
            return generate_audiobook.main(
                ["--book-dir", str(book), "--out-dir", str(out), "--chapters", chapters]
            )

        self.assertEqual(run("1-2"), 0)

        # MP3 older than the leftover WAV cannot contain that WAV's audio.
        wav_path, mp3_path = self._interrupted_state(book, out, wav_age=5.0, mp3_age=10.0)
        expected = b"ID3" + hashlib.sha256(wav_path.read_bytes()).hexdigest().encode("ascii")
        encoder.calls.clear()
        self.assertEqual(run("2"), 0)

        self.assertEqual(encoder.calls, ["02-preface.wav"])
        self.assertEqual(mp3_path.read_bytes(), expected)
        self.assertFalse(wav_path.exists())


class VoiceRotationIntegrationTests(unittest.TestCase):
    def test_generation_applies_one_voice_per_part(self) -> None:
        class RecordingKokoroEngine(generate_audiobook.KokoroOnnxEngine):
            def __init__(self) -> None:
                self.voice = "af_heart"
                self.speed = 1.0
                self.lang = "en-us"
                self.sample_rate = 8000
                self.calls: list[str] = []

            def describe(self) -> str:
                return f"kokoro-onnx voice={self.voice} speed={self.speed}"

            def synthesize(self, text: str) -> bytes:
                self.calls.append(self.voice)
                return int(1000).to_bytes(2, "little", signed=True) * 800

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "book"
            out = Path(tmp) / "out"
            files = {
                "front/title.md": "# Title\n\nOpening narration.\n",
                "part-1/intro.md": "# Part I\n\nFirst section narration.\n",
                "part-2/intro.md": "# Part II\n\nSecond section narration.\n",
            }
            for rel, text in files.items():
                path = root / rel
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(text, encoding="utf-8")
            (root / "SUMMARY.md").write_text(
                "# Summary\n\n[Title](front/title.md)\n\n"
                "# Part I — Foundations\n\n- [Part I](part-1/intro.md)\n\n"
                "# Part II — Applications\n\n- [Part II](part-2/intro.md)\n",
                encoding="utf-8",
            )
            engine = RecordingKokoroEngine()
            original = generate_audiobook.build_engine
            generate_audiobook.build_engine = lambda args, cache: engine
            self.addCleanup(setattr, generate_audiobook, "build_engine", original)

            code = generate_audiobook.main([
                "--book-dir", str(root),
                "--out-dir", str(out),
                "--format", "wav",
            ])

            self.assertEqual(code, 0)
            voice_runs = [
                voice
                for index, voice in enumerate(engine.calls)
                if index == 0 or voice != engine.calls[index - 1]
            ]
            self.assertEqual(voice_runs, ["af_bella", "am_fenrir", "bf_emma"])
            manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(
                [
                    manifest["chapters"][rel]["voice"]
                    for rel in files
                ],
                ["af_bella", "am_fenrir", "bf_emma"],
            )


@unittest.skipUnless(_HAS_LAMEENC, "lameenc not installed")
class LameencEncoderTests(unittest.TestCase):
    def test_encode_writes_mp3_frames(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            wav_path = Path(tmp) / "in.wav"
            with wave.open(str(wav_path), "wb") as writer:
                writer.setnchannels(1)
                writer.setsampwidth(2)
                writer.setframerate(24000)
                writer.writeframes(b"\x11\x22" * 48000)  # 2 s of non-silence
            mp3_path = Path(tmp) / "out.mp3"
            generate_audiobook.LameencMp3Encoder().encode(wav_path, mp3_path)
            data = mp3_path.read_bytes()
            self.assertGreater(len(data), 2000)
            self.assertTrue(
                data[:3] == b"ID3" or (data[0] == 0xFF and (data[1] & 0xE0) == 0xE0),
                "output should start with an MP3 frame or ID3 tag",
            )


class BookIntegrationTests(unittest.TestCase):
    def test_real_book_converts_to_clean_narration(self) -> None:
        if not (BOOK_DIR / "SUMMARY.md").is_file():
            self.skipTest("book/ not available")
        chapters = generate_audiobook.load_chapters(BOOK_DIR)
        self.assertGreaterEqual(len(chapters), 40)
        total_words = 0
        for chapter in chapters:
            md = chapter.path.read_text(encoding="utf-8")
            blocks = generate_audiobook.markdown_to_blocks(md, skip_sources=True)
            self.assertTrue(blocks, f"{chapter.rel} produced no narration blocks")
            for block in blocks:
                self.assertNotIn("```", block.text)
                self.assertNotIn("](", block.text)
                self.assertNotIn("**", block.text)
                self.assertNotIn("![](", block.text)
            total_words += sum(len(b.text.split()) for b in blocks)
        self.assertGreater(total_words, 30_000)

    def test_dry_run_writes_text_and_manifest(self) -> None:
        if not (BOOK_DIR / "SUMMARY.md").is_file():
            self.skipTest("book/ not available")
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            code = generate_audiobook.main([
                "--book-dir", str(BOOK_DIR),
                "--out-dir", str(out),
                "--chapters", "1-2",
                "--dry-run",
            ])
            self.assertEqual(code, 0)
            manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertTrue(manifest["dry_run"])
            self.assertEqual(len(manifest["chapters"]), 2)
            self.assertEqual(manifest["voice_mode"], "part-cycle")
            self.assertEqual(
                manifest["chapters"]["front/00-title.md"]["voice"], "af_bella"
            )
            self.assertEqual(
                manifest["chapters"]["front/01-preface.md"]["voice"], "af_bella"
            )
            text_files = sorted((out / "text").glob("*.txt"))
            self.assertEqual(len(text_files), 2)
            first = text_files[0].read_text(encoding="utf-8")
            self.assertTrue(first.strip())
            self.assertNotIn("```", first)

    def test_list_mode_runs_headless(self) -> None:
        if not (BOOK_DIR / "SUMMARY.md").is_file():
            self.skipTest("book/ not available")
        code = generate_audiobook.main([
            "--book-dir", str(BOOK_DIR),
            "--chapters", "1-3",
            "--list",
        ])
        self.assertEqual(code, 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
