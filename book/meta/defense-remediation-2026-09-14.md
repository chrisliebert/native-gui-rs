# Book Defense — Review Board Remediation Plan & Execution Record

**Date:** 2026-09-14
**Scope:** *The Native Contract* (`book/`) — structure, claims, coverage, tooling,
and maintainability, examined by the board in
[`defense-examination-2026-09-14.md`](defense-examination-2026-09-14.md).
**Method:** every finding is reproducible from the repository (file citations in the
examination), and every remediation below is either applied in this session with its
artifacts named, or converted into a tracked backlog row with an explicit first
phase.

**Review Board Committee:** Prof. E. Richter (chair), Prof. K. Tanaka (external),
Prof. M. Silva, Prof. D. Okonkwo, Prof. L. Voronova, Prof. A. Diallo (external).

---

## 1. Executive Board Verdict

The manuscript passes with revisions. The board found the pedagogical order sound,
the claim traceability strong (evidence grammar `L0–L4` used consistently, honesty
callouts present for every partial capability examined), and the maintenance system
(`meta/SOURCES.md` + `book-update`) real rather than aspirational.

Five Major findings were raised and are all addressed in this session or scheduled
with a first phase:

- **BD-01** (draft depth ≈220 pp of the ≈500-page target) → expansion program filed
  as **B-377**, with the thinnest chapters named.
- **BD-02** (samples never compiled) → provenance policy strengthened (R-6) and a
  verification-harness spike filed as **B-378**.
- **BD-03** (mdBook claim unexecutable) → **fixed**: `book/book.toml` added.
- **BD-04** (`crates/native-gui-core/src/i18n.rs` absent from the manuscript) → **fixed**: Chapter 12 gains
  the localization section; `SOURCES.md` and the glossary updated.
- **BD-05** (no automated book checks) → **fixed**: `scripts/check_book.py` with
  `--pages` and `--self-test`, wired into CI hygiene, contributor validation, the
  agent instructions, and the maintenance skill.

Minor findings: BD-06 (number cross-note, fixed), BD-07 (thin part intros, fixed),
BD-11 (exercise reference rule, fixed), BD-12 (CONTRIBUTING integration, fixed);
BD-08, BD-09, BD-10 accepted as designed.

---

## 2. Findings and Remediation Status

| ID | Severity | Finding | Remediation | Status |
|---|---|---|---|---|
| BD-01 | Major | Draft at ≈220 pp of the ≈500-page first-edition target | R-9: B-377 phased expansion program | **Filed** |
| BD-02 | Major | ~150 Rust samples never compiled; drift risk | R-6 policy; R-9: B-378 harness spike | **Applied + Filed** |
| BD-03 | Major | `mdbook serve book` claim unexecutable (no config) | R-1: `book/book.toml` | **Applied** |
| BD-04 | Major | `crates/native-gui-core/src/i18n.rs` + `mock_i18n` missing from the book | R-2: ch. 12 localization section | **Applied** |
| BD-05 | Major | No automated book checks or CI wiring | R-3: `scripts/check_book.py` + wiring | **Applied** |
| BD-06 | Minor | Working-set figures read as two claims (ch. 1/26) | R-4: canonical cross-note | **Applied** |
| BD-07 | Minor | Parts I and VI intros thinner than peers | R-5: intro expansions | **Applied** |
| BD-08 | Minor | Appendices exempt from chapter skeleton | Documented in `meta/STYLE.md` | Accepted |
| BD-09 | Minor | Figures unnumbered except ch. 4/8 | Caption-only convention retained | Accepted |
| BD-10 | Minor | Honesty statement repeated four times | Intentional authority statement | Accepted |
| BD-11 | Minor | Exercises could cite unstable details | R-6: stable-anchor rule | **Applied** |
| BD-12 | Minor | `CONTRIBUTING.md` never mentions the book | R-7: workflow/validation/checklist | **Applied** |

**Backlog mapping (applied 2026-09-14).** BD-01 → `B-377`; BD-02 → `B-378`;
BD-03…BD-07 and BD-11/BD-12 → `B-376` (applied and closed with evidence);
BD-08/BD-09/BD-10 accepted as designed (no row); the board's follow-up audit →
`B-379` (P3, open). Every finding is traceable in the shared backlog, per the
repository's source-of-truth rules.

---

## 3. Applied Remediations — Execution Record

### R-1 (BD-03) — mdBook configuration
- Added `book/book.toml` (`src = "."`, title, authors, description) so the README's
  `mdbook serve book` instruction is executable as printed; the README sentence now
  names the bundled configuration.

