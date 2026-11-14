---
name: book-update
description: 'Maintain and extend "The Native Contract", the technical book in `book/` (plain Markdown, ~500-page first-edition target, mdBook-compatible). Use when a user-visible change lands (new widget, API/behavior change, capability status, example rework, roadmap shift), when asked to update/resync the book, when adding a chapter or appendix, or after any session that changed `crates/`, `apps/native-gui-examples/examples/`, or canonical `docs/`.'
argument-hint: '[optional: chapter, capability, or changed file]'
---

# Update the Book

Keeps `book/` (*The Native Contract*) in sync with the codebase, in the same session as
the change that made it stale. The code is the source of truth; the book explains it.

## When to run

Run after **any user-visible change**:

- a new `WidgetKind`, `Ui::set_*` accessor, `UiEvent`, or `Backend` capability;
- a behavior change in a backend (Win32, GTK4, Cocoa, Mock) or in the shared model;
- a capability status change (Mock-only → native, "in development" → GA, new
  `GuiError::UnsupportedCapability` path);
- an example pair added/reworked (`gui_*` + `mock_*`), a roadmap or PRD shift, or a
  testing/screenshot/benchmark change;
- a `README.md` positioning change that Chapter 1/2/35 restate.

Skip it only for changes with no user-visible surface (internal refactors, CI
plumbing, backlog bookkeeping).

## Workflow

1. **Identify affected chapters.** Map the changed files through
   `book/meta/SOURCES.md`. The "High-traffic files" table there widens the fan-out
   (`crates/native-gui-core/src/ui.rs` and `crates/native-gui-core/src/widgets.rs` touch most of Parts I–III).
2. **Re-read `book/meta/STYLE.md`** before editing: voice, terminology, sample rules,
   platform-note and honesty callouts, chapter skeleton.
3. **Update the chapters.** For each affected chapter:
   - fix prose, tables, and code samples against the current API (signatures, names,
     feature gates — verify against `crates/`, never guess);
   - update capability status honestly (mirror `docs/quality/testing-matrix.md` and
     `docs/backlog.md`); never claim parity the matrix does not show;
     For backlog status, treat `docs/backlog.md` as active work and `docs/archive/backlog-archive.md` as completed history only; archived rows are not open or claimable.
   - add or adjust **Platform note** / **Honesty** callouts where behavior differs;
   - keep samples under ~40 lines and point long programs at the `apps/native-gui-examples/examples/` file.
4. **Refresh the ledger.** Update `Current pp` (1 page ≈ 300 words) and `Status` for
   changed chapters in `book/meta/OUTLINE.md`. If a chapter was added/renamed/moved,
   update `book/SUMMARY.md` and the chapter's row in `meta/SOURCES.md` in the same
   edit.
5. **Log the revision.** Append a newest-first entry to `book/meta/polish-log.md`
   under "Maintenance updates": date (UTC), files touched, trigger (backlog ID or
   source change), and verification done.
6. **Verify.**
   - `python scripts/check_book.py` must report 0 issues (`--pages` after length
     changes; `--self-test` proves the checker itself);
   - `cargo test` and `cargo check --examples` when the change is code-adjacent (the
     book itself has no build step);
   - re-run any command printed in the changed chapters if it is cheap;
   - walk the changed chapters' relative links (GitHub + mdBook relative paths);
   - confirm `SUMMARY.md` ↔ `OUTLINE.md` ↔ files on disk agree (chapter count, names).

## Print and PDF changes

When `scripts/build_book_pdf.py` CSS or HTML transforms, wide tables or book images change, `check_book.py` is not enough: it reads Markdown. Chrome shrinks the **whole** document when one element overflows the page, and a falling page count can hide that (B-1436). Follow `docs/guides/agent-verification-contract.md` §7:

- build before and after with `python scripts/build_book_pdf.py -o target/book-<before|after>.pdf --keep-html`;
- run `python scripts/check_book_pdf_layout.py <pdf> --html <compiled.html>` to verify layout invariants (cover full-bleed ±1.5 pt, dominant body font 10.0–11.0 pt, 0 stranded headings; B-1436 / B-1446);
- compare the page count, dominant body size (10.5 pt), full-bleed cover, stranded headings or plate titles, mid-word splits and body word count;
- view the changed pages at actual size.

Captions and counts are claims: open every PNG a caption describes, and derive counts from `python scripts/update_screenshot_gallery.py --stats`. "Complete" means N/N.

### Comparison figures: look before you call a build good

A green build, manifest and atlas check say nothing about how a figure prints. Before you call any book build good:

1. Render every page that holds a screenshot row (`pdftoppm -r 110 -f N -l N`) and look at each one. Check that the frames in a row are the same size, that the captions sit on one line, that nothing runs past the right margin, and that no capture is a small thumbnail floating in an empty frame. `check_book_pdf_layout.py` (check 4) measures the frames, but it does not look at the content.
2. Compare the content of the lanes, not just their pixel sizes. Every lane in a row must show the same app state (same document, selection, step, data and window size) and have no overlapping, clipped, missing or collapsed controls. Open the full-resolution PNG when the thumbnail is unclear.
3. If a lane does not match, add it to `docs/screenshots/comparison-holds.json` with a reason and a backlog row. The figure then prints a Withheld cell, and `check_book.py` fails if the image comes back. Write a short, plain caption naming the lanes shown and why the others are withheld. Do not write captions that explain a mismatch away, and never edit a capture.
4. Remove a hold only after a recapture from a commit that fixes the cause, followed by a side-by-side check.

## Adding a chapter

1. Create `book/<part>/ch-NN-slug.md` (or `appendices/ap-X-slug.md`) using the
   chapter skeleton in `meta/STYLE.md`.
2. Add the file to `book/SUMMARY.md` and to `meta/OUTLINE.md` (with target pages), and
   add its source mapping to `meta/SOURCES.md`.
3. Log the addition in `meta/polish-log.md`.

## Rules

- Never delete or renumber chapter headings without updating `SUMMARY.md`,
  `OUTLINE.md`, and every cross-reference, in one edit.
- Never invent API. If a sample cannot be verified against `crates/`, rewrite it to the
  verified fragment instead of guessing.
- Keep the page overhang: the OUTLINE targets ≈ 500 pages total, so expansions and
  retirements both have room.
- The book is a proprietary commercial publication (All Rights Reserved) accompanying an
  open-source MIT-licensed codebase — preserve copyright, commercial reservation, and licensing boundaries intact.
