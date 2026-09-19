# Architecture

This section is the home for `native-gui-rs` architecture documentation: the deep
reference, the decision records, and the pointers to every other place in the repository
where architecture is described. The [Documentation Map](../README.md) remains the index
for the docs set as a whole.

If you are here for the big picture, start with
[`overview.md`](overview.md) — one model, four lanes, one seam, with the module map,
lifecycle, event ordering, and build topology drawn out.

## Where to read what

```mermaid
flowchart TB
    HUB["Architecture documentation"]
    HUB --> SHORT["README section - canonical layered view, 5 min"]
    HUB --> DEEP["overview.md - the deep reference"]
    HUB --> BOOK["book Chapter 4 - narrative version with a traced click"]
    HUB --> LANES["backend-development.md - per-lane internals for contributors"]
    HUB --> DEC["Decision records - ADR-001 onwards, indexed below"]
    HUB --> PROOF["testing-matrix.md and the claim-evidence ledger - what is proven"]
    LANES --> SKILLS["Repo skills - add-widget, test-matrix, cocoa-backend"]
```

*Figure 1 — Which architecture surface answers which question. The README version is
canonical; the overview reproduces it and extends it; the book narrates it.*

## Reading paths

- **Adopting the library** — [`README.md` § Architecture](../../README.md) for the
  five-minute view, then [`overview.md`](overview.md) sections 1–3 for what your code
  depends on (and never touches), then [`docs/tutorial.md`](../tutorial.md) to build
  something.
- **Contributing a widget or a backend** — [`overview.md`](overview.md) sections 2–4,
  then [`docs/backend-development.md`](../backend-development.md) for the lane you are
  in, then the [`add-widget`](../../.github/skills/add-widget/SKILL.md) skill for the
  exact porting checklist (Mock first, then parity).
- **Reviewing or auditing** — [`overview.md`](overview.md) in full, especially section 8
  (where each guarantee is proven), then the
  [claim-to-evidence ledger](../claim-evidence-ledger.md) and
  [`docs/testing-matrix.md`](../testing-matrix.md) for the evidence behind any claim.
- **Understanding a past decision** — the ADR index below; each record carries its
  context, options, decision, and revisit triggers.

## Architecture documents across the repository

| Document | Covers |
|---|---|
| [`overview.md`](overview.md) | The deep reference: layers, module rules, the seam, guards, lifecycle, concurrency, build topology, evidence map |
| [`ADR-001-widgetspec-typing.md`](ADR-001-widgetspec-typing.md) | Decision record: flat `WidgetSpec` vs per-kind typed specs (accepted; refactor deferred to v2) |
| [`docs/backend-development.md`](../backend-development.md) | Implementing or extending a lane: seam contract, per-backend internals, unsafe FFI rules, verification lanes |
| [`docs/canvas-api-rfc.md`](../canvas-api-rfc.md) | The retained 2D drawing API (DRAW-002 / B-120) |
| [`docs/spikes/advanced-control-architecture-rfc.md`](../spikes/advanced-control-architecture-rfc.md) | Advanced-control lifecycle and cross-platform contracts (ADV-002) |
| [`docs/wysiwyg-editor-design.md`](../wysiwyg-editor-design.md) | The visual designer built on the library: document model, hit-testing, inspector |
| [`docs/macos.md`](../macos.md) | The Cocoa lane: requirements, design, test plan, runbook, and bounty in one document |
| [`docs/mobile-platform-five-year-plan.md`](../mobile-platform-five-year-plan.md) | The planned v2+ Android/iOS host architecture (separate lifecycle contract; not in the desktop matrix) |
| [`docs/widget-expansion-roadmap.md`](../widget-expansion-roadmap.md) | The doc-first design process for new widget kinds and cross-backend parity gates |
| [`docs/testing-matrix.md`](../testing-matrix.md) | The live platform/test matrix and capture workflow |
| [`book/part-1-foundations/ch-04-architecture.md`](../../book/part-1-foundations/ch-04-architecture.md) | The architecture chapter of *The Native Contract* (narrative form) |

## Decision records (ADR)

Architecture decisions with lasting consequences are recorded as numbered ADRs in this
folder. The index below is the registry of record:

| ADR | Decision | Status | Date |
|---|---|---|---|
| [ADR-001](ADR-001-widgetspec-typing.md) | Flat `WidgetSpec` storage with runtime guards; per-kind typed specs deferred to the v2 breaking-change window, with the guard table and guard-matrix test adopted now (DEFENSE-006, B-331/B-380/B-381) | Accepted | 2026-09-14 |

**Adding one:**

1. Number sequentially: the file is `ADR-NNN-kebab-case-title.md` in this folder
   (`docs/architecture/`), and the index row above is updated in the same change.
2. Reference the trigger — the backlog row, review finding, or RFC that forced the
   decision — and record the options that were considered, not just the winner.
3. Keep the status vocabulary exact: `Proposed`, `Accepted`, `Rejected`,
   `Superseded by ADR-NNN`, or `Amended by ADR-NNN`. A superseded record stays in place
   with its status updated; records are never deleted or renumbered.
4. Check the record against the evidence discipline the rest of the repository uses:
   measured facts with dates, and no claim the code or backlog does not support.

Template:

```markdown
# ADR-NNN: Title

- **Status:** Proposed | Accepted | Rejected | Superseded by ADR-NNN
- **Date:** YYYY-MM-DD
- **Finding / trigger:** the review finding or backlog row that forced this
- **Deciders:** who decided

## Context
## Options considered
## Decision
## Consequences
## Revisit triggers
## References
```

## Maintenance

- **This hub lists every architecture document.** When a document is added, renamed, or
  retired, update the table above in the same change — and the
  [Documentation Map](../README.md) index that mirrors it.
- **The ADR index is the registry.** A record without an index row does not exist for
  reviewers; fix the index first.
- **Figures stay verified.** The diagrams in [`overview.md`](overview.md) are checked
  against `src/` at the revision that adds them; when code changes the mapped behavior,
  the figure changes in the same session (`book/meta/SOURCES.md` lists the overview as a
  co-source of the maintenance index for book Chapter 4).
- **Claims stay honest.** Status language here mirrors
  [`docs/testing-matrix.md`](../testing-matrix.md) and the
  [claim-to-evidence ledger](../claim-evidence-ledger.md); never record a capability
  that the matrix does not show.