### R-2 (BD-04) — Localization coverage
- Added "Localization: the i18n model" to Chapter 12: `Locale` normalization and the
  fallback chain, `MessageCatalog`/`Localizer` (`tr`/`trn`), CLDR-lite plural
  categories, missing-key recording, portable number formatting (with the
  fixture-quality caveat), and runtime `set_locale` switching, with a verified
  snippet drawn from the module API.
- Chapter 12's "In this chapter" list and Sources line updated; `meta/SOURCES.md`
  row 12 now maps `crates/native-gui-core/src/i18n.rs` and `examples/mock_i18n.rs`.

### R-3 (BD-05) — Book checker and wiring
- New `scripts/check_book.py`: SUMMARY ↔ files parity, chapter skeleton
  (`## Summary`/`## Try it`/`*Sources:*`), appendix Sources rule, relative-link
  resolution, `meta/OUTLINE.md` referencing, `--pages` accounting (1 page = 300
  words), and `--self-test` fixtures (healthy mini-book must pass; a broken link, a
  missing skeleton, and an unreferenced chapter must be caught).
- Wired into: the CI `hygiene` job, `CONTRIBUTING.md` local validation, the
  `AGENTS.md` command list, the `book-update` skill's verification step, and
  Appendix F.

### R-4 (BD-06) — Number cross-note
- Chapter 26 now states that the two working-set figures come from two documented
  runs of the same protocol (`docs/benchmarks/comparison.md` comparison run:
  0.67 MiB / 16.84 MiB; `docs/benchmarks/benchmark-results.md` adjacent measurement:
  0.66 MiB / 16.31 MiB), keeping both hosts attached.

### R-5 (BD-07) — Part intros
- Part I and Part VI intros gained "what you will be able to do / take away"
  paragraphs so every part opener states an outcome, not just a topic list.

### R-6 (BD-02, BD-11) — Style rules
- `meta/STYLE.md`: samples must carry **provenance** (a named source file or an
  explicit verified-fragment marker), and exercises must reference **stable anchors**
  (files, commands, walkthrough scenarios) rather than line numbers or transient UI
  details.

### R-7 (BD-12) — Contributor integration
- `CONTRIBUTING.md`: the development workflow gains a book step; local validation
  gains `python scripts/check_book.py`; the PR checklist gains the book item.

### R-8 — Records and status
- `book/README.md` links the defense documents; Appendix F documents the checker and
  the review records; `meta/OUTLINE.md` carries the review note and refreshed counts;
  `meta/polish-log.md` gains the maintenance entry; `CHANGELOG.md` records the work.

### R-9 (BD-01, BD-02) — Scheduled follow-ups (filed in `docs/backlog.md`)
- **B-377** — Book expansion phase 1: raise the manuscript toward the outline
  targets, starting with the thinnest chapters (14, 16, 21, 22, 25, 28, 30, 31) and
  Parts IV–V, one logged `book-update` pass at a time.
- **B-378** — Sample verification harness spike: extract fenced Rust blocks,
  classify fragments vs compilable samples, compile the compilable subset against
  the crate, and decide CI wiring.
- **B-379** — Board follow-up audit at the first-edition declaration (or the next
  capability wave): re-audit BD-01 progress and the B-378 outcome, refresh these
  records. (Filed from the board's closing note.)

---

## 4. Verification (session close)

- `python scripts/check_book.py --self-test` — **PASS** (fixtures: healthy book
  clean; broken link, missing skeleton, unreferenced chapter all caught).
- `python scripts/check_book.py` — **0 issues** (SUMMARY parity, skeletons, links,
  outline references). The checker earned its keep immediately: it detected the
  `meta/OUTLINE.md` row corruption (rows 24/29/34/A lost to an editing accident;
  duplicated stale rows), which was repaired and re-verified (duplicate scan clean).
- `python scripts/check_book.py --pages` — 50 content files, 66,611 words,
  **222.0 pp** (now the authoritative progress figure in `meta/OUTLINE.md`).
- Book-wide relative-link check — **0 broken**.
- `cargo test` — **PASS**.
- `cargo check --examples` — **PASS**.
- `python scripts/check_backlog.py` — **359 rows, 0 issues / 0 warnings** (B-376
  closed; B-377/B-378 filed open).

*Board note:* the next examination should re-audit BD-01 progress (page totals in
`meta/OUTLINE.md`) and BD-02 outcomes (B-378 decision record). A suitable trigger is
the first-edition declaration or the next user-visible capability wave — tracked as
`B-379`.
