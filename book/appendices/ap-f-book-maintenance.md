# Appendix F — How This Book Is Maintained

*The Native Contract* is a living manuscript maintained in the same repository as
the library, versioned against it, and revised in the same sessions that change the
code. This appendix is the operator's manual for that process — read it if you are
updating the book, or if you want to copy the pattern for your own project's docs.

## The moving parts

| File | Job |
|---|---|
| `book/README.md` | What the book is; status; commercial license notice; reading instructions; tracked version |
| `book/SUMMARY.md` | Table of contents (mdBook-compatible) |
| `book/meta/OUTLINE.md` | Full chapter list with page targets (≈500-page first edition) and current progress |
| `book/meta/STYLE.md` | Voice, terminology, sample rules, chapter skeleton, page accounting |
| `book/meta/SOURCES.md` | Chapter → `crates/`/`examples/`/`docs/` mapping plus a high-traffic-file fan-out table |
| `book/meta/polish-log.md` | Every revision pass: the 20-pass first-draft cadence and all later maintenance entries |
| `.github/skills/book-update/SKILL.md` | The workflow an agent or contributor follows |
| `scripts/build_book_pdf.py` | Compiles book Markdown (`SUMMARY.md`) into a styled PDF via headless Chrome/Chromium `--print-to-pdf` |
| `scripts/check_book.py` | Structure/skeleton/link/outline checker; `--pages` accounting, `--self-test` fixtures |
| `scripts/check_book_samples.py` | Rust-fence inventory; compiles only explicit standalone samples, never inferred fragments |
| `AGENTS.md` (Book convention) | Makes book maintenance a project requirement |

## The maintenance workflow

Run it after any **user-visible** change (new widget, API/behavior change, capability
status change, example rework, roadmap shift):

1. **Map the change to chapters** through `meta/SOURCES.md` (use the high-traffic
   table for wide-reaching files like `crates/native-gui-core/src/ui.rs`).
2. **Re-read `meta/STYLE.md`** — voice, terminology, callouts, sample rules.
3. **Update the affected chapters**: prose, tables, samples (verified against
   `crates/`), capability status (mirror `docs/quality/testing-matrix.md` and the backlog —
   never overstate), and platform/honesty callouts.
4. **Refresh `meta/OUTLINE.md`** page counts and status for the chapters touched;
   update `SUMMARY.md` and `SOURCES.md` if the structure changed.
5. **Append a maintenance entry** to `meta/polish-log.md` (newest first): date, files,
   trigger (backlog ID or source change), verification.
6. **Verify**: run the code gates if the change is code-adjacent; re-run cheap
   commands quoted in the chapters; run `python scripts/check_book.py` (0 issues;
   `--pages` when lengths changed); confirm SUMMARY ↔ OUTLINE ↔ files agree.

## Rust sample audit

Run `python scripts/check_book_samples.py --compile` when changing Rust examples.
The audit inventories every `rust` fence. A fence is compiled only when the line
immediately before it is `<!-- sample: standalone -->`; everything else is reported
as a fragment. This is deliberately conservative: most book samples demonstrate a
method, a trait fragment, or a sequence that relies on surrounding application
state, and wrapping them into invented imports and a `main` function would test the
harness rather than the book.

The first audit found 108 fragments and zero standalone samples. Later passes
added explicit standalone markers (`<!-- sample: standalone crate=native-gui -->`),
bringing the verified standalone count to 34 crate-backed samples (alongside 165
fragments), and wiring `check_book_samples.py` directly into `check_all.py` as an
automated workspace hygiene gate. The fixture test
`python scripts/check_book_samples_test.py` continues to protect the marker rules.

## Publication PDF compilation

Run `python scripts/build_book_pdf.py` to synthesize *The Native Contract* into a
publication-grade, self-contained PDF (`book/the-native-contract.pdf`). The script
walks `book/SUMMARY.md`, resolves chapter order and relative assets, embeds Pygments
syntax highlighting and custom paged-media CSS (`book/theme/custom.css`), and prints
with headless Chrome or Chromium (`google-chrome`, `google-chrome-stable`, `chromium`,
`chromium-browser`, or `chrome`) or Microsoft Edge (`msedge`, `microsoft-edge`).
Those browsers are invoked with `--print-to-pdf`, not the DevTools Protocol.
A system `wkhtmltopdf` binary is the fallback. The PyPI package `wkhtmltopdf` is not
that binary.

Key options include:
- `--keep-html`: Preserves the intermediate compiled HTML document for inspecting layout and typography.
- `--output <path>`: Directs PDF generation to a custom output path.
- `--title <title>`: Sets custom document metadata.

Fixed table layout constraints (`table-layout: fixed; width: 100%`) and heading
break-containment rules (`break-inside: avoid;`, `break-before: avoid;`) ensure
cross-platform comparison tables and chapter sections render cleanly across physical
page bounds without orphan headers or margin clipping.

## Adding a chapter or appendix

1. Create `book/<part>/ch-NN-slug.md` (or `appendices/ap-X-slug.md`) using the
   chapter skeleton in `meta/STYLE.md` (opening, body, Summary, Try it, Sources).
2. Add it to `SUMMARY.md` and `meta/OUTLINE.md` (with target pages), and add its
   source mapping to `meta/SOURCES.md`.
3. Log the addition in `meta/polish-log.md`.

## History: the first draft and the 20-pass cadence

The first draft was written against `Native GUI 0.1.1` (2026-09-14) and then
polished through twenty recorded passes (`meta/polish-log.md`, passes 1–20), each
with a single focus — structure, terminology, voice, sample accuracy, cross-refs,
diagrams, chapter endings, fact-checking, platform notes, backend depth, testing
depth, case-study coherence, performance claims, appendices, redundancy,
reader experience, repo-convention consistency, final QA — before the manuscript
entered maintenance mode. The pass structure is a template for any large document
maintained over time: one dimension per pass, recorded, so improvements are
auditable and regressions of quality have a place to be caught.

## Rules that matter most

- **The code is the source of truth.** When prose and code disagree, fix the prose
  and log it.
- **Never overstate.** Partial capabilities carry their status and a backlog pointer;
  state actual evidence rather than aspirational readiness.
- **Never invent API.** If a sample cannot be verified against the crates, rewrite it to
  the verified fragment.
- **Keep the overhang.** The outline targets slightly above 500 pages so expansion
  and tightening both have room.
- **One edit, all references.** Renames update `SUMMARY.md`, `OUTLINE.md`, and every
  cross-reference together.

## Contributing a correction

Find the chapter owning the affected sources (`meta/SOURCES.md`), verify the current
behavior against code, apply the smallest correct edit, and add a maintenance entry
with the evidence. If the correction reveals a *library* gap rather than a book
error, file a backlog row too — the book's accuracy is downstream of the project's,
and the backlog is where the project's promises live.

*Sources:* `book/meta/*`, `scripts/build_book_pdf.py`, `book/theme/custom.css`, `.github/skills/book-update/SKILL.md`, `AGENTS.md`.

**See also:** Chapter 34 (working in the repository), `book/README.md` (status and
tracked version).
