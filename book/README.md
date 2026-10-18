# The Native Contract

**Building cross-platform desktop applications in Rust with Native GUI**

| | |
|---|---|
| **Edition** | First edition, living manuscript |
| **Tracks** | Native GUI `1.0.0` |
| **Last synced** | 2026-10-18 |
| **Format** | Plain Markdown (`.md`), mdBook-compatible layout |
| **License** | Commercial / All Rights Reserved (Proprietary publication; not open source) |

---

> **Notice:** *The Native Contract* is a proprietary commercial publication. All rights are reserved. While the Native GUI library and codebase are open source under the MIT License, this book is sold separately and is not licensed under the MIT License or open source terms.

## What this book is

This is the technical book for **Native GUI**, a cross-platform GUI library for Rust
that compiles one shared widget API down to genuine OS controls — real Win32 controls on
Windows, real GTK4 controls on Linux, AppKit on macOS — plus a headless
`Mock` backend that makes the whole widget graph testable without a display server.
The same seam also carries a WebAssembly/HTML5 DOM lane and an in-development terminal
(TUI) lane, documented in Chapter 41.

The book's name comes from its subject. Every widget in this library is a **contract**:
a promise that the same application code, written once against the shared model, is
carried by each backend onto native controls that behave the way users of that platform
expect. The book explains the shared model, walks each backend through its mapping, and
shows how the contract is kept in sync by the test matrix, the Mock lane, and the
capability system.

## Who it is for

- **Application developers** who want to ship a native desktop app in Rust and need a
  complete API guide.
- **Contributors and backend engineers** working on Win32, GTK4, Cocoa, WebAssembly,
  the terminal lane, or Mock.
- **Reviewers, testers, and release engineers** responsible for cross-platform evidence.
- **Decision makers** evaluating native controls versus webview shells.

Start with [How to Read This Book](front/02-reading-paths.md) if you already know which
of those you are.

## Status — a living book

This book is continuously updated alongside the project. It is intentionally maintained
as plain Markdown so that it can be reviewed in the same pull requests as the code.

- **Target length:** ≈ 500 pages (≈ 150,000 words at 300 words/page).
- **Current progress:** 41 chapters, 6 appendices, front matter, and part
  introductions across 56 content files. The measured word and page totals
  live in [`meta/OUTLINE.md`](meta/OUTLINE.md); run
  `python scripts/check_book.py --pages` from the repository root for a fresh
  measurement. Earlier chapters have completed the 20-pass cadence and
  subsequent maintenance; newer chapters retain their individual draft status.
  The remaining distance to the ≈ 500-page target
  is worked in `book-update` maintenance cycles (B-377; per-chapter gap in
  [`meta/OUTLINE.md`](meta/OUTLINE.md)).
- **Polish history:** every revision pass is recorded in
  [`meta/polish-log.md`](meta/polish-log.md).
- **Source map:** each chapter lists the `crates/`, `examples/`, and `docs/` files it is
  responsible for in [`meta/SOURCES.md`](meta/SOURCES.md).
- **Style rules:** [`meta/STYLE.md`](meta/STYLE.md).

> **Honesty rule.** The book never claims support the library does not have. Where a
> capability is partial — such as the Cocoa backend, or a Mock-only API — the text says
> so explicitly. Use the [testing matrix](../docs/quality/testing-matrix.md),
> [claim-to-evidence ledger](../docs/quality/claim-evidence-ledger.md), and
> [active backlog](../docs/backlog.md) for current evidence and remaining work;
> completed rows may live in the [archive](../docs/archive/backlog-archive.md).

## Reading the manuscript

There is no build step required. Open any chapter file directly.

If you prefer a rendered book, the bundled [`book.toml`](book.toml) makes this tree
directly buildable with [mdBook](https://rust-lang.github.io/mdBook/):

```bash
# optional local preview (not required to read or edit the book)
cargo install mdbook
mdbook serve book
```

[SUMMARY.md](SUMMARY.md) is the mdBook table of contents; keep it in sync whenever chapters
are added, renamed, or moved.

## Listening to the book

An audiobook generator ships with the manuscript: `scripts/generate_audiobook.py`
reads `book/SUMMARY.md` order, converts every chapter from Markdown to narration
prose, and synthesizes one 24 kHz mono MP3 per chapter with an open-source TTS engine —
Kokoro-82M through `kokoro-onnx` by default (the model auto-downloads on first use),
with a lighter `piper-tts` fallback.

```bash
pip install kokoro-onnx soundfile lameenc          # engine + MP3 encoder
python scripts/generate_audiobook.py --list        # inventory + duration estimate
python scripts/generate_audiobook.py --dry-run     # narration text only, no engine
python scripts/generate_audiobook.py --jobs 3      # synthesize into dist/audiobook/
python scripts/generate_audiobook.py --voice am_fenrir  # use one narrator throughout
python scripts/analyze_audiobook.py                # QA report over the result
```

By default, Kokoro rotates `af_bella`, `am_fenrir`, `bf_emma`, and `bm_george`
between book parts, keeping one narrator within each part. Use `--voice <name>`
to choose one Kokoro voice for the whole book; `--list-voices` shows the choices
and `--voice-sample` auditions one. Piper uses its configured model voice instead
of rotating.

MP3 encoding uses ffmpeg when it is on PATH, otherwise the in-process `lameenc`
package; `--format wav` keeps lossless intermediates, and `--single-file m4b`
combines everything into one chapter-marked audiobook when ffmpeg is available.
Runs are resumable — finished chapters and leftover WAVs from an interrupted run
are reused — and `scripts/analyze_audiobook.py` reports duration, pace, silence,
clipping, and manifest consistency per chapter. Code blocks, mermaid diagrams, and
tables are intentionally not narrated; `--read-code` opts code in. Listeners should
treat the Markdown as the source of truth, exactly as reviewers do.

## Maintained by the project, for the project

The book is part of the repository's delivery workflow. When a capability changes, the
book changes with it, in the same session:

- Agent instructions: the **Book** convention in [`../AGENTS.md`](../AGENTS.md).
- Workflow: the [`book-update` skill](../.github/skills/book-update/SKILL.md).
- Change detection: chapter → source mapping in [`meta/SOURCES.md`](meta/SOURCES.md).
- Revision evidence: [`meta/polish-log.md`](meta/polish-log.md).
- Automated checks: `python scripts/check_book.py` (structure, skeletons, links,
  outline parity; `--pages` accounting).
- Review evidence: the board examination and its remediation record in
  [`meta/defense-examination-2026-09-14.md`](meta/defense-examination-2026-09-14.md)
  and [`meta/defense-remediation-2026-09-14.md`](meta/defense-remediation-2026-09-14.md).

Corrections should be made directly in the affected chapter, with the source of truth
being the code, then `docs/reference/widget-reference.md`, exactly as `docs/README.md` defines for
the rest of the documentation set.

## Contents

- **Front matter** — `front/`
- **Part I: Foundations** — `part-1-foundations/`
- **Part II: Building Applications** — `part-2-building-applications/`
- **Part III: The Backends** — `part-3-backends/`
- **Part IV: Quality and Operations** — `part-4-quality/`
- **Part V: Case Studies** — `part-5-case-studies/`
- **Part VI: Contributing and the Future** — `part-6-contributing-and-future/`
- **Appendices** — `appendices/`

The full chapter list with page targets lives in [`meta/OUTLINE.md`](meta/OUTLINE.md).
