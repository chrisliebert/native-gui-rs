# Doctoral Defense Examination — *The Native Contract*

## Manuscript: *The Native Contract — Building cross-platform desktop applications in Rust with Native GUI*

**Candidate:** The Native GUI book maintainers
**Date of Defense:** September 14, 2026
**Institution:** Department of Computer Science, Systems Programming Division
**Degree Sought:** Doctor of Philosophy in Computer Science (Technical Documentation track)

---

## Review Board Composition

| Role | Name | Specialization |
|---|---|---|
| **Committee Chair** | Prof. Eleanor Richter | Programming Language Design & Type Systems (sample correctness) |
| **External Examiner** | Prof. Kenji Tanaka | Operating Systems & Platform Abstraction (backend chapters) |
| **Examiner** | Prof. Mariana Silva | Human–Computer Interaction & Accessibility (pedagogy, reader experience) |
| **Examiner** | Prof. David Okonkwo | Software Verification & Formal Methods (evidence tiers, claim grammar) |
| **Examiner** | Prof. Lena Voronova | Concurrent Systems & Automation (maintainability under concurrent sessions) |
| **External Examiner** | Prof. Amara Diallo | Scientific Communication & Technical Publishing (the book qua book) |

---

## I. Manuscript Abstract

> This manuscript documents `Native GUI`, a compile-time backend-polymorphic GUI
> library for Rust, as a maintained technical book. The central claim is that a
> library whose architecture is an explicit contract deserves documentation shaped
> by that contract: the book teaches the shared model first, opens the seam second,
> and treats evidence — test levels, capability matrices, screenshot manifests,
> benchmark protocols — as first-class narrative material.
>
> The manuscript comprises front matter, six parts, 35 chapters, six appendices, and
> a maintenance system (`meta/OUTLINE.md` targets and measured progress,
> `meta/STYLE.md` conventions, `meta/SOURCES.md` chapter-to-source mapping, and
> `meta/polish-log.md` revision history including a completed 20-pass cadence). It is
> plain Markdown, mdBook-compatible in layout, and versioned against the library
> snapshot it documents (`Native GUI 0.1.1`).
>
> Every chapter carries a problem statement, a Summary, verifiable Try-it exercises,
> and a Sources line. Capability claims are graded with the repository's evidence
> grammar (`L0`–`L4`, `MATRIX` cells), and partial capabilities carry explicit
> honesty callouts with backlog pointers.

---

## II. Opening Statement by the Candidate

> Members of the committee: this book makes one promise and one commitment.
>
> The promise: a reader who finishes Parts I–II can build and ship a native desktop
> application on this library without reading the source, and a reader who finishes
> Part III can contribute to a backend without guessing the contract. The commitment:
> the manuscript is honest — capability status mirrors the matrix, the backlog, and
> the code; gaps are named, not smoothed over.
>
> The book is unusual in that it is *maintained by the same sessions that change the
> code*, through a source map and a maintenance skill. My defense rests on three
> claims: (1) the structure teaches in the right order; (2) the claims are traceable
> to sources; (3) the artifact is sustainable. I will take your questions.

---

## III. Oral Examination

### Round 1 — Genre, claim, and scope

**Q1.1 (Prof. Diallo — Technical Publishing).** Is this a textbook, a reference, or
a monograph? The genre decides which failures are disqualifying.

**Assessment.** The manuscript is a *teaching-led companion*: Parts I–II teach,
Parts III–VI document a system and its culture, the appendices reference. The reading
paths page makes the genre explicit per audience, and the reference function is
delegated to `docs/reference/widget-reference.md` rather than duplicated. Strong (4/5).
*Finding BD-10:* the honesty statement appears four times (title, preface, README,
`AGENTS.md`). The board accepts the redundancy — authority statements bear
repetition — and takes no action beyond this note.

**Q1.2 (Prof. Richter — PL/Type Systems).** You claim the samples match the current
API, yet nothing compiles them. One mapping error (the GTK combo — `ComboBoxText`,
not `DropDown`) was found and fixed during the cadence. What process prevents the
next one?

**Assessment.** This is the manuscript's most serious methodological exposure.
`meta/STYLE.md` requires samples to be verified "against the source", and the polish log
records the spot-checks — but a spot-check is not a harness. *Finding BD-02 (Major):*
no automated sample verification exists. **Remediation R-6** strengthens the policy
(every non-trivial sample must name its source file or be a verified fragment) and
**deferred item B-378** files the extraction/compilation spike. Accepted with
remediation and tracked follow-up.

