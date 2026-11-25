# Critical Analysis of the Native GUI v1.0 PRD (Defense Review)

> [!NOTE]
> **Synthetic AI Adversarial Review Notice:** All "Doctoral Dissertations", "PhD Defenses", "Examination Boards", "Academic Bodies", and named "Professors" in this document are **fictional, synthetic evaluation personas created via AI system prompts**. They do not represent real human beings, accredited academic institutions, or genuine doctoral degree proceedings. This simulation is an internal AI engineering evaluation methodology (formalized in `.agents/skills/technical-review/SKILL.md`) designed to conduct rigorous, multi-perspective adversarial code audits and derive actionable backlog items.

A thesis-defense style review of `prd.md` (version 1.1, as amended through 2026-09-07). Every finding is reproducible from a cited location and paired with a remediation. Severity scale: Critical (factual error or internal contradiction that would mislead implementation), Major (planning or measurement gap that could cause wrong decisions), Minor (clarity or verifiability issue).

## Method

- Claims in `prd.md` were cross-checked against the codebase (`src/widgets.rs`, `src/ui.rs`, `src/events.rs`, `Cargo.toml`), the docs set (`docs/roadmaps/product-improvements-roadmap.md`, `docs/design/wysiwyg-editor-design.md`, `docs/prds/prd-file-manager.md`, `docs/quality/testing-matrix.md`), and the plan set (`docs/archive/infrastructure-testing-matrix-1.md`).
- Each finding must have a citation, a severity, and a remediation that changes the document or the plan.
- The review was rerun after remediation; the applied fixes are recorded in the remediation table.

## Findings

| ID | Severity | Area | Finding |
|---|---|---|---|
| F-01 | Critical | Structural integrity | Section 9.1 heading is corrupted and scope references are stale |
| F-02 | Critical | Factual accuracy | PRD claims `WidgetSpec` "serializes with serde"; the code has no serde derives |
| F-03 | Critical | Estimates | Phase durations sum to 32 weeks but 9.1 states 30; Phase 3 under-scoped |
| F-04 | Major | Internal contradiction | "No per-backend public APIs" non-goal conflicts with `VulkanCanvasHandle` and `backend()` |
| F-05 | Major | Metrics | "Parity coverage 90%", "five minutes", and "three production apps" are undefined or untracked |
| F-06 | Major | Testability | Several acceptance criteria are not observable or not CI-checkable |
| F-07 | Major | Missing requirements | No definition of done, semver policy, performance budgets, localization scope, or accessibility conformance standard |
| F-08 | Major | Planning | No story-level priority/status; three parallel epics against a one-person team; dependency chains unstated |
| F-09 | Major | Governance | PRD stayed "Version 1.0" through five content revisions; no date, reviewer, or review pointer |
| F-10 | Minor | Thresholds | "10 examples", "15 widget snapshots", "200 history entries" lack derivation |
| F-11 | Minor | Verifiability | Narrative line-count claim and static metric snapshots |

### F-01 Corrupted section heading and stale scope references (Critical)

`prd.md` section 9.1 currently reads `### 9.1 Project 8 weeks for the full v1.0 scope (roadmap M1–M16`, a malformed heading, while section 1.2 still cites the roadmap as `(M1–M15)` although M16 is in scope. A corrupted heading and a stale scope range in the same revision history indicate uncontrolled concurrent edits without a re-read pass.

### F-02 False serde claim (Critical)

Section 4 states `WidgetSpec` "serializes with serde" and GH-001 requires "Widget metadata serializes and deserializes with serde without panics". `src/widgets.rs` derives only `Debug, Clone, PartialEq, Eq` on `WidgetSpec`; there is no serde support. JSON round-trip is M8/M9 work, not shipped behavior. As written, the PRD would send an implementer to build against a nonexistent capability.

### F-03 Estimate arithmetic and Phase 3 under-scoping (Critical)

Phase durations are 8 (Phase 1) + 8 (Phase 2) + 10 (Phase 3) + 6 (Phase 4) = 32 weeks, but 9.1 states "about 30 weeks". Independently, `docs/design/wysiwyg-editor-design.md` sequences M16 alone at about 10 weeks, yet Phase 3 bundles M8 + M9 + M10 + M16 into 10 weeks. Phase 3 is under-estimated by roughly its largest milestone.

### F-04 Non-goal contradicts shipped API surface (Major)

Section 2.3 forbids "per-backend public APIs", but `Ui::vulkan_canvas_handle` returns `VulkanCanvasHandle::{Win32, Wayland, X11, Mock}` — a backend-specific type — and `Ui::backend()`/`backend_mut()` expose the backend object itself. The rule needs a stated, reviewed exception for typed native-handle wrappers, or the non-goal is false.

### F-05 Undefined or untracked metrics (Major)

- "Parity coverage of at least 90%" (7.3) is never defined: no formula, no matrix reference.
- "First native window under five minutes" (7.1) has no measurement protocol.
- "Three production applications" (7.2) has no tracking artifact.
- "Quarter-over-quarter growth" has no baseline, so it cannot be evaluated.

### F-06 Untestable acceptance criteria (Major)

