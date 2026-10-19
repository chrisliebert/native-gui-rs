#!/usr/bin/env python3
"""Generate a spoken-word audiobook of *The Native Contract* (``book/``).

Reads the manuscript in ``book/SUMMARY.md`` order, converts each chapter from
Markdown to narration-ready prose, and synthesizes one audio file per chapter
with an open-source text-to-speech engine.

Engines
-------
``kokoro-onnx`` (primary, default)
    Kokoro-82M -- the top-ranked open-weight TTS model of its size class
    (Apache-2.0, 82M parameters). Runs on CPU through ONNX Runtime::

        pip install kokoro-onnx soundfile
        python scripts/generate_audiobook.py --download-models

    The model files (``kokoro-v1.0.onnx`` ~326 MB, ``voices-v1.0.bin`` ~27 MB)
    are downloaded once into the script's cache directory (``--cache-dir``
    relocates it). ``--list-voices`` prints the recommended voice set.

``piper`` (fallback)
    Piper is lighter and faster on old CPUs; quality is below Kokoro but the
    install is small and bullet-proof::

        pip install piper-tts
        python scripts/generate_audiobook.py --engine piper \
            --piper-model path/to/en_US-lessac-medium.onnx

MP3 output (the default) needs an encoder: ``ffmpeg`` on PATH when available,
otherwise the in-process ``lameenc`` package::

    pip install lameenc          # no system install required
    # or: apt/brew/winget install ffmpeg   (also enables --single-file m4b)

Everything except the engine and the MP3 encoder is Python standard library, so
``--dry-run``, ``--list``, and the unit-tests in
``scripts/generate_audiobook_test.py`` run on a bare Python install.

Quick start
-----------
::

    python scripts/generate_audiobook.py --list                 # inventory
    python scripts/generate_audiobook.py --dry-run              # text only
    python scripts/generate_audiobook.py --voice am_fenrir      # one voice throughout
    python scripts/generate_audiobook.py --chapters 1-3         # short run
    python scripts/generate_audiobook.py --jobs 3               # full book, parallel
    python scripts/generate_audiobook.py --single-file m4b      # one audiobook

Output layout (default ``dist/audiobook/``):

* ``NN-slug.mp3`` (or ``.wav`` with ``--format wav``) -- one file per chapter.
* ``text/NN-slug.txt`` -- with ``--dry-run`` or ``--dump-text``: the exact
  narration text sent to the engine (useful for pronunciation review).
* ``manifest.json`` -- schema-versioned inventory with durations and voice.
* ``the-native-contract.<ext>`` -- with ``--single-file``: the whole book as a
  single file; M4B output carries per-chapter markers.

Runs are incremental: chapter narration is hashed and existing output is reused
only when its recorded narration and assigned voice match. Kokoro rotates
``af_bella``, ``am_fenrir``, ``bf_emma``, and ``bm_george`` by book part, keeping
one narrator within each part. ``--voice`` selects one narrator for the whole
book. Piper uses its configured model voice throughout. Leftover chapter WAVs
from an interrupted MP3 run are also reused only when their recorded narration
and voice match.
A chapter that renders again (changed narration, or ``--force``) always
re-encodes its MP3, so stale audio from an earlier run is replaced; the encode
step is skipped only when the existing MP3 is at least as new as the leftover
WAV it would be encoded from (interrupted-run resume).
Use ``--force`` to regenerate selected chapters regardless of their hashes.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import posixpath
import re
import shutil
import subprocess
import sys
import time
import urllib.request
import wave
from concurrent.futures import ProcessPoolExecutor, as_completed
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, Optional, Sequence

# Keep this script from writing tracked __pycache__ blobs next to itself.
sys.dont_write_bytecode = True

SCHEMA_VERSION = 1
REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_BOOK_DIR = REPO_ROOT / "book"
DEFAULT_OUT_DIR = REPO_ROOT / "dist" / "audiobook"
DEFAULT_VOICE = "af_heart"
VOICE_CYCLE = ("af_bella", "am_fenrir", "bf_emma", "bm_george")
DEFAULT_SPEED = 1.0
DEFAULT_FORMAT = "mp3"
WORDS_PER_MINUTE = 155  # narration pace used for "estimated duration" displays

KOKORO_MODEL_URL = (
    "https://github.com/thewh1teagle/kokoro-onnx/releases/download/"
    "model-files-v1.0/kokoro-v1.0.onnx"
)
KOKORO_VOICES_URL = (
    "https://github.com/thewh1teagle/kokoro-onnx/releases/download/"
    "model-files-v1.0/voices-v1.0.bin"
)

#: Voices worth trying for a technical audiobook (all shipped with Kokoro v1.0).
RECOMMENDED_VOICES = {
    "af_heart": "US English, female -- the model authors' highest-rated voice",
    "af_bella": "US English, female -- warm, slightly slower feel",
    "am_michael": "US English, male -- neutral narrator",
    "am_fenrir": "US English, male -- deeper tone",
    "bf_emma": "British English, female -- classic audiobook narration",
    "bm_george": "British English, male -- classic audiobook narration",
}
CACHE_DIR_ENV = "NATIVE_GUI_AUDIOBOOK_CACHE"


# ---------------------------------------------------------------------------
# Errors
# ---------------------------------------------------------------------------


class AudiobookError(Exception):
    """A fatal, user-facing problem (bad input, missing engine, no ffmpeg)."""


class EngineUnavailable(AudiobookError):
    """The requested TTS engine is not importable in this interpreter."""


# ---------------------------------------------------------------------------
# Book model: SUMMARY.md -> ordered chapter list
# ---------------------------------------------------------------------------


@dataclass
class Chapter:
    """One narration unit in reading order (front matter, chapter, appendix)."""

    index: int
    title: str
    rel: str  # book-relative POSIX path, e.g. "part-1-foundations/ch-05-....md"
    path: Path
    part: str  # nearest "# Part ..." heading in SUMMARY.md ("" for front matter)


_RE_SUMMARY_HEADING = re.compile(r"^#\s+(.*?)\s*$")
_RE_SUMMARY_ENTRY = re.compile(r"^\s*(?:[-*+]\s+)?\[([^\]]+)\]\(([^)]+\.md)\)\s*$")


def parse_summary(summary_text: str, book_dir: Path, include_meta: bool = False) -> list[Chapter]:
    """Return the book's reading order as a list of :class:`Chapter`.

    ``SUMMARY.md`` is the mdBook table of contents; top-level links are front
    matter, ``-`` list entries under a part heading are chapters. Files under
    ``meta/`` are maintenance records, not book content, and are skipped unless
    ``include_meta`` is set.
    """

    chapters: list[Chapter] = []
    part = ""
    for raw in summary_text.splitlines():
        heading = _RE_SUMMARY_HEADING.match(raw)
        if heading:
            title = heading.group(1).strip()
            part = "" if title.lower() == "summary" else title
            continue
        entry = _RE_SUMMARY_ENTRY.match(raw)
        if not entry:
            continue
        title, target = entry.group(1).strip(), entry.group(2).strip()
        target = target.split("#", 1)[0].strip()
        if not target or target.startswith(("http:", "https:")):
            continue
        rel = posixpath.normpath(target)
        if rel.startswith("../") or rel == "..":
            continue
        if rel.startswith("meta/") and not include_meta:
            continue
        path = book_dir / Path(rel)
        if not path.is_file():
            continue
        chapters.append(
            Chapter(index=len(chapters) + 1, title=title, rel=rel, path=path, part=part)
        )
    return chapters


def load_chapters(book_dir: Path, include_meta: bool = False) -> list[Chapter]:
    summary = book_dir / "SUMMARY.md"
    if not summary.is_file():
        raise AudiobookError(f"no SUMMARY.md found under {book_dir}")
    return parse_summary(summary.read_text(encoding="utf-8"), book_dir, include_meta)


def parse_chapter_selection(spec: str, total: int) -> list[int]:
    """Parse ``"1-3,7,12-"`` into a sorted list of 1-based chapter numbers.

    The open-ended form ``12-`` selects "12 through the last chapter" and is
    resolved against ``total``.
    """

    numbers: set[int] = set()
    for token in spec.split(","):
        token = token.strip()
        if not token:
            continue
        if token.isdigit():
            numbers.add(int(token))
            continue
        match = re.fullmatch(r"(\d+)\s*-\s*(\d*)", token)
        if match:
            start = int(match.group(1))
            end = int(match.group(2)) if match.group(2) else total
            numbers.update(range(start, end + 1))
            continue
        raise AudiobookError(f"cannot parse chapter selection '{spec}' (use e.g. 1-3,7)")
    return sorted(n for n in numbers if n >= 1)


def select_chapters(
    chapters: Sequence[Chapter],
    requirement: Optional[str],
    title_filters: Sequence[str],
) -> list[Chapter]:
    """Apply ``--chapters`` / ``--title-contains`` filters (empty = all)."""

    selected = list(chapters)
    if requirement:
        wanted = set(parse_chapter_selection(requirement, len(chapters)))
        selected = [c for c in selected if c.index in wanted]
    if title_filters:
        lowered = [t.lower() for t in title_filters]
        selected = [c for c in selected if any(t in c.title.lower() for t in lowered)]
    return selected


def chapter_voice_plan(
    chapters: Sequence[Chapter],
    engine_name: str,
    requested_voice: Optional[str],
    piper_voice: str,
) -> dict[str, str]:
    """Assign one Kokoro narrator per book part, or a fixed voice per engine."""

    if engine_name == "kokoro-onnx" and not requested_voice:
        part_voices: dict[str, str] = {}
        for chapter in chapters:
            if chapter.part not in part_voices:
                part_voices[chapter.part] = VOICE_CYCLE[len(part_voices) % len(VOICE_CYCLE)]
        return {chapter.rel: part_voices[chapter.part] for chapter in chapters}
    if engine_name == "piper":
        return {chapter.rel: piper_voice for chapter in chapters}
    voice = requested_voice or DEFAULT_VOICE
    return {chapter.rel: voice for chapter in chapters}


# ---------------------------------------------------------------------------
# Markdown -> narration text
# ---------------------------------------------------------------------------


@dataclass
class NarrationBlock:
    """A paragraph of narration text with the structure it came from."""

    text: str
    kind: str = "paragraph"  # "paragraph" | "heading" | "item"


_RE_FRONTMATTER = re.compile(r"\A---\s*\n.*?\n---\s*\n?", re.DOTALL)
_RE_HTML_COMMENT = re.compile(r"<!--.*?-->", re.DOTALL)
_RE_FENCE = re.compile(r"^(?P<indent>\s*)(?P<fence>`{3,}|~{3,})(?P<info>.*)$")
_RE_REF_LINK_DEF = re.compile(r"^\s*\[[^\]]+\]:\s+\S+.*$", re.MULTILINE)
_RE_FOOTNOTE_DEF = re.compile(r"^\s*\[\^[^\]]+\]:.*$", re.MULTILINE)
_RE_FOOTNOTE_REF = re.compile(r"\[\^[^\]]+\]")
_RE_IMAGE = re.compile(r"!\[[^\]]*\]\([^)]*\)")
_RE_AUTOLINK = re.compile(r"<https?://[^>]+>")
_RE_LINK = re.compile(r"\[([^\]]+)\]\([^)]*\)")
_RE_REF_LINK = re.compile(r"\[([^\]]+)\]\[[^\]]*\]")
_RE_HTML_TAG = re.compile(r"</?[A-Za-z][^>]*>")
_RE_HEADING = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
_RE_HR = re.compile(r"^\s*(?:-{3,}|\*{3,}|_{3,})\s*$")
_RE_BLOCKQUOTE = re.compile(r"^\s*>\s?")
_RE_LIST_ITEM = re.compile(r"^\s*(?:[-*+]\s+|\d+[.)]\s+)(.*)$")
_RE_TABLE_LINE = re.compile(r"^\s*\|")
_RE_TABLE_DELIM = re.compile(r"^\s*:?-{2,}:?\s*\|[\s|:-]*$")
_RE_MATH_BLOCK = re.compile(r"\$\$.*?\$\$", re.DOTALL)
_RE_INLINE_MATH = re.compile(r"(?<!\$)\$(?!\$)([^\$\n]+?)(?<!\$)\$(?!\$)")
_RE_BOLD_ITALIC = re.compile(r"\*\*\*(.+?)\*\*\*", re.DOTALL)
_RE_BOLD = re.compile(r"\*\*(.+?)\*\*", re.DOTALL)
_RE_ITALIC_STAR = re.compile(r"\*(.+?)\*", re.DOTALL)
_RE_BOLD_UNDER = re.compile(r"(?<!\w)__(.+?)__(?!\w)", re.DOTALL)
_RE_ITALIC_UNDER = re.compile(r"(?<!\w)_([^_]+?)_(?!\w)")
_RE_SENTENCE_SPLIT = re.compile(r'(?<=[.!?\u2026])["\'\u201d\u2019)\]]*\s+')

_WORD_REPLACEMENTS: tuple[tuple[str, str], ...] = (
    (r"\be\.g\.", "for example"),
    (r"\bi\.e\.", "that is"),
    (r"\betc\.", "et cetera"),
    (r"\bvs\.", "versus"),
    (r"\bcf\.", "compare"),
    (r"\bUiEvent\b", "Ui Event"),
    (r"\bGuiError\b", "Gui Error"),
    (r"\bGuiResult\b", "Gui Result"),
)

_CHAR_REPLACEMENTS: tuple[tuple[str, str], ...] = (
    ("::", " "),       # Ui::new -> "Ui new" (avoids "colon colon")
    ("->", " to "),
    ("&", " and "),
    ("%", " percent"),
    ("\u00a7", " section "),   # section sign
    ("\u2248", " approximately "),
    ("\u00b1", " plus or minus "),
    ("\u00d7", " times "),
    ("\u00f7", " divided by "),
    ("\u2265", " at least "),
    ("\u2264", " at most "),
    ("\u2260", " is not equal to "),
    ("\u2261", " is equivalent to "),
    ("\u2020", " "),          # dagger mark
    ("\u2192", " to "),
    ("\u2190", " from "),
    ("\u00b7", ", "),          # middle dot
)

_ROMAN_VALUES = {
    "I": "one", "II": "two", "III": "three", "IV": "four", "V": "five",
    "VI": "six", "VII": "seven", "VIII": "eight", "IX": "nine", "X": "ten",
    "XI": "eleven", "XII": "twelve", "XIII": "thirteen", "XIV": "fourteen",
    "XV": "fifteen", "XVI": "sixteen", "XVII": "seventeen", "XVIII": "eighteen",
    "XIX": "nineteen", "XX": "twenty",
}
_RE_PART_ROMAN = re.compile(r"\b(Part|Appendix|Chapter|Section)\s+([IVX]{1,5})\b")


def _clean_latex_math(expr: str) -> str:
    expr = re.sub(r"\\text\{([^}]+)\}", r"\1", expr)
    expr = re.sub(r"\\operatorname\{([^}]+)\}", r"\1", expr)
    expr = re.sub(r"\\mathbf\{([^}]+)\}", r"\1", expr)
    expr = re.sub(r"\\mathcal\{([^}]+)\}", r"\1", expr)
    expr = re.sub(r"\\mathbb\{([^}]+)\}", r"\1", expr)
    expr = expr.replace(r"\Delta", " delta ")
    expr = expr.replace(r"\lambda", " lambda ")
    expr = expr.replace(r"\mu", " mu ")
    expr = expr.replace(r"\rightarrow", " to ")
    expr = expr.replace(r"\to", " to ")
    expr = expr.replace(r"\leftrightarrow", " to ")
    expr = expr.replace(r"\implies", " implies ")
    expr = expr.replace(r"\forall", " for all ")
    expr = expr.replace(r"\exists", " there exists ")
    expr = expr.replace(r"\notin", " not in ")
    expr = expr.replace(r"\in", " in ")
    expr = expr.replace(r"\subset", " in ")
    expr = expr.replace(r"\cap", " intersect ")
    expr = expr.replace(r"\cup", " union ")
    expr = expr.replace(r"\emptyset", " empty set ")
    expr = expr.replace(r"\ne", " is not equal to ")
    expr = expr.replace(r"\le", " at most ")
    expr = expr.replace(r"\ge", " at least ")
    expr = expr.replace(r"\approx", " approximately ")
    expr = expr.replace(r"\times", " times ")
    expr = expr.replace(r"\cdot", " times ")
    expr = expr.replace(r"\{", " ").replace(r"\}", " ")
    expr = re.sub(r"_\{([^}]+)\}", r" \1 ", expr)
    expr = re.sub(r"_([0-9a-zA-Z])", r" \1 ", expr)
    expr = expr.replace(r"\mid", " such that ")
    expr = re.sub(r"\\(?:quad|qquad|;|!|,)", " ", expr)
    expr = re.sub(r"\|\s*([A-Za-z]+)\s*\|", r" size of \1 ", expr)
    return expr


def _is_fence_close(line: str, char: str) -> bool:
    stripped = line.strip()
    return len(stripped) >= 3 and set(stripped) == {char}


def _strip_fences(md: str, read_code: bool) -> str:
    """Remove fenced blocks; optionally keep non-diagram code as prose."""

    lines = md.split("\n")
    out: list[str] = []
    i = 0
    while i < len(lines):
        match = _RE_FENCE.match(lines[i])
        if not match:
            out.append(lines[i])
            i += 1
            continue
        fence_char = match.group("fence")[0]
        info = match.group("info").strip().lower()
        language = info.split()[0] if info else ""
        i += 1
        body: list[str] = []
        while i < len(lines) and not _is_fence_close(lines[i], fence_char):
            body.append(lines[i])
            i += 1
        i += 1  # consume the closing fence (or fall off EOF)
        # Mermaid diagrams are a DSL, never narration; other code only on request.
        if read_code and language not in ("mermaid",) and body:
            out.append("")
            out.extend(body)
            out.append("")
        else:
            out.append("")
    return "\n".join(out)


def _expand_dashes(text: str) -> str:
    # Tight en dash between word characters is a range: "B-154–B-157" -> "to".
    text = re.sub(r"(?<=\w)\u2013(?=\w)", " to ", text)
    # Everything else (spaced or tight em/en dash) becomes a clause break.
    text = re.sub(r"\s*[\u2014\u2013]\s*", ", ", text)
    return text


def _roman_replace(match: re.Match[str]) -> str:
    word = _ROMAN_VALUES.get(match.group(2))
    return f"{match.group(1)} {word}" if word else match.group(0)


def _speakable(text: str) -> str:
    """Turn one paragraph of Markdown into punctuation-clean narration prose."""

    text = text.replace("\\*", "*").replace("\\_", "_").replace("\\`", "`")
    text = _RE_BOLD_ITALIC.sub(r"\1", text)
    text = _RE_BOLD.sub(r"\1", text)
    text = _RE_ITALIC_STAR.sub(r"\1", text)
    text = _RE_BOLD_UNDER.sub(r"\1", text)
    text = _RE_ITALIC_UNDER.sub(r"\1", text)
    text = text.replace("`", " ")
    text = text.replace("*", " ")  # any stray emphasis marker
    text = _RE_INLINE_MATH.sub(lambda m: _clean_latex_math(m.group(1)), text)
    text = text.replace("$", " ")
    text = re.sub(r"\s+\|\s+", ", ", text)
    text = text.replace("|", " or ")
    for pattern, replacement in _WORD_REPLACEMENTS:
        text = re.sub(pattern, replacement, text)
    for char, replacement in _CHAR_REPLACEMENTS:
        text = text.replace(char, replacement)
    text = _expand_dashes(text)
    text = _RE_PART_ROMAN.sub(_roman_replace, text)
    text = re.sub(r"(?:(?<=\s)|^)~(?=\d)", "approximately ", text)
    text = text.replace("\u200b", "")
    text = re.sub(r"[ \t]+", " ", text)
    text = re.sub(r"\s+([,.;:!?])", r"\1", text)
    text = re.sub(r",\s*,+", ",", text)
    text = re.sub(r"\s{2,}", " ", text).strip()
    text = text.strip(" -,")
    if text and text[-1] not in ".!?\u2026:;\"')":
        text = text + "."
    return text


def markdown_to_blocks(
    md: str,
    *,
    read_code: bool = False,
    skip_sources: bool = True,
) -> list[NarrationBlock]:
    """Convert chapter Markdown into narration blocks.

    Dropped by design: fenced code (unless ``read_code``), mermaid diagrams,
    tables, math formula blocks, images, HTML, reference-link/footnote
    bookkeeping, rules. The ``Sources:`` trailer that every chapter carries
    is skipped by default.
    """

    md = md.replace("\r\n", "\n").replace("\r", "\n")
    md = _RE_FRONTMATTER.sub("", md)
    md = _RE_HTML_COMMENT.sub(" ", md)
    md = _RE_MATH_BLOCK.sub(" ", md)
    md = _strip_fences(md, read_code)
    md = _RE_REF_LINK_DEF.sub(" ", md)
    md = _RE_FOOTNOTE_DEF.sub(" ", md)
    md = _RE_FOOTNOTE_REF.sub(" ", md)
    md = _RE_IMAGE.sub(" ", md)
    md = _RE_AUTOLINK.sub(" ", md)
    md = _RE_LINK.sub(r"\1", md)
    md = _RE_REF_LINK.sub(r"\1", md)
    md = _RE_HTML_TAG.sub(" ", md)

    blocks: list[NarrationBlock] = []
    buffer: list[str] = []
    kind = "paragraph"
    in_table = False

    def flush() -> None:
        nonlocal buffer, kind
        if buffer:
            text = _speakable(" ".join(buffer))
            if text:
                blocks.append(NarrationBlock(text=text, kind=kind))
        buffer = []
        kind = "paragraph"

    for raw in md.split("\n"):
        line = raw.rstrip()
        if not line.strip():
            flush()
            in_table = False
            continue
        if _RE_HR.match(line):
            flush()
            in_table = False
            continue
        if _RE_TABLE_DELIM.match(line):
            if buffer:
                buffer.pop()
            flush()
            in_table = True
            continue
        if _RE_TABLE_LINE.match(line):
            flush()  # table row (including the delimiter row)
            in_table = True
            continue
        if in_table and "|" in line:
            continue
        in_table = False
        heading = _RE_HEADING.match(line)
        if heading:
            flush()
            text = _speakable(heading.group(2))
            if text:
                blocks.append(NarrationBlock(text=text, kind="heading"))
            continue
        line = _RE_BLOCKQUOTE.sub("", line)
        if not line.strip():
            flush()
            continue
        item = _RE_LIST_ITEM.match(line)
        if item:
            flush()
            kind = "item"
            buffer.append(item.group(1))
            continue
        buffer.append(line)
    flush()

    if skip_sources:
        blocks = [b for b in blocks if not b.text.startswith("Sources:")]
    return blocks


def split_sentences(text: str) -> list[str]:
    return [s.strip() for s in _RE_SENTENCE_SPLIT.split(text) if s.strip()]


def _split_long_sentence(sentence: str, max_chars: int) -> list[str]:
    """Split an over-long sentence at commas, then spaces, repacking greedily."""

    pieces: list[str] = []
    current = ""
    for fragment in re.split(r"(?<=[;:,])\s+", sentence):
        if len(fragment) > max_chars:
            if current:
                pieces.append(current)
                current = ""
            for word in fragment.split(" "):
                if current and len(current) + 1 + len(word) > max_chars:
                    pieces.append(current)
                    current = ""
                current = f"{current} {word}".strip()
            continue
        if current and len(current) + 1 + len(fragment) > max_chars:
            pieces.append(current)
            current = fragment
        else:
            current = f"{current} {fragment}".strip()
    if current:
        pieces.append(current)
    return pieces


def chunk_text(text: str, max_chars: int = 420) -> list[str]:
    """Split narration prose into engine-sized chunks at sentence boundaries."""

    chunks: list[str] = []
    current = ""
    for sentence in split_sentences(text):
        if len(sentence) > max_chars:
            if current:
                chunks.append(current)
                current = ""
            chunks.extend(_split_long_sentence(sentence, max_chars))
            continue
        if current and len(current) + 1 + len(sentence) > max_chars:
            chunks.append(current)
            current = sentence
        else:
            current = f"{current} {sentence}".strip()
    if current:
        chunks.append(current)
    return chunks


def slugify(text: str, max_length: int = 60) -> str:
    """Filesystem-safe slug (Windows-safe: alphanumerics and hyphens only)."""

    slug = re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")
    if len(slug) > max_length:
        slug = slug[:max_length].rstrip("-")
    return slug or "chapter"


# ---------------------------------------------------------------------------
# TTS engines
# ---------------------------------------------------------------------------


class TtsEngine:
    """Minimal engine contract: synthesize one chunk into mono s16 PCM bytes."""

    name = "?"
    sample_rate = 24000

    def describe(self) -> str:
        return self.name

    def synthesize(self, text: str) -> bytes:  # pragma: no cover - engines
        raise NotImplementedError


class KokoroOnnxEngine(TtsEngine):
    """Kokoro-82M through the ``kokoro-onnx`` package (primary engine)."""

    name = "kokoro-onnx"

    def __init__(
        self,
        model_path: Path,
        voices_path: Path,
        voice: str,
        speed: float,
        lang: str,
        session_threads: int = 0,
    ):
        import numpy  # noqa: F401  (provided by kokoro-onnx's dependencies)
        from kokoro_onnx import Kokoro

        self._numpy = numpy
        self._session_threads = session_threads
        if session_threads > 0:
            # Bound each worker's ONNX session so parallel jobs cannot
            # oversubscribe the CPU -- ONNX Runtime threads spin-wait, so
            # more threads than cores makes every worker drastically slower.
            import onnxruntime as rt

            options = rt.SessionOptions()
            options.intra_op_num_threads = session_threads
            options.inter_op_num_threads = 1
            try:  # don't spin-wait -- several worker sessions share the CPU
                options.add_session_config_entry("session.intra_op.allow_spinning", "0")
                options.add_session_config_entry("session.inter_op.allow_spinning", "0")
            except Exception:  # noqa: BLE001 - older onnxruntime builds lack these knobs
                pass
            session = rt.InferenceSession(
                str(model_path), sess_options=options, providers=["CPUExecutionProvider"]
            )
            session._model_path = str(model_path)  # from_session() reads this field
            self._kokoro = Kokoro.from_session(session, str(voices_path))
        else:
            self._kokoro = Kokoro(str(model_path), str(voices_path))
        self.voice = voice
        self.speed = speed
        self.lang = lang
        self.sample_rate = 24000

    def describe(self) -> str:
        threads = f" threads={self._session_threads}" if self._session_threads else ""
        return f"kokoro-onnx voice={self.voice} speed={self.speed}{threads}"

    def synthesize(self, text: str) -> bytes:
        samples, sample_rate = self._kokoro.create(
            text, voice=self.voice, speed=self.speed, lang=self.lang
        )
        self.sample_rate = int(sample_rate)
        clipped = self._numpy.clip(samples, -1.0, 1.0)
        return (clipped * 32767.0).astype("<i2").tobytes()


class PiperEngine(TtsEngine):
    """Piper through the ``piper-tts`` package (fallback engine)."""

    name = "piper"

    def __init__(self, model_path: Path, speed: float):
        from piper.voice import PiperVoice

        self._voice = PiperVoice.load(str(model_path))
        self.speed = speed
        config = getattr(self._voice, "config", None)
        self.sample_rate = int(getattr(config, "sample_rate", 22050))
        self.model_path = model_path

    def describe(self) -> str:
        return f"piper model={self.model_path.name} speed={self.speed}"

    def synthesize(self, text: str) -> bytes:
        voice = self._voice
        length_scale = 1.0 / max(self.speed, 0.1)

        attempts: list[dict] = []
        synthesis_config = _piper_synthesis_config(length_scale)
        if synthesis_config is not None:
            attempts.append({"syn_config": synthesis_config})
        attempts.append({"length_scale": length_scale})
        attempts.append({})

        # piper-tts >= 1.3: synthesize() yields AudioChunk objects.
        for kwargs in attempts:
            try:
                stream = voice.synthesize(text, **kwargs)
            except TypeError:
                continue
            chunks: list[bytes] = []
            try:
                for chunk in stream:
                    data = getattr(chunk, "audio_int16_bytes", None)
                    if data is None:
                        raise TypeError("unexpected piper chunk")
                    sample_rate = getattr(chunk, "sample_rate", None)
                    if sample_rate:
                        self.sample_rate = int(sample_rate)
                    chunks.append(data)
            except TypeError:
                continue
            if chunks:
                return b"".join(chunks)

        # Older releases: raw streaming.
        raw_stream = getattr(voice, "synthesize_stream_raw", None)
        if raw_stream is not None:
            for kwargs in ({"length_scale": length_scale}, {}):
                try:
                    data = [b for b in raw_stream(text, **kwargs)]
                except TypeError:
                    continue
                if data:
                    return b"".join(data)
        raise AudiobookError(
            "this piper-tts build exposes no usable synthesize API; "
            "upgrade with 'pip install -U piper-tts'"
        )


def _piper_synthesis_config(length_scale: float):
    """Return a piper ``SynthesisConfig`` when the installed version has one."""

    try:
        from piper.voice import SynthesisConfig  # type: ignore[attr-defined]
    except ImportError:
        return None
    try:
        return SynthesisConfig(length_scale=length_scale)
    except TypeError:
        return None


def default_cache_dir() -> Path:
    override = os.environ.get(CACHE_DIR_ENV)
    if override:
        return Path(override)
    if os.name == "nt" and os.environ.get("LOCALAPPDATA"):
        return Path(os.environ["LOCALAPPDATA"]) / "native-gui-audiobook"
    return Path.home() / ".cache" / "native-gui-audiobook"


def _download(url: str, dest: Path) -> None:
    if dest.is_file():
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".part")
    print(f"  downloading {dest.name} ...")
    request = urllib.request.Request(url, headers={"User-Agent": "native-gui-audiobook"})
    try:
        with urllib.request.urlopen(request) as response, open(tmp, "wb") as handle:
            total = int(response.headers.get("Content-Length") or 0)
            done = 0
            last_report = time.monotonic()
            while True:
                data = response.read(1024 * 256)
                if not data:
                    break
                handle.write(data)
                done += len(data)
                now = time.monotonic()
                if now - last_report >= 5.0:
                    last_report = now
                    if total:
                        print(f"    {done / 1e6:6.1f} / {total / 1e6:.1f} MB ({done * 100 // total}%)")
                    else:
                        print(f"    {done / 1e6:6.1f} MB")
    except OSError as exc:
        tmp.unlink(missing_ok=True)
        raise AudiobookError(f"download failed: {exc}\n  URL: {url}") from exc
    tmp.replace(dest)


def _ensure_kokoro_files(args: argparse.Namespace, cache: Path) -> tuple[Path, Path]:
    model = Path(args.model_path) if args.model_path else cache / "kokoro-v1.0.onnx"
    voices = Path(args.voices_path) if args.voices_path else cache / "voices-v1.0.bin"
    missing = [p for p in (model, voices) if not p.is_file()]
    if missing:
        if args.no_download:
            listed = ", ".join(str(p) for p in missing)
            raise AudiobookError(
                f"model files not found and --no-download is set: {listed}"
            )
        print("Kokoro model files are missing; fetching them once into the cache:")
        if not model.is_file():
            _download(KOKORO_MODEL_URL, model)
        if not voices.is_file():
            _download(KOKORO_VOICES_URL, voices)
    return model, voices


def _ensure_piper_model(args: argparse.Namespace, cache: Path) -> Path:
    if args.piper_model:
        path = Path(args.piper_model)
        if not path.is_file():
            raise AudiobookError(f"piper model not found: {path}")
        return path
    candidates = sorted(cache.rglob("*.onnx"))
    preferred = [p for p in candidates if args.piper_voice in p.name]
    if preferred:
        return preferred[0]
    if args.no_download:
        raise AudiobookError(
            "no piper model found and --no-download is set; pass --piper-model"
        )
    print(f"Downloading the piper voice '{args.piper_voice}' into the cache:")
    command = [
        sys.executable, "-m", "piper.download_voices", args.piper_voice,
        "--data-dir", str(cache),
    ]
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        raise AudiobookError(
            "piper voice download failed; download a voice manually and pass it "
            "with --piper-model\n"
            f"  command: {' '.join(command)}\n"
            f"  stderr: {result.stderr.strip()[:400]}"
        )
    preferred = sorted(cache.rglob(f"{args.piper_voice}.onnx"))
    if not preferred:
        raise AudiobookError(
            f"piper voice {args.piper_voice!r} downloaded but no .onnx found under {cache}"
        )
    return preferred[0]


def _effective_threads(args: argparse.Namespace) -> int:
    """Session thread budget: explicit ``--threads``, else cores split by jobs."""

    explicit = int(getattr(args, "threads", 0) or 0)
    if explicit > 0:
        return explicit
    jobs = int(getattr(args, "jobs", 1) or 1)
    if jobs > 1:
        return max(2, (os.cpu_count() or 4) // jobs)
    return 0


def build_engine(args: argparse.Namespace, cache: Path) -> TtsEngine:
    """Instantiate the TTS engine (``auto`` tries Kokoro first, then Piper).

    Under ``auto`` a candidate that cannot be set up here - not importable, or
    a Kokoro model whose files are missing and cannot be fetched - is reported
    and skipped so the next candidate gets a turn; an explicitly selected
    engine still raises its own error unchanged.
    """

    auto = args.engine == "auto"
    order = ["kokoro-onnx", "piper"] if auto else [args.engine]
    problems: list[str] = []

    def skip_candidate(name: str, exc: AudiobookError, last: bool) -> None:
        problems.append(f"- {name}: {exc}")
        if not last:
            print(f"Skipping {name} (--engine auto): {exc}")

    for index, name in enumerate(order):
        last = index == len(order) - 1
        try:
            if name == "kokoro-onnx":
                try:
                    import kokoro_onnx  # noqa: F401
                except ImportError as exc:
                    raise EngineUnavailable(
                        f"kokoro-onnx not installed ({exc}); install with "
                        "'pip install kokoro-onnx soundfile'"
                    ) from exc
                try:
                    model, voices = _ensure_kokoro_files(args, cache)
                except AudiobookError as exc:
                    # Auto mode treats an unfetchable Kokoro model as
                    # unavailability so a cached Piper voice can still be used;
                    # an explicit --engine kokoro-onnx keeps failing hard here.
                    if not auto:
                        raise
                    skip_candidate(name, exc, last)
                    continue
                engine = KokoroOnnxEngine(
                    model, voices, args.voice or DEFAULT_VOICE, args.speed, args.lang,
                    session_threads=_effective_threads(args),
                )
                print(f"Engine: {engine.describe()}")
                return engine
            if name == "piper":
                try:
                    import piper  # noqa: F401
                except ImportError as exc:
                    raise EngineUnavailable(
                        f"piper-tts not installed ({exc}); install with 'pip install piper-tts'"
                    ) from exc
                model = _ensure_piper_model(args, cache)
                engine = PiperEngine(model, args.speed)
                print(f"Engine: {engine.describe()}")
                return engine
        except EngineUnavailable as exc:
            skip_candidate(name, exc, last)
    raise AudiobookError(
        "no usable TTS engine found.\n"
        + "\n".join(problems)
        + "\nRecommended: pip install kokoro-onnx soundfile"
    )


# ---------------------------------------------------------------------------
# Audio assembly
# ---------------------------------------------------------------------------


def _silence(milliseconds: int, sample_rate: int) -> bytes:
    if milliseconds <= 0:
        return b""
    return b"\x00\x00" * int(sample_rate * milliseconds / 1000)


def _synth_text(engine: TtsEngine, text: str, problems: list[str], depth: int = 0) -> bytes:
    """Synthesize with one retry, then degrade to sentence-level recovery."""

    for attempt in range(2):
        try:
            return engine.synthesize(text)
        except Exception as exc:  # noqa: BLE001 - engine errors vary broadly
            if attempt == 1 and depth < 2 and len(text) > 40:
                pieces = split_sentences(text) or [text]
                if len(pieces) > 1:
                    payload = b""
                    for piece in pieces:
                        payload += _synth_text(engine, piece, problems, depth + 1)
                    if payload:
                        return payload
            if attempt == 1:
                problems.append(f"{text[:70]}... ({exc})")
                return b""
            time.sleep(0.75)
    return b""


SILENCE_ABS_THRESHOLD = 200  # |sample| below this counts as silence (~ -44 dBFS)


def _pcm_stats_init() -> dict:
    return {
        "sum_sq": 0.0,
        "count": 0,
        "quiet": 0,
        "clip": 0,
        "run": 0,
        "longest_quiet": 0,
        "peak": 0,
    }


def _run_lengths(mask) -> list[tuple[int, bool]]:
    """Return ``[(length, value), ...]`` runs of a 1-D boolean numpy array."""

    import numpy as np

    if mask.size == 0:
        return []
    changes = np.flatnonzero(mask[1:] != mask[:-1]) + 1
    starts = np.concatenate(([0], changes))
    ends = np.concatenate((changes, [mask.size]))
    return [(int(end - start), bool(mask[start])) for start, end in zip(starts, ends)]


def _pcm_stats_add(stats: dict, pcm: bytes) -> None:
    """Accumulate peak/RMS/silence/clipping over one chunk of s16 PCM."""

    try:
        import numpy as np
    except ImportError:
        np = None
    if np is not None:
        # float64 accumulation: int32 dot products overflow on long chunks
        samples = np.frombuffer(pcm, dtype="<i2").astype(np.float64)
        if samples.size == 0:
            return
        stats["peak"] = max(stats["peak"], int(np.abs(samples).max()))
        stats["sum_sq"] += float(np.dot(samples, samples))
        stats["count"] += int(samples.size)
        quiet = np.abs(samples) < SILENCE_ABS_THRESHOLD
        stats["quiet"] += int(quiet.sum())
        stats["clip"] += int((np.abs(samples) >= 32767).sum())
        for length, is_quiet in _run_lengths(quiet):
            if is_quiet:
                stats["run"] += length
                stats["longest_quiet"] = max(stats["longest_quiet"], stats["run"])
            else:
                stats["run"] = 0
        return
    # No numpy (piper-only installs): decimated stdlib pass, approximate.
    import array

    values = array.array("h")
    values.frombytes(pcm)
    step = 16
    for index in range(0, max(0, len(values) - step + 1), step):
        value = values[index]
        magnitude = abs(value)
        stats["peak"] = max(stats["peak"], magnitude)
        stats["sum_sq"] += float(value) * float(value)
        stats["count"] += 1
        if magnitude < SILENCE_ABS_THRESHOLD:
            stats["quiet"] += 1
            stats["run"] += 1
            stats["longest_quiet"] = max(stats["longest_quiet"], stats["run"])
        else:
            stats["run"] = 0


def _finalize_stats(stats: dict, sample_rate: int) -> dict:
    count = stats["count"] or 1
    return {
        "peak": stats["peak"],
        "rms": round((stats["sum_sq"] / count) ** 0.5, 1),
        "silence_ratio": round(stats["quiet"] / count, 4),
        "longest_silence_seconds": round(stats["longest_quiet"] / float(sample_rate), 3),
        "clipped_samples": stats["clip"],
        "sample_rate": sample_rate,
    }


@dataclass
class ChapterResult:
    duration_seconds: float = 0.0
    words: int = 0
    chars: int = 0
    problems: list[str] = field(default_factory=list)
    skipped: bool = False
    stats: dict = field(default_factory=dict)


def write_chapter_audio(
    engine: TtsEngine,
    blocks: Sequence[NarrationBlock],
    output: Path,
    *,
    paragraph_gap_ms: int,
    heading_gap_ms: int,
    max_chars: int,
    progress: Optional[Callable[[int, int], None]] = None,
) -> ChapterResult:
    """Synthesize one chapter into a mono 16-bit WAV file (atomically)."""

    result = ChapterResult()
    chunks: list[tuple[str, str]] = []
    for block in blocks:
        result.words += len(block.text.split())
        result.chars += len(block.text)
        for chunk in chunk_text(block.text, max_chars):
            chunks.append((chunk, block.kind))

    tmp = output.with_name(output.name + ".part")
    tmp.parent.mkdir(parents=True, exist_ok=True)
    writer: Optional[wave.Wave_write] = None
    frames = 0
    speech_frames = 0
    pending_gap_ms = 0
    stats = _pcm_stats_init()
    try:
        for position, (text, kind) in enumerate(chunks, start=1):
            if progress:
                progress(position, len(chunks))
            pcm = _synth_text(engine, text, result.problems)
            if writer is None:
                writer = wave.open(str(tmp), "wb")
                writer.setnchannels(1)
                writer.setsampwidth(2)
                writer.setframerate(engine.sample_rate)
            if pending_gap_ms:
                gap = _silence(pending_gap_ms, engine.sample_rate)
                writer.writeframes(gap)
                frames += len(gap) // 2
            if pcm:
                writer.writeframes(pcm)
                frames += len(pcm) // 2
                speech_frames += len(pcm) // 2
                _pcm_stats_add(stats, pcm)
            pending_gap_ms = heading_gap_ms if kind == "heading" else paragraph_gap_ms
        if writer is None:  # zero chunks (empty chapter)
            result.skipped = True
            tmp.unlink(missing_ok=True)
            return result
    finally:
        if writer is not None:
            writer.close()
    if speech_frames == 0 or stats["peak"] == 0:
        # No frames at all, or nothing but digital silence: every synthesis
        # attempt failed (or returned silence); never ship a dead chapter.
        result.skipped = True
        tmp.unlink(missing_ok=True)
        return result
    tmp.replace(output)
    result.duration_seconds = frames / float(engine.sample_rate)
    result.stats = _finalize_stats(stats, engine.sample_rate)
    return result


_WORKER_ENGINE: Optional[TtsEngine] = None


def _worker_engine_config(args: argparse.Namespace) -> dict:
    """Picklable engine settings handed to every worker process."""

    return {
        "engine": args.engine,
        "voice": args.voice,
        "lang": args.lang,
        "speed": args.speed,
        "model_path": args.model_path,
        "voices_path": args.voices_path,
        "piper_model": args.piper_model,
        "piper_voice": args.piper_voice,
        "no_download": args.no_download,
        "download_models": False,
        "threads": int(getattr(args, "threads", 0) or 0),
        "jobs": int(getattr(args, "jobs", 1) or 1),
        "cache_dir": str(args.cache_dir),
    }


def _init_worker(config: dict) -> None:
    global _WORKER_ENGINE
    config = dict(config)
    cache = Path(config.pop("cache_dir"))
    _WORKER_ENGINE = build_engine(argparse.Namespace(**config), cache)


def _worker_render(payload: dict) -> dict:
    """Render one chapter to WAV inside a worker process; returns plain data."""

    if _WORKER_ENGINE is None:  # pragma: no cover - defensive
        raise RuntimeError("worker engine was not initialized")
    if isinstance(_WORKER_ENGINE, KokoroOnnxEngine):
        _WORKER_ENGINE.voice = payload["voice"]
    blocks = [NarrationBlock(text=text, kind=kind) for text, kind in payload["blocks"]]
    result = write_chapter_audio(
        _WORKER_ENGINE,
        blocks,
        Path(payload["output"]),
        paragraph_gap_ms=payload["gap_ms"],
        heading_gap_ms=payload["heading_gap_ms"],
        max_chars=payload["max_chars"],
    )
    return {
        "duration": result.duration_seconds,
        "skipped": result.skipped,
        "problems": list(result.problems),
        "stats": dict(result.stats),
    }


def _chapter_needs_render(
    chapter: Chapter,
    args: argparse.Namespace,
    out_dir: Path,
    manifest: Optional[dict] = None,
    narration_hash: str = "",
    voice: Optional[str] = None,
) -> bool:
    """True unless a matching final output or resumable WAV is present."""

    if args.force:
        return True
    previous = (manifest or {}).get("chapters", {}).get(chapter.rel, {})
    if voice is not None and previous.get("voice") != voice:
        return True
    # Manifests created before content hashing are deliberately refreshed once.
    matches_narration = bool(narration_hash) and previous.get("narration_sha256") == narration_hash
    wav = out_dir / _chapter_output_name(chapter, "wav")
    final = out_dir / _chapter_output_name(chapter, args.format)
    try:
        legacy_output_is_current = (
            not previous.get("narration_sha256")
            and final.is_file()
            and final.stat().st_mtime >= chapter.path.stat().st_mtime
        )
    except OSError:
        legacy_output_is_current = False
    if (matches_narration or legacy_output_is_current) and final.is_file():
        return False
    if matches_narration and args.format == "mp3" and wav.is_file():
        return False  # leftover WAVs from an interrupted run are reused
    return True


def _mp3_is_current(wav_path: Path, mp3_path: Path) -> bool:
    """True when ``mp3_path`` already encodes the ``wav_path`` it would be made from.

    The encode step may skip only the interrupted-run resume case: a leftover
    chapter WAV whose MP3 was already encoded from it, which shows up as an MP3
    at least as new as the WAV. A missing MP3, or one older than the WAV, cannot
    contain that audio (stale output from an earlier narration) and must be
    replaced.
    """

    if not mp3_path.is_file():
        return False
    try:
        return mp3_path.stat().st_mtime_ns >= wav_path.stat().st_mtime_ns
    except OSError:
        return False


def _render_chapters_parallel(
    selected: Sequence[Chapter],
    prepared: dict[str, list[NarrationBlock]],
    args: argparse.Namespace,
    out_dir: Path,
    manifest: dict,
    voices: dict[str, str],
    mp3_encoder: Optional[Mp3Encoder] = None,
) -> dict[str, ChapterResult]:
    """Render every chapter that needs synthesis across ``--jobs`` workers."""

    pending = [
        chapter for chapter in selected
        if _chapter_needs_render(
            chapter,
            args,
            out_dir,
            manifest,
            narration_sha256(prepared[chapter.rel]),
            voices[chapter.rel],
        )
    ]
    if not pending:
        return {}
    print(f"Rendering {len(pending)} chapter(s) with {args.jobs} parallel workers ...")
    payloads = [
        {
            "chapter": c.rel,
            "title": c.title,
            "voice": voices[c.rel],
            "output": str(out_dir / _chapter_output_name(c, "wav")),
            "blocks": [(b.text, b.kind) for b in prepared[c.rel]],
            "gap_ms": args.gap_ms,
            "heading_gap_ms": args.heading_gap_ms,
            "max_chars": args.max_chars,
        }
        for c in pending
    ]
    results: dict[str, ChapterResult] = {}
    with ProcessPoolExecutor(
        max_workers=args.jobs, initializer=_init_worker, initargs=(_worker_engine_config(args),)
    ) as pool:
        futures = {pool.submit(_worker_render, payload): payload for payload in payloads}
        for future in as_completed(futures):
            payload = futures[future]
            try:
                data = future.result()
            except Exception as exc:  # noqa: BLE001 - worker failures vary
                print(f"    worker failed: {payload['title']} ({exc})")
                data = {"duration": 0.0, "skipped": True, "problems": [str(exc)]}
            result = ChapterResult(
                duration_seconds=float(data["duration"]),
                problems=list(data["problems"]),
                stats=dict(data.get("stats") or {}),
            )
            result.skipped = bool(data["skipped"])
            results[payload["chapter"]] = result
            if not result.skipped:
                print(f"    rendered: {payload['title']} ({_fmt_seconds(result.duration_seconds)})")
                if mp3_encoder is not None:
                    wav_path = Path(payload["output"])
                    mp3_path = out_dir / _chapter_output_name(
                        next(c for c in selected if c.rel == payload["chapter"]), "mp3"
                    )
                    mp3_encoder.encode(wav_path, mp3_path)
                    if not args.keep_wav:
                        wav_path.unlink(missing_ok=True)
                    print(f"    encoded: {mp3_path.name}")
    return results


def _ffmpeg() -> str:
    path = shutil.which("ffmpeg")
    if not path:
        raise AudiobookError(
            "ffmpeg was not found on PATH; install it (https://ffmpeg.org) or "
            "use --format wav / --single-file none"
        )
    return path


def _run_ffmpeg(command: list[str]) -> None:
    result = subprocess.run(command, capture_output=True, text=True)
    if result.returncode != 0:
        raise AudiobookError(
            f"ffmpeg failed (exit {result.returncode}):\n  {result.stderr.strip()[:600]}"
        )


MP3_BIT_RATE_KBPS = 64


class Mp3Encoder:
    """WAV -> MP3 converter contract (ffmpeg or the in-process lameenc)."""

    name = "?"

    def encode(self, wav_path: Path, mp3_path: Path) -> None:  # pragma: no cover
        raise NotImplementedError


class FfmpegMp3Encoder(Mp3Encoder):
    name = "ffmpeg (libmp3lame)"

    def encode(self, wav_path: Path, mp3_path: Path) -> None:
        _run_ffmpeg([
            _ffmpeg(), "-y", "-loglevel", "error", "-i", str(wav_path),
            "-codec:a", "libmp3lame", "-q:a", "4", str(mp3_path),
        ])


class LameencMp3Encoder(Mp3Encoder):
    """Pure-pip MP3 encoding for hosts without ffmpeg (LAME under the hood)."""

    name = "lameenc"

    def encode(self, wav_path: Path, mp3_path: Path) -> None:
        import lameenc

        tmp = mp3_path.with_name(mp3_path.name + ".part")
        with wave.open(str(wav_path), "rb") as reader:
            if reader.getsampwidth() != 2:
                raise AudiobookError("MP3 encoding expects 16-bit PCM WAV input")
            encoder = lameenc.Encoder()
            encoder.set_bit_rate(MP3_BIT_RATE_KBPS)
            encoder.set_in_sample_rate(reader.getframerate())
            encoder.set_channels(reader.getnchannels())
            if hasattr(encoder, "set_quality"):
                encoder.set_quality(2)
            with open(tmp, "wb") as handle:
                while True:
                    frames = reader.readframes(64 * 1024)
                    if not frames:
                        break
                    handle.write(encoder.encode(frames))
                handle.write(encoder.flush())
        tmp.replace(mp3_path)


def select_mp3_encoder() -> Mp3Encoder:
    """Prefer ffmpeg when it is on PATH; fall back to the lameenc package."""

    if shutil.which("ffmpeg"):
        return FfmpegMp3Encoder()
    try:
        import lameenc  # noqa: F401
    except ImportError as exc:
        raise AudiobookError(
            "MP3 output needs an encoder: install ffmpeg on PATH, or 'pip install "
            f"lameenc' for the in-process encoder ({exc})"
        ) from exc
    return LameencMp3Encoder()


def _wav_duration(path: Path) -> float:
    """Duration in seconds of a PCM WAV file (0.0 when it cannot be read)."""

    try:
        with wave.open(str(path), "rb") as reader:
            rate = reader.getframerate()
            return reader.getnframes() / float(rate) if rate else 0.0
    except (OSError, wave.Error):
        return 0.0


def _ffmeta_escape(value: str) -> str:
    return (
        value.replace("\\", "\\\\")
        .replace("=", "\\=")
        .replace(";", "\\;")
        .replace("#", "\\#")
        .replace("\n", " ")
    )


def build_single_file(
    out_dir: Path,
    entries: Sequence[dict],
    title: str,
    single_format: str,
    mp3_encoder: Optional[Mp3Encoder] = None,
) -> Path:
    """Concatenate chapter WAVs into one book file (wav / mp3 / m4b).

    ``mp3`` uses the selected MP3 encoder; ``m4b`` additionally needs ffmpeg
    (it carries per-chapter markers so audiobook players can navigate).
    """

    wavs = []
    for entry in entries:
        if not entry.get("output"):
            continue
        path = out_dir / entry["output"]
        if path.suffix.lower() != ".wav":
            sibling = path.with_suffix(".wav")
            if sibling.is_file():
                path = sibling
            else:
                raise AudiobookError(
                    f"chapter WAV missing for {entry.get('title', path.name)}; "
                    "re-run with --format wav or --keep-wav before --single-file"
                )
        if not path.is_file():
            raise AudiobookError(f"chapter audio missing: {path}")
        wavs.append((path, entry))
    if not wavs:
        raise AudiobookError(
            "no chapter WAVs found to combine; run with --format wav (or --keep-wav) first"
        )

    combined = out_dir / f"{slugify(title)}.wav"
    parameters = None
    total_frames = 0
    with wave.open(str(combined), "wb") as writer:
        for path, _entry in wavs:
            with wave.open(str(path), "rb") as reader:
                current = (reader.getnchannels(), reader.getsampwidth(), reader.getframerate())
                if parameters is None:
                    parameters = current
                    writer.setnchannels(current[0])
                    writer.setsampwidth(current[1])
                    writer.setframerate(current[2])
                elif current != parameters:
                    raise AudiobookError(
                        f"chapter format mismatch in {path.name}; regenerate with one engine"
                    )
                total_frames += reader.getnframes()
                writer.writeframes(reader.readframes(reader.getnframes()))

    if single_format == "wav":
        duration = total_frames / float(parameters[2]) if parameters else 0.0
        print(f"  combined audio: {combined}  ({_fmt_seconds(duration)})")
        return combined

    target = out_dir / f"{slugify(title)}.{single_format}"
    metadata = out_dir / "chapters.ffmeta"
    sample_rate = parameters[2] if parameters else 24000
    cursor_ms = 0
    lines = [
        ";FFMETADATA1",
        f"title={_ffmeta_escape(title)}",
        "artist=The Native Contract audiobook pipeline",
        "genre=Audiobook",
    ]
    for _path, entry in wavs:
        duration_ms = int(round(float(entry.get("duration_seconds") or 0.0) * 1000))
        if duration_ms <= 0:
            continue
        start = cursor_ms
        end = cursor_ms + duration_ms
        cursor_ms = end
        lines += [
            "[CHAPTER]",
            "TIMEBASE=1/1000",
            f"START={start}",
            f"END={end}",
            f"title={_ffmeta_escape(entry.get('title', 'Chapter'))}",
        ]
    metadata.write_text("\n".join(lines) + "\n", encoding="utf-8")
    if single_format == "mp3":
        (mp3_encoder or select_mp3_encoder()).encode(combined, target)
    elif single_format == "m4b":
        _run_ffmpeg([
            _ffmpeg(), "-y", "-loglevel", "error", "-i", str(combined),
            "-i", str(metadata), "-map_metadata", "1",
            "-codec:a", "aac", "-b:a", "96k", "-movflags", "+faststart", str(target),
        ])
    else:  # pragma: no cover - argparse restricts choices
        raise AudiobookError(f"unknown single-file format: {single_format}")
    print(f"  combined audio: {target}  ({_fmt_seconds(cursor_ms / 1000)})")
    return target


# ---------------------------------------------------------------------------
# Manifest
# ---------------------------------------------------------------------------


def load_manifest(path: Path) -> dict:
    if path.is_file():
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
            if isinstance(data, dict) and data.get("schema_version") == SCHEMA_VERSION:
                return data
        except (OSError, json.JSONDecodeError):
            pass
    return {"schema_version": SCHEMA_VERSION, "chapters": {}}


def save_manifest(path: Path, manifest: dict) -> None:
    manifest["updated_at"] = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    tmp = path.with_name(path.name + ".part")
    tmp.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


# ---------------------------------------------------------------------------
# Commands
# ---------------------------------------------------------------------------


def _fmt_seconds(seconds: float) -> str:
    minutes, secs = divmod(int(round(seconds)), 60)
    hours, minutes = divmod(minutes, 60)
    return f"{hours}h {minutes:02d}m" if hours else f"{minutes}m {secs:02d}s"


def _chapter_output_name(chapter: Chapter, extension: str) -> str:
    return f"{chapter.index:02d}-{slugify(chapter.title)}.{extension}"


def command_list(chapters: Sequence[Chapter], manifest: dict, args: argparse.Namespace) -> int:
    selected = select_chapters(chapters, args.chapters, args.title_contains)
    voice_engine = "piper" if args.engine == "piper" else "kokoro-onnx"
    piper_voice = Path(args.piper_model or args.piper_voice).stem
    voices = chapter_voice_plan(chapters, voice_engine, args.voice, piper_voice)
    print(f"{'#':>3}  {'Title':<52} {'Voice':<12} {'Words':>6}  {'Est.':>7}  State")
    print("-" * 100)
    total_words = 0
    for chapter in selected:
        md = chapter.path.read_text(encoding="utf-8")
        blocks = markdown_to_blocks(md, read_code=args.read_code)
        words = sum(len(b.text.split()) for b in blocks)
        total_words += words
        estimate = words / WORDS_PER_MINUTE * 60
        entry = manifest.get("chapters", {}).get(chapter.rel, {})
        recorded = entry.get("output")
        narration_hash = narration_sha256(_narration_for(chapter, args))
        state = "done" if not _chapter_needs_render(
            chapter, args, args.out_dir, manifest, narration_hash, voices[chapter.rel]
        ) else "stale" if recorded and (args.out_dir / recorded).is_file() else "pending"
        title = chapter.title if len(chapter.title) <= 52 else chapter.title[:49] + "..."
        print(
            f"{chapter.index:>3}  {title:<52} {voices[chapter.rel]:<12} "
            f"{words:>6}  {_fmt_seconds(estimate):>7}  {state}"
        )
    print("-" * 100)
    print(
        f"{len(selected)} chapter(s), {total_words:,} words, "
        f"estimated narration {_fmt_seconds(total_words / WORDS_PER_MINUTE * 60)}"
    )
    return 0


def _titles_match(spoken: str, heading: str) -> bool:
    """True when a SUMMARY title and a chapter opening heading say the same thing."""

    normalize = lambda value: re.sub(r"[^a-z0-9]+", " ", value.lower()).strip()  # noqa: E731
    left, right = normalize(spoken), normalize(heading)
    return bool(left) and (left == right or left in right or right in left)


def _narration_for(chapter: Chapter, args: argparse.Namespace) -> list[NarrationBlock]:
    md = chapter.path.read_text(encoding="utf-8")
    blocks = markdown_to_blocks(md, read_code=args.read_code, skip_sources=not args.read_sources)
    if args.announce:
        announcement = _speakable(chapter.title)
        opens_with_its_title = (
            bool(blocks)
            and blocks[0].kind == "heading"
            and _titles_match(announcement, blocks[0].text)
        )
        if announcement and not opens_with_its_title:
            blocks.insert(0, NarrationBlock(text=announcement, kind="heading"))
    return blocks


def narration_sha256(blocks: Sequence[NarrationBlock]) -> str:
    """Return a stable digest of the exact narration submitted to the engine."""

    narration = "\n\n".join(block.text for block in blocks)
    return hashlib.sha256(narration.encode("utf-8")).hexdigest()


def command_generate(chapters: Sequence[Chapter], args: argparse.Namespace) -> int:
    selected = select_chapters(chapters, args.chapters, args.title_contains)
    if not selected:
        raise AudiobookError("no chapters selected (check --chapters / --title-contains)")

    extension = args.format
    mp3_encoder: Optional[Mp3Encoder] = None
    if not args.dry_run:
        if extension == "mp3" or args.single_file == "mp3":
            mp3_encoder = select_mp3_encoder()
            print(f"MP3 encoder: {mp3_encoder.name}")
        if args.single_file == "m4b" and not shutil.which("ffmpeg"):
            raise AudiobookError("--single-file m4b needs ffmpeg on PATH")
        if args.format == "mp3" and args.single_file != "none" and not args.keep_wav:
            raise AudiobookError(
                "--single-file needs the chapter WAVs; add --keep-wav (or use --format wav)"
            )

    out_dir: Path = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    manifest_path = out_dir / "manifest.json"
    manifest = load_manifest(manifest_path)
    manifest["book_title"] = "The Native Contract"
    manifest["dry_run"] = args.dry_run

    engine: Optional[TtsEngine] = None
    if not args.dry_run:
        engine = build_engine(args, Path(args.cache_dir))
        manifest["engine"] = engine.name
        manifest["engine_detail"] = engine.describe()
        manifest["speed"] = args.speed
        voice_engine = engine.name
        piper_voice = Path(getattr(engine, "model_path", args.piper_voice)).stem
    else:
        voice_engine = "piper" if args.engine == "piper" else "kokoro-onnx"
        piper_voice = Path(args.piper_model or args.piper_voice).stem

    voices = chapter_voice_plan(
        chapters,
        voice_engine,
        args.voice,
        piper_voice,
    )
    if engine is not None and engine.name == "kokoro-onnx" and not args.voice:
        manifest["voice_mode"] = "part-cycle"
        manifest["engine_detail"] = (
            f"kokoro-onnx voice=part-cycle ({', '.join(VOICE_CYCLE)}) speed={args.speed}"
        )
    else:
        manifest["voice_mode"] = (
            "part-cycle" if voice_engine == "kokoro-onnx" and not args.voice else "fixed"
        )
    if engine is not None:
        if manifest["voice_mode"] == "part-cycle":
            print(f"Voice plan: by book part ({', '.join(VOICE_CYCLE)})")
        else:
            print(f"Voice plan: {next(iter(voices.values()))} throughout")

    prepared: dict[str, list[NarrationBlock]] = {
        chapter.rel: _narration_for(chapter, args) for chapter in selected
    }
    render_results: dict[str, ChapterResult] = {}
    if engine is not None and args.jobs > 1:
        render_results = _render_chapters_parallel(
            selected, prepared, args, out_dir, manifest,
            voices,
            mp3_encoder if args.format == "mp3" else None,
        )

    text_dir = out_dir / "text"
    failures = 0
    total_words = 0
    total_seconds = 0.0
    for position, chapter in enumerate(selected, start=1):
        print(f"[{position}/{len(selected)}] {chapter.title}")
        blocks = prepared[chapter.rel]
        words = sum(len(b.text.split()) for b in blocks)
        total_words += words

        stem = _chapter_output_name(chapter, extension)
        output = out_dir / stem
        previous = dict(manifest.get("chapters", {}).get(chapter.rel, {}))
        entry = {**previous}
        entry.update(
            index=chapter.index,
            title=chapter.title,
            part=chapter.part,
            source=chapter.rel,
            words=words,
            chars=sum(len(b.text) for b in blocks),
            narration_sha256=narration_sha256(blocks),
            voice=voices[chapter.rel],
        )

        if args.dry_run:
            text_path = text_dir / f"{Path(stem).stem}.txt"
            text_path.parent.mkdir(parents=True, exist_ok=True)
            text_path.write_text(
                "\n\n".join(b.text for b in blocks) + "\n", encoding="utf-8"
            )
            entry["text_file"] = text_path.relative_to(out_dir).as_posix()
            entry["estimated_seconds"] = words / WORDS_PER_MINUTE * 60
            entry["dry_run"] = True
            total_seconds += entry["estimated_seconds"]
            print(f"    {words:,} words -> {entry['text_file']}")
        else:
            recorded = previous.get("output")
            wav_output = out_dir / _chapter_output_name(chapter, "wav")
            if not _chapter_needs_render(
                chapter,
                args,
                out_dir,
                manifest,
                entry["narration_sha256"],
                voices[chapter.rel],
            ) and recorded:
                print(f"    skip (already generated: {recorded})")
                total_seconds += float(previous.get("duration_seconds") or 0.0)
            else:
                assert engine is not None
                result = render_results.get(chapter.rel)
                wav_fresh = False
                if (
                    result is None
                    and args.format == "mp3"
                    and wav_output.is_file()
                    and not _chapter_needs_render(
                        chapter,
                        args,
                        out_dir,
                        manifest,
                        entry["narration_sha256"],
                        voices[chapter.rel],
                    )
                ):
                    result = ChapterResult(duration_seconds=_wav_duration(wav_output))
                    print("    reusing chapter WAV from an earlier run")

                if result is None:
                    if isinstance(engine, KokoroOnnxEngine):
                        engine.voice = voices[chapter.rel]
                    def progress(done: int, total: int) -> None:
                        print(f"    chunk {done}/{total}", end="\r", flush=True)

                    result = write_chapter_audio(
                        engine,
                        blocks,
                        wav_output,
                        paragraph_gap_ms=args.gap_ms,
                        heading_gap_ms=args.heading_gap_ms,
                        max_chars=args.max_chars,
                        progress=progress,
                    )
                    wav_fresh = True
                    print(" " * 40, end="\r")
                if result.skipped:
                    failures += 1
                    print(f"    FAILED: no audio produced for {chapter.rel}")
                    continue
                entry.pop("dry_run", None)
                entry["duration_seconds"] = round(result.duration_seconds, 3)
                entry["sample_rate"] = engine.sample_rate
                entry["output"] = stem
                if result.problems:
                    entry["problems"] = result.problems
                if result.stats:
                    entry["stats"] = result.stats
                total_seconds += result.duration_seconds
                if args.dump_text:
                    text_path = text_dir / f"{Path(stem).stem}.txt"
                    text_path.parent.mkdir(parents=True, exist_ok=True)
                    text_path.write_text(
                        "\n\n".join(b.text for b in blocks) + "\n", encoding="utf-8"
                    )
                    entry["text_file"] = text_path.relative_to(out_dir).as_posix()
                print(f"    {_fmt_seconds(result.duration_seconds)} audio -> {stem}")
                if result.problems:
                    print(
                        f"    warning: {len(result.problems)} narration chunk(s) failed "
                        "(recorded in the manifest)"
                    )
                if args.format == "mp3":
                    assert mp3_encoder is not None
                    mp3_path = out_dir / _chapter_output_name(chapter, "mp3")
                    # A WAV written by this run is always encoded; a reused
                    # leftover WAV skips the encode only when its MP3 already
                    # postdates it (interrupted-run resume). A stale MP3 from an
                    # earlier narration predates either WAV, so it is replaced.
                    if mp3_path.is_file() and not wav_output.is_file():
                        pass  # already encoded and cleaned up by parallel worker
                    elif wav_fresh or not _mp3_is_current(wav_output, mp3_path):
                        mp3_encoder.encode(wav_output, mp3_path)
                        print(f"    encoded -> {mp3_path.name}")
                    entry["output"] = mp3_path.name
                    if not args.keep_wav:
                        wav_output.unlink(missing_ok=True)

        manifest.setdefault("chapters", {})[chapter.rel] = entry
        save_manifest(manifest_path, manifest)

    manifest["selected"] = [
        {"index": c.index, "title": c.title, "source": c.rel} for c in selected
    ]
    manifest["totals"] = {
        "chapters": len(selected),
        "words": total_words,
        "audio_seconds": round(total_seconds, 3),
    }
    save_manifest(manifest_path, manifest)
    print(
        f"\n{len(selected)} chapter(s), {total_words:,} words, "
        f"{'estimated ' if args.dry_run else ''}{_fmt_seconds(total_seconds)} "
        f"{'narration' if args.dry_run else 'audio'}"
    )
    print(f"manifest: {manifest_path}")

    if args.single_file != "none":
        entries = [
            manifest["chapters"][c.rel]
            for c in selected
            if manifest.get("chapters", {}).get(c.rel, {}).get("output")
        ]
        build_single_file(
            out_dir, entries, "The Native Contract", args.single_file, mp3_encoder
        )

    if failures:
        print(f"{failures} chapter(s) produced no audio; see the log above")
        return 1
    return 0


def command_voice_sample(args: argparse.Namespace) -> int:
    engine = build_engine(args, Path(args.cache_dir))
    paragraph = (
        "Every widget in this library is a contract. The same application code, "
        "written once against the shared model, is carried by each backend onto "
        "native controls that behave the way users of that platform expect."
    )
    payload = engine.synthesize(paragraph)
    out_dir: Path = args.out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    detail = getattr(engine, "voice", None) or Path(getattr(engine, "model_path", "default")).stem
    target = out_dir / f"voice-sample-{engine.name}-{slugify(detail)}.wav"
    with wave.open(str(target), "wb") as writer:
        writer.setnchannels(1)
        writer.setsampwidth(2)
        writer.setframerate(engine.sample_rate)
        writer.writeframes(payload)
    seconds = len(payload) / 2 / engine.sample_rate
    print(f"voice sample: {target} ({seconds:.1f}s, {engine.describe()})")
    return 0


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="generate_audiobook.py",
        description="Generate a spoken-word audiobook of book/ (The Native Contract).",
        formatter_class=argparse.ArgumentDefaultsHelpFormatter,
        epilog="Engines: kokoro-onnx (recommended), piper. MP3: ffmpeg or lameenc.",
    )
    parser.add_argument("--book-dir", type=Path, default=DEFAULT_BOOK_DIR,
                        help="manuscript root containing SUMMARY.md")
    parser.add_argument("--out-dir", type=Path, default=DEFAULT_OUT_DIR,
                        help="output directory for audio and manifest.json")
    parser.add_argument("--cache-dir", type=Path, default=default_cache_dir(),
                        help="model cache directory (env: " + CACHE_DIR_ENV + ")")
    parser.add_argument("--engine", choices=["auto", "kokoro-onnx", "piper"], default="auto",
                        help="TTS engine; auto tries kokoro-onnx, then piper")
    parser.add_argument("--voice", default=None,
                        help="Kokoro voice name (see --list-voices); set one voice instead of the default part rotation")
    parser.add_argument("--lang", default="en-us", help="Kokoro language code")
    parser.add_argument("--speed", type=float, default=DEFAULT_SPEED,
                        help="speaking rate (0.5-2.0)")
    parser.add_argument("--model-path", default="", help="Kokoro model file override")
    parser.add_argument("--voices-path", default="", help="Kokoro voices file override")
    parser.add_argument("--piper-model", default="", help="piper .onnx voice file")
    parser.add_argument("--piper-voice", default="en_US-lessac-medium",
                        help="piper voice name to download when --piper-model is absent")
    parser.add_argument("--no-download", action="store_true",
                        help="never fetch models; fail instead")
    parser.add_argument("--download-models", action="store_true",
                        help="fetch the engine model files now and exit")
    parser.add_argument("--list-voices", action="store_true",
                        help="print the recommended voice set and exit")
    parser.add_argument("--list", action="store_true",
                        help="print the chapter inventory (words, estimate, state)")
    parser.add_argument("--chapters", default="", help="chapter range, e.g. 1-3,7")
    parser.add_argument("--title-contains", action="append", default=[],
                        help="only chapters whose title contains this text (repeatable)")
    parser.add_argument("--dry-run", action="store_true",
                        help="convert Markdown to narration text only; no engine needed")
    parser.add_argument("--dump-text", action="store_true",
                        help="also write narration text files next to the audio")
    parser.add_argument("--format", choices=["mp3", "wav"], default=DEFAULT_FORMAT,
                        help="per-chapter audio format (mp3 needs ffmpeg or lameenc)")
    parser.add_argument("--keep-wav", action="store_true",
                        help="keep intermediate WAVs when --format mp3")
    parser.add_argument("--single-file", choices=["none", "wav", "mp3", "m4b"], default="none",
                        help="combine all chapters into one book file (m4b = chapters)")
    parser.add_argument("--jobs", type=int, default=1,
                        help="parallel chapter-synthesis worker processes")
    parser.add_argument("--threads", type=int, default=0,
                        help="ONNX intra-op threads per engine (0 = auto: all cores, "
                             "or cores divided by --jobs)")
    parser.add_argument("--force", action="store_true",
                        help="regenerate chapters whose output already exists")
    parser.add_argument("--read-code", action="store_true",
                        help="narrate fenced code blocks too (default: skip them)")
    parser.add_argument("--read-sources", action="store_true",
                        help="narrate each chapter's trailing 'Sources:' line")
    parser.add_argument("--no-announce", dest="announce", action="store_false", default=True,
                        help="do not read the chapter title at the start of each file")
    parser.add_argument("--gap-ms", type=int, default=300,
                        help="silence between paragraphs (milliseconds)")
    parser.add_argument("--heading-gap-ms", type=int, default=650,
                        help="silence after a heading (milliseconds)")
    parser.add_argument("--max-chars", type=int, default=420,
                        help="target maximum characters per synthesis chunk")
    parser.add_argument("--voice-sample", action="store_true",
                        help="synthesize one demo paragraph and exit")
    return parser


def main(argv: Optional[Sequence[str]] = None) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        try:
            sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        except (OSError, ValueError):
            pass

    args = build_parser().parse_args(argv)

    if not 0.5 <= args.speed <= 2.0:
        print("error: --speed must be between 0.5 and 2.0", file=sys.stderr)
        return 2
    if args.jobs < 1:
        print("error: --jobs must be at least 1", file=sys.stderr)
        return 2

    if args.list_voices:
        print("Recommended Kokoro voices (all 54 v1.0 voices work with --voice):")
        for name, description in RECOMMENDED_VOICES.items():
            marker = " (voice-sample default)" if name == DEFAULT_VOICE else ""
            print(f"  {name:<12} {description}{marker}")
        print(
            "\nAudiobook default rotation by book part: "
            + ", ".join(VOICE_CYCLE)
            + "\nAudition one: python scripts/generate_audiobook.py "
            "--voice <name> --voice-sample"
        )
        return 0

    try:
        if args.download_models:
            args.no_download = False
            if args.engine in ("auto", "kokoro-onnx"):
                _ensure_kokoro_files(args, Path(args.cache_dir))
            if args.engine in ("auto", "piper"):
                _ensure_piper_model(args, Path(args.cache_dir))
            print("model files are cached and ready")
            return 0

        chapters = load_chapters(args.book_dir, include_meta=False)
        if not chapters:
            raise AudiobookError(f"no chapters found under {args.book_dir}")
        print(f"Book: {args.book_dir}  ({len(chapters)} content files)")

        if args.voice_sample:
            return command_voice_sample(args)

        manifest = load_manifest(args.out_dir / "manifest.json")
        if args.list:
            return command_list(chapters, manifest, args)

        if args.dry_run:
            print("Dry run: converting Markdown to narration text (no audio).")
        return command_generate(chapters, args)
    except AudiobookError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("\ninterrupted; re-run to resume from the chapters already written", file=sys.stderr)
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