**Q1.3 (Prof. Diallo).** The abstract target is ≈500 pages; the measured manuscript
is ≈220. Is the claim defensible?

**Assessment.** Defensible *as stated* — the README says "first-edition target" and
prints current progress with the per-chapter gap — but the gap is real and the
committee will not pretend it away. *Finding BD-01 (Major):* Parts IV–V sit near
one-third of target depth. **Remediation R-9** files the expansion program (B-377)
with an explicit first phase; the maintenance workflow already logs each expansion
pass. Accepted with a scheduled remediation, not a waiver.

### Round 2 — Evidence and accuracy

**Q2.1 (Prof. Okonkwo — Verification).** Audit one numeric claim across the book.

**Assessment.** The bare-window figures appear in Chapter 1 (0.67 MiB / 415.4 ms /
16.84 MiB, comparison run dated 2026-09-14) and Chapter 26 (0.66–0.67 MiB /
≈16.3–16.8 MiB working set) — both traceable to `docs/benchmarks/comparison.md` and
`docs/benchmarks/benchmark-results.md`, which record host, protocol, and regeneration commands.
*Finding BD-06 (Minor):* the pairing reads as two claims; a canonical cross-note is
needed. **Remediation R-4** adds it.

**Q2.2 (Prof. Okonkwo).** Do any chapters claim capability beyond the matrix?

**Assessment.** Spot-checks passed: Cocoa is consistently labeled in development and
outside the parity gate; tree views are labeled as the indented-rows first cut; theme
application is labeled best-effort pending `B-230`. One genuine *omission* was found
instead — see BD-04 below.

**Q2.3 (Prof. Tanaka — Platform Abstraction).** You found a GTK mapping error during
polish. What else in the mapping tables deserves suspicion?

**Assessment.** The tables were re-verified against `linux_gtk.rs` traps
(`ComboBoxText`, `DrawingArea` canvases, `Entry` date pickers, `ListBox` trees) and
`windows_win32.rs` class names (`TRACKBAR_CLASSW`, `UPDOWN_CLASSW`,
`msctls_progress32`, `NativeGuiDataGrid`, `DATETIMEPICK_CLASSW`). The board notes the
verification was *manual and incident-driven* and endorses R-6/B-378 as the durable
answer.

### Round 3 — Structure and pedagogy

**Q3.1 (Prof. Silva — HCI/Pedagogy).** Do the exercises carry their weight?