- GH-017: "No panic escapes across an FFI boundary" is asserted, not tested; nothing in the plan enforces it.
- GH-006: "consistent across native backends" has no observable definition.
- GH-013: "consistently across supported widgets" leaves the widget set unspecified.
- GH-019: drag-and-drop must "work" with no observable criterion.

### F-07 Missing requirements (Major)

No release criteria or definition of done for 1.0; no semver/deprecation policy; no performance budgets in 8.3 ("allocation-free where feasible" is not a budget); localization has no scope (locales, formatting source); accessibility has no conformance standard; rustdoc/doctest coverage is not required.

### F-08 Planning gaps (Major)

- No story map: section 10 does not distinguish shipped stories (GH-001–GH-011 are largely shipped) from planned ones, so "P0 closed before 1.0" cannot be tracked.
- v1.0 carries three large parallel epics — the macOS backend (M1), the WYSIWYG editor (M16), and the file-manager example (GH-020–GH-034) — against "one Rust engineer plus a part-time reviewer" (9.2). Capacity and sequencing risk is unaddressed.
- Dependency chains are unstated: GH-035 (editor) depends on GH-012 and M9 (JSON round-trip); M13 drag-and-drop serves both the editor and the file manager; M10 snapshots depend on the M16.1 canvas.

### F-09 Governance gaps (Major)

The PRD remained "Version 1.0" through five substantive revisions (macOS reframing, GH-035, M16, estimate changes); it has no date, no reviewer, and no pointer to this review. The GH numbering split (GH-020–GH-034 in `docs/prds/prd-file-manager.md`, GH-035 in `prd.md`) is only protected by a prose note, which is fragile under concurrent authoring.

### F-10 Underived thresholds (Minor)

"At least 10 examples" (GH-005), "at least 15 widgets" (M10, GH-018), and "200 history entries" (editor design) are arbitrary; none cites coverage math.

### F-11 Verifiability issues (Minor)

The narrative claims "roughly fifty lines of code" with no linked example, and metrics snapshot "62 examples" and "37 library tests" as static numbers that will rot as the codebase grows.

## Remediation plan

| ID | Fixes | Action | Status |
|---|---|---|---|
| R-01 | F-01 | Restore the 9.1 heading; correct the M1–M15 reference to M1–M16 | Applied (this revision) |
| R-02 | F-02 | Remove the false serde claim; state the actual M8/M9 plan and the M16.1 serde derives on metadata enums | Applied |
| R-03 | F-03 | Recompute: Phase 3 to about 12 weeks; total to about 34 weeks; update the design doc buffer line | Applied |
| R-04 | F-04 | Amend 2.3 with an explicit exception for typed native-handle wrappers such as `VulkanCanvasHandle` | Applied |
| R-05 | F-05 | Define parity coverage via `docs/quality/testing-matrix.md` cells; add measurement protocols; introduce `ADOPTERS.md` as the tracking artifact | Applied |
| R-06 | F-06 | Rewrite GH-006, GH-013, GH-017, GH-019 criteria to be observable and CI-checkable | Applied |
| R-07 | F-07 | Add 7.4 release criteria; add performance budgets to 8.3; scope localization; reference the accessibility checklist in `docs/quality/test-plan.md` | Applied |
| R-08 | F-08 | Add the story map to section 10; record capacity and dependency notes in the roadmap and backlog | Applied; capacity decision recorded in `prd.md` 9.2 |
| R-09 | F-09 | Bump PRD to version 1.1 with date and review pointer | Applied |
| R-10 | F-10 | Tie GH-005's example count to tier coverage and derive the remaining thresholds in their owning docs | Applied (2026-09-07) |
| R-11 | F-11 | Soften the narrative claim; convert static metric snapshots to ratios | Applied |

### Follow-ups resolved in this revision

- Threshold derivations: 10 examples (`docs/platforms/macos.md`), 15 snapshot widgets (`docs/roadmaps/product-improvements-roadmap.md`), 200 history entries (`docs/design/wysiwyg-editor-design.md` 4.5).
- Capacity decision: `prd.md` 9.2 now sequences the primary engineer's epics — the macOS backend first, then the WYSIWYG editor — while the already-active file-manager workstreams continue in parallel via contributors; shared library gaps (canvas and drag-and-drop events) are designed once and consumed by both.
- `ADOPTERS.md` created and added to `docs/quality/release-checklist.md`.
- Backlog ID hygiene: duplicated `B-xxx` IDs renumbered (mapping in `docs/backlog.md` B-030); cross-references updated in `docs/archive/file-manager-sprint-1.md` and `docs/design/wysiwyg-editor-design.md`.

## Verification protocol

Rerun these checks after every PRD revision:

1. Scope ranges: no stale `M1–M15` references while M16 is in scope.
2. Capability claims: every "serializes", "supports", or "works" claim verified against `src/`.
3. Arithmetic: phase durations sum to the section 9.1 total.
4. Testability: every acceptance criterion maps to an automated check or a named L4 checklist item.
5. Traceability: the story map covers every GH ID in this document; IDs in other docs do not collide.
6. Metrics: every metric has a definition, a baseline, and a tracking artifact.