**Assessment.** Exercises are commands-and-artifacts shaped ("run the walkthrough,
match scenarios to stories, write the policy sentence"), which the board considers
the right level. *Finding BD-11 (Minor):* a stable-reference rule is missing —
exercises should reference files and commands, never line numbers or transient UI
details. **Remediation R-6** adds the rule to the style guide.

**Q3.2 (Prof. Silva).** The part openers are five-line signposts; is that a
weakness?

**Assessment.** Their job is wayfinding, and each states what the part answers and
when to read it — sufficient, but two (Parts I and VI) are visibly thinner than
their neighbors. *Finding BD-07 (Minor).* **Remediation R-5** expands both.

**Q3.3 (Prof. Diallo).** Appendices break your own chapter skeleton rule. Reckless
or deliberate?

**Assessment.** Deliberate and now documented: `meta/STYLE.md` exempts appendices
from the Summary/Try-it requirements and requires a Sources line plus an optional
See-also pointer. *Finding BD-08 (Minor, accepted as designed).* Related: *BD-09
(Minor)* — figure numbering exists only where figures exist (two in Chapter 4, one
in Chapter 8). The board accepts the caption-only convention; numbering adds
maintenance cost without reader benefit at this scale.

### Round 4 — Coverage completeness

**Q4.1 (Prof. Tanaka).** Is the library's public surface fully represented?

**Assessment.** The board audited `crates/native-gui/src/lib.rs` exports against chapter coverage:
widgets, events, menus, error, app, routes, bindings, state, declarative, focus,
access, theme, artprov, async, properties, advanced — all covered. One module is
*absent from the manuscript entirely*: **`crates/native-gui-core/src/i18n.rs`** (CAP-003; locale fallback
chains, CLDR-lite plurals, portable number/date formatting, runtime locale switch,
plus the `mock_i18n` walkthrough). *Finding BD-04 (Major):* a public capability with
a shipped example that the book never mentions. **Remediation R-2** adds a
Localization section to Chapter 12, updates the source map and glossary, and logs it.

### Round 5 — Tooling and sustainability

**Q5.1 (Prof. Voronova — Automation).** The repository checks its backlog, its
example coverage, and its scripts in CI. What checks the book?

**Assessment.** Nothing does — the book's checks were manual and session-bound.
*Finding BD-05 (Major).* **Remediation R-3** lands `scripts/check_book.py`
(SUMMARY ↔ files parity, chapter skeletons, relative-link resolution, OUTLINE
referencing, `--pages` accounting, `--self-test` fixtures) and wires it into the CI
hygiene job, the contributor validation list, and the maintenance skill.

**Q5.2 (Prof. Voronova).** You claim maintenance is wired. Where does a contributor
learn that?

**Assessment.** `AGENTS.md` carries the Book convention and `.github/skills/`
carries `book-update`, but `CONTRIBUTING.md` — the page contributors actually read —
never mentions the book. *Finding BD-12 (Minor).* **Remediation R-7** adds the book
to the workflow steps, the local-validation list, and the PR checklist.

### Round 6 — Verifiability of the format claim

**Q6.1 (Prof. Richter).** The README tells readers `mdbook serve book` works. Does
it?

**Assessment.** It did not: no `book.toml` existed, so the mdBook claim was
aspirational. *Finding BD-03 (Major).* **Remediation R-1** adds `book/book.toml`
(`src = "."`, title, description), making the claim executable, and the README
sentence now matches reality.

---

## IV. Findings Matrix

| ID | Severity | Area | Finding | Evidence | Disposition |
|---|---|---|---|---|---|
| BD-01 | Major | Scope | Draft at ≈220 pp of the ≈500-page first-edition target | `meta/OUTLINE.md` totals | R-9 + B-377 (expansion program) |
| BD-02 | Major | Verification | ~150 Rust samples never compiled; drift risk | `meta/STYLE.md` sample rules | R-6 policy + B-378 (harness spike) |
| BD-03 | Major | Format claim | `mdbook serve book` claim unexecutable (no `book.toml`) | `book/README.md` | **Applied** (R-1) |
| BD-04 | Major | Coverage | `crates/native-gui-core/src/i18n.rs` + `mock_i18n` absent from the manuscript | `crates/native-gui/src/lib.rs` exports | **Applied** (R-2) |
| BD-05 | Major | Tooling | No automated book checks or CI wiring | repo checker precedent | **Applied** (R-3) |
| BD-06 | Minor | Evidence | Working-set figures read as two claims across ch. 1/26 | ch. 1, ch. 26 | **Applied** (R-4) |
| BD-07 | Minor | Pedagogy | Two part intros materially thinner than peers | Part I/VI intros | **Applied** (R-5) |
| BD-08 | Minor | Structure | Appendices exempt from chapter skeleton | `meta/STYLE.md` | Accepted as designed |
| BD-09 | Minor | Structure | Figures unnumbered except ch. 4/8 | ch. 4, ch. 8 | Accepted as designed |
| BD-10 | Minor | Prose | Honesty statement repeated four times | title/preface/README/AGENTS | Accepted (intentional authority) |
| BD-11 | Minor | Exercises | No stable-reference rule for exercises | ch. exercises | **Applied** (R-6) |
| BD-12 | Minor | Contribution | `CONTRIBUTING.md` never mentions the book | `CONTRIBUTING.md` | **Applied** (R-7) |

---

## V. Board Verdict

**Pass with revisions.** The manuscript demonstrates the three qualities the board
examines: pedagogical order, claim traceability, and maintainable construction. The
five Major findings are remediated in-session (R-1, R-2, R-3, R-4, R-6) or converted
into scheduled, tracked work with explicit first phases (R-9: B-377 expansion;
R-6/B-378: sample harness). The board specifically commends the honesty posture —
partial capabilities are labeled with trackers, and the abstract's page target is
reported with measured progress rather than aspiration.

The applied remediation record and verification evidence are in
`book/meta/defense-remediation-2026-09-14.md`.

*— The Review Board, September 14, 2026*
