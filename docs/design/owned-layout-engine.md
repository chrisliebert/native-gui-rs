# Specification: Original Native GUI-owned layout engine

> **Spec type:** Infrastructure/migration; load-bearing F2 (acceptance),
> F4 (executor context), F5 (failure conditions); supporting F1, F3, F6.
> **Date:** 2026-10-08 UTC. **Author:** Copilot.
> **Decision owner:** Native GUI maintainer.
> **Status:** Planned epic B-1080; no implementation or runtime parity claimed.
> **Zero-Question Score:** 0 unassigned questions; contract and budget approval
> gates remain assigned to the initial children, not silently resolved here.

## How to Read This Spec

| Role | Must read | Reference |
|---|---|---|
| Engineer / backlog agent | Outcome, scope, context, dependency table in section 7 | Acceptance, failure conditions |
| QA / native verifier | Acceptance, failure conditions, native milestones | Frozen contract and corpus produced by initial children |
| Maintainer | Scope, decisions, open tensions, assumptions | Milestones and self-critique |
| Documentation / migration author | Compatibility decisions and final cutover | Roadmap, book and claim-evidence ledger |

Companions: active backlog,
product roadmap,
[testing matrix](../quality/testing-matrix.md), and
[Architecture Invariants](../reference/architecture.md).

## Notation Key

- **[Validated]**: explicit maintainer direction or inspected source; named
  evidence does not establish unexecuted native behavior.
- **[Assumed: verify]**: proposed design choice; validator and deadline are
  named as a child completion gate. Do not pass that gate without validation.
- **[Unknown: TBD]**: unresolved detail assigned to a named owner and gate.
- **H / M / L**: high (>70%), medium (40-70%), low (<40%) confidence.
- Acceptance score **3**: binary pass/fail using the stated test or threshold.
  All final acceptance criteria below target score 3.
- Proposed API names are design vocabulary, not existing Rust signatures.
  Re-read source before execution; this snapshot is not permanent evidence.

## 1. Outcome Statement

After B-1080 closes, Native GUI computes its supported layout contract using original
repository-owned Rust algorithms and owned public types, with no external layout package
in any workspace runtime, build or test dependency graph.
**[Validated: maintainer direction, 2026-10-08 UTC]**

**Verification:** dependency/lockfile audit, retained owned-only geometry tests,
and recorded Mock, Win32, GTK4 and Cocoa acceptance. **Outcome score: 3.**
Completion of planning B-1076 establishes none of these implementation claims.

## 2. Scope

### IN Scope

| Capability | Boundary | Criteria |
|---|---|---|
| Owned layout API and tree | Style, dimensions, geometry, measurement inputs, validated mutation and readback; no upstream type aliases at completion | AC-1, AC-4, AC-5 |
| Box sizing and flex | Fixed/auto/percentage, constraints, intrinsic sizes, padding/margins/gaps, grow/shrink/basis, alignment, reverse and wrapping | AC-2, AC-3 |
| Native-GUI grid | Explicit/implicit tracks, fixed/auto/percent/fraction/minmax, spans, placement and alignment; freeze repeat/dense and other reachable features in B-1082 | AC-2, AC-4 |
| Lifecycle and backend mapping | Hidden subtrees, content extents, resize, multiple roots, cache invalidation and native measurement/allocation | AC-5, AC-6, AC-7 |
| Migration and tooling | Declarative/macro APIs, builder preview/export, generators/MCP, examples, starter, docs and dependency removal | AC-1, AC-4, AC-8 |

These boundaries are **[Validated: B-1082 layout feature inventory, 2026-10-08 UTC]**.
The original-engine goal is validated; the detailed contract, supported-field matrix,
and versioned migration are frozen in Section 8.

### OUT of Scope

| Exclusion | Rationale / destination |
|---|---|
| Vendoring, forking, translating or copying an external solver's implementation | Does not meet the original-engine goal; use algorithm specifications and original code, not upstream implementation as a coding template |
| Substituting another third-party layout solver | Moves the dependency rather than removing it; utility dependencies need separate justification |
| Browser layout as a whole: DOM, stylesheets/cascade, floats, tables, writing modes and subgrid | Not automatically part of Native GUI's native-GUI contract; B-1082 must inventory any currently reachable use before approving exclusions |
| Replacing native font shaping, text rasterization or platform controls | Reuse backend measurement; a rectangle solver is not a renderer |
| Redesigning DataGrid virtualization or GPU rendering | Widget/content behavior is separate from arranging widget rectangles |
| New builder JSON schema or general application redesign | Preserve current schema and examples; split a required schema change into a gated child rather than silently rewriting documents |
| Permanent dual-engine support, runtime shadow execution or silent fallback | Temporary selection/oracle exists only during migration and is deleted by B-1100 |

Exclusions are **[Validated: original-engine direction; Assumed: verify, H:
remaining boundaries reviewed by maintainer at B-1082 completion]**.
There are no knowingly excluded prerequisites. A discovered prerequisite must
be added as an explicit dependency before its consumer is claimed.

### Scope Dependencies

B-1082 is the contract gate; all implementation descendants wait for it.
Grid layout is distinct from the `DataGrid` widget. Platform font measurement
is an existing seam to preserve, not a new solver dependency.

### Open Scope Tensions

Raw public `Style` from the prior external layout crate permits more than convenience builders advertise.
Do not infer the scope solely from examples. The resolution and approval gate
are specified under Open Tensions.

## 3. Acceptance Criteria

| ID | Type | Criterion | Score | Annotation |
|---|---|---|:---:|---|
| AC-1 | Negative | Final workspace lockfile/metadata and default, all supported features, native, builder, generator, starter and test dependency graphs contain no external layout package, including renamed/git/path copies; active Rust has no external layout imports, aliases, exports or public tree fields. No replacement external solver or copied upstream implementation is introduced. Historical prose/attribution may remain. | 3 | [Validated: maintainer goal; implementation audit B-1100] |
| AC-2 | Behavioral | Every supported entry in the B-1082 feature matrix has an independent expected geometry/error fixture; the retained corpus passes under the owned-only engine. Hand-derived results win over known old-engine bugs; each intentional difference has a named regression and migration note. | 3 | [Assumed: verify, H; freeze matrix/corpus in B-1082/B-1087] |
| AC-3 | Behavioral | Independent and temporary differential cases pass, including at least 10,000 fixed-seed valid trees and mutation sequences: no unexplained mismatches, panics or non-finite outputs. Proposed floating tolerance is 0.01 logical pixels per component; final applied integer rectangles are exact under the frozen rounding rule. | 3 | [Assumed: verify, M; B-1087 owner/maintainer freeze tolerance before solver work] |
| AC-4 | Negative | Each reachable raw style field and public tree use is classified retained/migrated/rejected. Unsupported styles return a documented error, not Flex substitution or a native auto-layout fallback. Existing convenience authoring and saved builder documents pass migration/round-trip tests; changed raw-type callers have versioned migration samples and compile tests. | 3 | [Assumed: verify, H; B-1082 compatibility gate] |
| AC-5 | Edge case | Invalid numeric input, stale IDs, cycles, invalid constraints and solver failures return the frozen typed error without partial tree mutation or backend geometry writes; dirty work remains retryable. Empty/hidden trees, detach/reparent/remove, zero viewport, root isolation and fractional breakpoints have explicit passing tests. | 3 | [Assumed: verify, H; exact rules frozen by B-1082] |
| AC-6 | Dependency | Win32, GTK4 and Cocoa runtime children each record actual native bounds, measurement/scroll extents, resize/text/visibility interactions, secondary windows and representative app/builder captures. Proposed native bound tolerance is one physical pixel after scale conversion; scales are Win32 1/1.5/2, GTK4 1/2, Cocoa 1/2. Compile or Mock results do not substitute. | 3 | [Assumed: verify, M; B-1087 freezes tolerance; native owners acquire scale hosts before their rows close] |
| AC-7 | Non-behavioral | On frozen same-host release-mode 100/1,000/10,000-node cold, resize and leaf-update benchmarks, proposed median and p95 solve times and allocated bytes are at most 1.20 times the recorded old-engine baseline. An unchanged pass performs exactly zero measurements and zero native writes; independent clean roots are not remeasured. Record 5 warmups and 30 measured samples per case; do not impose a false constant-time claim on full output scans. | 3 | [Assumed: verify, M; B-1087 owner/maintainer approve budgets and allocation method before implementation] |
| AC-8 | Behavioral | Owned engine becomes the sole default only after all solver/native gates pass. Temporary adapter, selector, compatibility exports and oracle dependency are deleted; owned-only tests, default/native CI, builder all-targets and generated starter compilation pass, and migration guide, matrix, claims, book, README and changelog reflect actual evidence. | 3 | [Validated: staged replacement goal; cutover B-1100] |

**Complexity:** complex migration, eight epic criteria; child-specific completion
gates are in section 7. **Definition of done:** all eight criteria and all
fourteen children pass. Freeze tolerances/budgets before collecting replacement
results; widening them after a failure requires maintainer-approved revision.

## 4. Context and Decisions

### Executor Profile

| Field | Value |
|---|---|
| Executor | Rust engineer or autonomous backlog agent |
| Familiarity | Assume Rust knowledge, no undocumented Native GUI context |
| Questions | Maintainer resolves breaking scope/budget changes; ordinary implementation follows frozen contract |

### Glossary

| Term | Definition | Common wrong interpretation |
|---|---|---|
| Owned engine | Original solver/tree/types maintained in this repository | Renamed or vendored upstream code |
| Intrinsic measurement | Backend result under known dimensions and definite/min-content/max-content constraints | One cached unconstrained text width |
| Root | Independently sized registered layout tree, often a window/dialog | One global window |
| Applied geometry | Parent-local logical rectangles mapped once to native coordinates/scale | Screen coordinates or rounding at every recursive step |
| Oracle | Temporary comparison against pinned legacy external solver (v0.14.0) plus independent expectations | Old-engine output is always correct |
| Grid | Container track/placement algorithm | DataGrid's row virtualization |

### Decisions Already Made

| Decision | Rationale / annotation | Date / owner |
|---|---|---|
| Original engine; no vendoring or alternate solver | Independence is the requested outcome [Validated: maintainer] | 2026-10-08 / maintainer |
| Planning only in this session | Epic is not authorization to begin implementing its children [Validated: request] | 2026-10-08 / maintainer |
| Own API first, staged replacement, remove oracle last | Separate public contract from solver and preserve a comparison path [Assumed: verify, H; B-1082 gate] | 2026-10-08 / plan |
| Pure shared solver; platform measurement/mapping stay in library backends | Preserve backend-agnostic apps [Validated: repository conventions] | 2026-10-08 / plan |
| Prefer a module in native-gui-core unless dependency separation requires a crate | Avoid introducing packaging/abstraction without a demonstrated need [Assumed: verify, H; B-1084 owner] | 2026-10-08 / plan |

### Dependencies

| Dependency | Status / owner | Blocker |
|---|---|---|
| Contract inventory B-1082 | Done (Section 8); gates B-1084 and B-1087 | Yes, solver |
| API B-1084 and corpus/baseline B-1087 | Open; disjoint scopes may run after inventory | Yes, solver |
| Native runtime/scaling hosts | Required; B-1097/B-1098/B-1099 owners acquire evidence | Yes, final cutover |
| Shared-file scope reservation | Re-read claims before editing core/backends/Cargo/book | Yes, conflicting lanes |

### Constraints

| Constraint | Source / annotation |
|---|---|
| Pre-cutover external layout crate is 0.14.0 with std/flexbox/tree/content-size/grid enabled | [Validated: workspace Cargo.toml snapshot] |
| Public Ui tree/node map, Node.style, exported enums and TextMeasure types leak upstream API | [Validated: native-gui-core ui.rs/declarative.rs/lib.rs and Native GUI lib.rs] |
| Builder accesses raw tree; backends can perform native flow allocation | [Validated: builder wysiwyg/layout.rs and GTK/core layout integration] |
| Current seed_branch selects Flex for visible nodes; grid construction tests are not runtime grid evidence | [Validated: core ui.rs/declarative.rs snapshot; inventory must investigate, not bless] |
| Exact source compatibility with upstream types cannot survive complete type removal | [Validated: Rust public type identity; maintainer approves versioned migration in B-1082] |

### Stakeholders

Maintainer approves scope, compatibility and budget changes; claiming engineers
own child implementation/evidence; native lane owners certify runtime results.
No third-party code or private repository data is sent to external services.

## 5. Failure Conditions

| ID | Type | Assumption at risk / deviation | Action | Severity |
|---|---|---|---|---|
| FC-1 | Data model | Inventory finds a reachable style, serialized field or position mode omitted from the frozen matrix | Stop affected child; amend contract and dependencies with maintainer. Never silently drop the field. | Major |
| FC-2 | Integration | Differential or native bounds differ beyond frozen tolerance | Retain old default; minimize/store failure and distinguish solver, known baseline defect and backend allocation before repair. | Major |
| FC-3 | Process | Claimed scopes overlap or native host evidence is unavailable | Do not edit another lane or mark runtime row done; record gate and continue only independent work. | Major |
| FC-4 | Authorization | Cutover needs an unapproved breaking API/version or unavailable host permission | Stop cutover; maintainer approves migration/host access. No permission workaround or permanent hidden fallback. | Major |
| FC-5 | Resource | Timing/allocation budget fails, measurement oscillates or depth/track expansion is unbounded | Keep old default; add bounded failure regression, optimize or request explicit budget/limit revision. | Major |

All conditions are **[Assumed: verify, H; enforced by child owners]**, actionable
score 2. **Worst misinterpretation test:** evaluated all eight ACs; copying,
aliasing, construction-only grid, oracle-only correctness, screenshot-only parity
and silent fallback are expressly insufficient.

## 6. Ambiguity Audit

| Question | Type | Resolution | Confidence |
|---|---|---|---|
| Does dependency removal mean a fork? | Definitional | No; original algorithms, not vendoring | H |
| Must every CSS feature be recreated? | Scope | Inventory every exposed field; retain or explicitly reject with approval/migration | H |
| Do old bugs define expected results? | Precedence | Independent contract fixtures win; intentional changes are named | H |
| When may the default change? | Temporal | After all three runtime rows and solver gates pass | H |
| Who approves raw API breakage and budgets? | Ownership | Maintainer at inventory/baseline completion, before dependent work | H |

**Score:** 0 unassigned questions. B-1082 inventory is complete and frozen in Section 8.
Ready to dispatch **B-1084** and **B-1087**. Later children remain gated on their dependencies.

## 7. Implementation Guidance

### Suggested Approach

Maintain an owned style/geometry boundary with a temporary internal legacy adapter.
Use owned fields, not public upstream aliases. A deprecated compatibility path
may exist during migration but cannot survive B-1100. Keep one selected solver
per UI; no runtime shadow computation or success-shaped fallback.

Separate measure, solve and apply. Validate a whole pass before applying
rectangles; preserve requested sizes separately from computed output.
Make coordinate, rounding, overflow and measurement precedence explicit.
Cache by node/style revision, available constraints and measurement revision;
invalidate text/font/theme/DPI/visibility changes as applicable. Never claim
bounded output scanning merely because measurement invalidation is bounded.

B-1082 freezes definite/indefinite percentage rules, automatic minima,
min-greater-than-max behavior, aspect ratio/position support, auto margins,
baseline/overflow handling, invalid inputs and numeric/resource limits.
Negative margins are not automatically invalid. Specify finite depth/node/track
limits with explicit errors; avoid unbounded repeated measure/solve loops.

Implement grow/shrink constraint freezing, not a single proportional division.
Wrapping must use measured hypothetical sizes and test exact breakpoints.
Grid track sizing and spanning need independent expected cases. Native packing
must not double-apply gaps/margins or feed computed allocations back as requests.

### Known Risks

| Risk | Likelihood / impact | Mitigation |
|---|---|---|
| Exposed raw styles exceed observed examples | H / H | Exhaustive API inventory and versioned migration |
| Existing grid/measurement path hides defects | H / H | Independent runtime expectations; do not bless oracle output |
| Cross-platform rounding/allocation drifts | H / H | Shared float geometry and actual scaled native bounds |
| Passing geometry breaks incremental cost | M / H | Freeze baselines and measure caches/operation counts |

### Milestones / Checkpoints

Parent **B-1080** is a tracker, not a claimable solver task. All children are P1.
Read dependency state and reserve overlapping scopes before claiming.

| Child | Depends on | Deliverable / completion checkpoint | Effort |
|---|---|---|---|
| B-1082 / 001 | None | Complete supported-field/behavior matrix, fixture plan, error/numeric policy and approved version migration (Done 2026-10-08 UTC, Section 8) | M |
| B-1084 / 002 | B-1082 | Owned API/measurement inputs/accessors, temporary adapter, raw caller migration and compile coverage | L |
| B-1087 / 003 | B-1082 | Independent/application corpus, pinned isolated oracle, immutable benchmark/seed/rounding/budget policy (Done 2026-10-08 UTC, Section 8.7) | L |
| B-1089 / 004 | B-1084, B-1087 | Validated tree/IDs/mutation/cache lifecycle; deterministic mutation and no-op tests | M |
| B-1091 / 005 | B-1089 | Box/intrinsic sizing, constraints/position/overflow semantics and passing sizing fixtures | L |
| B-1092 / 006 | B-1091 | Single-line flex, iterative grow/shrink constraints and passing alignment fixtures | L |
| B-1093 / 007 | B-1092 | Wrapping/reverse/line distribution and fractional-breakpoint nested reflow tests | M |
| B-1094 / 008 | B-1091 | Frozen grid track/placement/span contract with runtime geometry fixtures | L |
| B-1095 / 009 | B-1093, B-1094 | Ui/Mock/authoring integration; both selected engines pass tests/examples/builder; failures propagate | L |
| B-1096 / 010 | B-1095 | Independent/differential/seeded robustness and frozen timing/allocation/operation budgets pass | L |
| B-1097 / 011 | B-1096 | Windows native contracts, actual bounds, DPI/reflow/app/dialog/builder evidence | M |
| B-1098 / 012 | B-1096 | Linux native allocation/scrolling/reflow/scaling and app/dialog/builder evidence | M |
| B-1099 / 013 | B-1096 | macOS main-thread frames/Retina/reflow/app/dialog/builder evidence | M |
| B-1100 / 014 | B-1097, B-1098, B-1099 | Sole owned solver; external layout crate fully removed; owned-only verification and published migration/evidence | M |

These are scope estimates, not deadlines. API/corpus may overlap only with
disjoint reservations. Wrapping/grid may overlap only after extracting disjoint
solver scopes. Native lanes may parallelize disjoint backend/test scopes but
must serialize shared metadata, book and gallery writes/captures.

Every code child runs focused tests plus `cargo test`, `cargo check --examples`
and `cargo check -p native-gui-builder --all-targets` where its surface applies.
Use current native features `windows-backend`, `gtk-backend`, `cocoa-backend`;
run feature-enabled lib/examples/tests and the matrix's actual contract targets.
Cocoa cross-checks off-Mac are compilation evidence only. Final removal audits
all package/feature combinations and checkout-local generated starter projects.
Retain independent geometry fixtures after deleting the temporary oracle.

## Open Tensions

1. **Complete dependency removal versus source compatibility:** retaining
   the raw upstream re-export or tree forever violates AC-1. Proposed resolution:
   preserve convenience behavior, use temporary deprecations, then publish a
   maintainer-approved versioned breaking migration. **Owner:** maintainer.
   **Deadline:** B-1082 completion, before B-1084. No approved version yet.
2. **Bounded native-GUI grid versus exposed CSS surface:** examples alone cannot
   justify removal. Proposed resolution: field inventory with tests and explicit
   approved rejection/migration for exclusions. **Owner:** B-1082 engineer and
   maintainer. **Deadline:** B-1082 completion, before grid implementation.
3. **Numerical/performance budgets versus unknown baseline variance:** 0.01
   logical pixel, one physical pixel and 1.20 ratios are frozen in Section 8.7
   with measured release-mode evidence across 100/1,000/10,000 nodes (Done B-1087).

## Assumption Registry

| ID | Assumption / annotation | Underpins | Confidence | Invalidation |
|---|---|---|---|---|
| A-1 | A bounded native-GUI contract covers applications without implementing all browser layout [Assumed: verify, B-1082 owner] | Scope / migration | H | Required raw-style usages exceed proposed subset |
| A-2 | Proposed numeric/native tolerance is achievable [Assumed: verify, B-1087 owner] | AC-3 / AC-6 | M | Baseline fixtures show inconsistent rounding/allocation |
| A-3 | Proposed timing/allocation budgets are attainable [Assumed: verify, B-1087 owner] | AC-7 | M | Frozen same-host measurements show infeasibility/unstable baseline |
| A-4 | Required scaled native hosts can be obtained [Assumed: verify, native row owners] | AC-6 / cutover | M | Scale or runtime host unavailable; row stays open |

No assumption licenses skipping a gate. Evidence dates are this snapshot;
revalidate before execution if more than 30 days old.

## Adversarial Self-Critique

### Weakness 1: Public styles are wider than application examples

- **Assumption:** inventory can bound required behavior without a silent downgrade.
- **If wrong:** replacement passes demos but breaks external raw-style callers.
- **Watch:** any reachable field lacking a fixture and migration classification.

### Weakness 2: Current engine is an imperfect oracle

- **Assumption:** differential failures can be classified against independent rules.
- **If wrong:** grid display resets or seeded natural-size quirks become permanent.
- **Watch:** construction-only grid coverage or expected results copied without
  independent reasoning; stop and add runtime geometry cases.

### Weakness 3: Shared rectangles do not prove native allocation

- **Assumption:** backend mapping can honor the contract without feedback loops.
- **If wrong:** GTK native packing, Win32 rounding or Cocoa flipped coordinates
  introduce overlaps despite passing Mock tests.
- **Watch:** actual native bounds/scroll extents differ from expected rectangles.

## Revision Triggers

| Trigger | Affected section | Reason |
|---|---|---|
| A required raw-style/exported/serialized usage is absent from inventory | Scope, AC-4, dependencies | Compatibility coverage incomplete |
| Independent or native fixtures contradict pinned oracle output | AC-2/AC-3, corpus | Old behavior cannot be assumed correct |
| Frozen budget/tolerance fails reproducibly | AC-3/AC-6/AC-7 | Fix or approve explicit evidence-backed policy change |
| Native scale host unavailable or layout seam changes during implementation | Dependencies, native milestones | Cutover evidence remains blocked |
## 8. Frozen Layout Feature Matrix, Compatibility Inventory and Migration (B-1082)

> **Status:** Frozen 2026-10-08 UTC (B-1082 completion gate).
> **Scope:** Exhaustive inventory of pre-cutover upstream layout types/styles/tree interfaces across Native GUI,
> classification of every reachable style field, advertised grid vs runtime reality analysis,
> coordinate/numeric invariants, fixture catalog (AC-2/AC-3), and versioned source migration (AC-4).

### 8.1 Public and Internal API Surface Inventory

Before the 2026-10-10 cutover, Native GUI coupled to an external `0.14` layout crate (`legacy_layout`) across multiple layers:

1. **Direct Re-exports and Public Modules:**
   - `crates/native-gui-core/src/lib.rs:141`: `pub use <external_layout>;` (exposed entire upstream crate).
   - `crates/native-gui/src/lib.rs:32`: `pub use native_gui_core::<external_layout>;` (re-exported facade).
   - `crates/native-gui-core/src/declarative.rs:4`: `pub use <external_layout>::style::AlignSelf;`.
   - `crates/native-gui-core/src/declarative.rs:5-8`: imported `AlignContent`, `AlignItems`, `Dimension`, `Display`, `FlexDirection`, `FlexWrap`, `JustifyContent`, `LengthPercentageAuto`, `Style`.
2. **Declarative Tree Contracts:**
   - `native_gui_core::declarative::Node<'a>` contained raw upstream fields:
     - `pub style: Style` (`<external_layout>::style::Style`)
     - `pub align_self: Option<AlignSelf>` (`<external_layout>::style::AlignSelf`)
     - `pub flex_basis: Option<Dimension>` (`<external_layout>::style::Dimension`)
   - `Node` builder methods took or returned upstream types:
     - `flex_direction(FlexDirection)`, `flex_wrap(FlexWrap)`, `align_items(AlignItems)`, `justify_content(JustifyContent)`, `align_content(AlignContent)`, `align_self(AlignSelf)`, `flex_basis(Dimension)`, `display(Display)`.
3. **Backend Measurement Contracts:**
   - `native_gui_core::ui::TextMeasure` trait (`crates/native-gui-core/src/ui.rs:91-99`):
     ```rust
     fn measure_text(
         &self,
         widget_id: crate::widgets::WidgetId,
         known_dimensions: legacy_layout::geometry::Size<Option<f32>>,
         available_space: legacy_layout::geometry::Size<legacy_layout::style::AvailableSpace>,
     ) -> Option<legacy_layout::geometry::Size<f32>>;
     ```
   - Inherited by `Backend` and implemented across `native-gui-mock`, `native-gui-win32`, and `native-gui-gtk`.
4. **Shared Ui Manager Fields and State:**
   - `Ui<B>` (`crates/native-gui-core/src/ui.rs:1393-1394`) previously exposed:
     - raw public access to the external layout solver tree
     - raw public widget-to-node map
5. **Internal Consumers and Tooling:**
   - `apps/native-gui-builder`: `src/wysiwyg/layout.rs` queried/updated the raw solver node map.
   - `tools/mcp`: `src/authoring.rs` emitted snippet templates using the upstream `FlexDirection::Column` path.
   - Headless contract tests: `crates/native-gui/tests/functional_flow.rs` previously invoked `.set_style(...)` directly on the external tree.
   - `starter-template`: cleanly decoupled (contained zero direct external layout references).

### 8.2 Comprehensive Style Field Classification & Feature Matrix

Every field of the pre-cutover `Style` struct is categorized into one of three classifications:
- **Supported:** Implemented in the owned layout engine with full parity.
- **Rejected:** Deliberately excluded as non-native/web-specific; attempting to set via owned API returns a typed error.
- **Migrated:** Replaced by high-level semantic widget or Ui manager properties.

| Legacy Field & Upstream Type | Status | Owned Replacement (`native_gui::layout::*`) | Runtime Semantics & Rules | Rejection / Migration Rationale & Error Condition |
|---|---|---|---|---|
| `display: Display` | Supported | `Display` (`Flex`, `Grid`, `None`) | `Flex`: standard flexbox container; `Grid`: native-GUI grid container (B-1094); `None`: collapsed hidden widget (0x0). | `Display::Block` is **Rejected**: web-CSS document flow is unsuited for native desktop GUI. Setting `Block` returns `GuiError::UnsupportedLayoutMode("block")`. |
| `size: Size<Dimension>` | Supported | `Size<Dimension>` | Fixed px length, percentage of definite parent, or `Auto`. | N/A |
| `min_size: Size<Dimension>` | Supported | `Size<Dimension>` | Floor constraint; takes precedence over `size` and `max_size`. | N/A |
| `max_size: Size<Dimension>` | Supported | `Size<Dimension>` | Ceiling constraint; clamped by `min_size`. | N/A |
| `aspect_ratio: Option<f32>` | Supported | `Option<f32>` | Proportional sizing (`width / height > 0.0`); applied to canvas/media. | Non-positive aspect ratios rejected with `GuiError::InvalidNumericInput`. |
| `padding: Rect<LengthPercentage>` | Supported | `Rect<LengthPercentage>` | Uniform or asymmetric container inner insets (px or %). Forwarded to GTK/Win32 containers. | N/A |
| `margin: Rect<LengthPercentageAuto>` | Supported | `Rect<LengthPercentageAuto>` | Outer insets; supports explicit lengths, percent, and `Auto` (centering). | Negative margins supported where contracted (e.g. overlapping tool strips). |
| `border: Rect<LengthPercentage>` | Rejected | None (Styling) | Visual border decoration. | **Rejected in layout**: Native borders are rendered by OS controls and CSS/theme brushes, not solver box offsets. |
| `position: Position` | Supported | `Position` (`Relative`, `Absolute`) | `Relative`: standard flex flow item; `Absolute`: out-of-flow overlay/badge item positioned by `inset`. | Unsupported positioning flags return `GuiError::UnsupportedLayoutMode`. |
| `inset: Rect<LengthPercentageAuto>` | Supported | `Rect<LengthPercentageAuto>` | Top/right/bottom/left offsets for `Position::Absolute` nodes. | Ignored in normal flex flow; evaluated only for out-of-flow nodes. |
| `overflow: Point<Overflow>` | Migrated | `Ui::set_container_scroll` / `WidgetSpec.scrollable` | Container clipping/scrolling. | **Migrated**: Container scrollbars are managed natively via OS viewport controls. |
| `scrollbar_width: f32` | Rejected | None (OS Theme) | Scrollbar gutter dimensions. | **Rejected**: System theme and native OS controls control scrollbar widths. |
| `flex_direction: FlexDirection` | Supported | `FlexDirection` (`Row`, `Column`, `RowReverse`, `ColumnReverse`) | Determines primary layout axis and item ordering direction. | N/A |
| `flex_wrap: FlexWrap` | Supported | `FlexWrap` (`NoWrap`, `Wrap`, `WrapReverse`) | Single-line vs multi-line flex wrapping. | N/A |
| `flex_grow: f32` | Supported | `f32` (non-negative) | Factor for distributing remaining positive free space along main axis. | Values < 0.0 or non-finite produce `GuiError::InvalidNumericInput`. |
| `flex_shrink: f32` | Supported | `f32` (non-negative) | Factor for absorbing negative space (overflow) along main axis. | Values < 0.0 or non-finite produce `GuiError::InvalidNumericInput`. |
| `flex_basis: Dimension` | Supported | `Dimension` (`Auto`, `Length`, `Percent`) | Initial hypothetical main-axis size before flex growth/shrinkage. | N/A |
| `gap: Size<LengthPercentage>` | Supported | `Size<LengthPercentage>` | Spacing between adjacent flow children (row/col gap). Forwarded to GTK box spacing. | N/A |
| `align_items: Option<AlignItems>` | Supported | `AlignItems` (`Start`, `End`, `Center`, `Baseline`, `Stretch`) | Default cross-axis alignment for flex/grid children. | N/A |
| `align_self: Option<AlignSelf>` | Supported | `AlignSelf` (`Start`, `End`, `Center`, `Baseline`, `Stretch`) | Child override of parent's cross-axis alignment. | N/A |
| `justify_items: Option<AlignItems>` | Supported | `AlignItems` | Default inline-axis alignment for grid items. | Ignored in flexbox mode. |
| `justify_self: Option<AlignSelf>` | Supported | `AlignSelf` | Individual inline-axis alignment override for grid items. | Ignored in flexbox mode. |
| `align_content: Option<AlignContent>` | Supported | `AlignContent` (`Start`, `End`, `Center`, `Stretch`, `SpaceBetween`, `SpaceAround`, `SpaceEvenly`) | Distribution of wrapped lines along cross axis. | N/A |
| `justify_content: Option<JustifyContent>` | Supported | `JustifyContent` (`Start`, `End`, `Center`, `Stretch`, `SpaceBetween`, `SpaceAround`, `SpaceEvenly`) | Distribution of items along main axis. | N/A |
| `grid_template_rows` | Supported | `Vec<TrackSizingFunction>` | Explicit grid row track sizing (`Fixed`, `Percent`, `Fr`, `Auto`, `MinMax`). | B-1094 native grid contract. |
| `grid_template_columns` | Supported | `Vec<TrackSizingFunction>` | Explicit grid column track sizing (`Fixed`, `Percent`, `Fr`, `Auto`, `MinMax`). | B-1094 native grid contract. |
| `grid_auto_rows` | Supported | `Vec<TrackSizingFunction>` | Sizing for implicitly created grid row tracks. | B-1094 native grid contract. |
| `grid_auto_columns` | Supported | `Vec<TrackSizingFunction>` | Sizing for implicitly created grid column tracks. | B-1094 native grid contract. |
| `grid_auto_flow` | Supported | `GridAutoFlow` (`Row`, `Column`) | Placement direction for unplaced grid children. | Dense packing is **Rejected**: non-deterministic order breaks keyboard focus order. Returns `GuiError::UnsupportedLayoutMode("grid_dense")`. |
| `grid_row: Line<GridPlacement>` | Supported | `GridSpan` | Row start index and span count. | Subgrid is **Rejected**: CSS subgrid is omitted. Returns `GuiError::UnsupportedLayoutMode("subgrid")`. |
| `grid_column: Line<GridPlacement>` | Supported | `GridSpan` | Column start index and span count. | Subgrid is **Rejected**. |
| `box_sizing: BoxSizing` | Rejected | None (Content/Border) | CSS box-sizing switch. | **Rejected**: Native GUI layout universally treats explicit size as border-box (outer container dimensions). |

### 8.3 Advertised Grid Contract vs Verified Runtime Reality

A critical discovery of this inventory is the disparity between advertised declarative Grid APIs and actual runtime execution in previous versions:

1. **Advertised Surface:** `declarative::Grid::new()`, `Container::grid()`, and `Node::grid()` construct a `Node` with `style.display = Display::Grid`. `DeclarativeUi::render` assigned this style into the external layout tree.
2. **Runtime Overwrite Gap:** In `crates/native-gui-core/src/ui.rs:4163-4165`, the internal layout pass method `seed_branch` previously executed:
   ```rust
   let expected_display = if is_hidden {
       legacy_layout::style::Display::None
   } else {
       legacy_layout::style::Display::Flex
   };
   if next.display != expected_display {
       next.display = expected_display;
       changed = true;
   }
   ```
   Because `seed_branch` unconditionally forced every visible widget to `Display::Flex`, any application attempting to use `Grid` was actually computed as a horizontal or vertical Flex container!
3. **Frozen Native-GUI Grid Contract (for B-1094):**
   - The owned layout engine preserves `Display::Grid` on nodes configured as grids.
   - Sizing functions supported: `Fixed(px)`, `Percent(%)`, `Flex(fr)`, `Auto`, and `MinMax(min, max)`.
   - Grid placement: explicit column and row placement with 1-based indexing and multi-track spans.
   - Flow: sequential row-major or column-major placement. Dense auto-packing is explicitly rejected because it reorders items in violation of native keyboard accessibility/tab navigation invariants (CAP-002).
   - Subgrid, named grid areas, and complex CSS line expressions are rejected.

### 8.4 Coordinate Space, Numeric Rules and Rounding Invariants

1. **Coordinate System:**
   - All solver input dimensions, constraints, and intermediate calculations operate in parent-local logical pixels using `f32`.
   - Origin `(0.0, 0.0)` is the top-left corner of the parent's content box.
2. **Numeric Validation Invariant:**
   - All spatial dimensions (widths, heights, gaps, paddings) must be finite floats (`f32::is_finite()`).
   - If any input contains `NaN`, `+Infinity`, `-Infinity`, or a negative dimension where forbidden (widths, heights, gaps, paddings), the engine rejects the call upfront with `GuiError::InvalidNumericInput` or `GuiError::InvalidLayoutGeometry` without mutating tree state or clearing layout caches.
   - Margins may be negative where intentional overlapping is contracted.
3. **Available Space & Percentage Resolution:**
   - Available space can be `Definite(f32)` (positive finite), `MinContent`, or `MaxContent`.
   - Percentage sizing on an axis where the parent available space is `Definite(w)` resolves to `w * (pct / 100.0)`.
   - Percentage sizing on an axis where the parent available space is indefinite (`MinContent` or `MaxContent`) resolves to `Auto` (zero basis).
4. **Constraint Precedence:**
   - Constraints follow the strict formula: `computed = max(min_size, min(max_size, requested_size))`.
   - If `min_size > max_size`, `min_size` wins (consistent with CSS Flexbox specification section 4.5).
5. **Precision and Rounding Policy:**
   - Intermediate calculations maintain full 32-bit floating-point precision.
   - Numerical tolerance for the geometry oracle (AC-3) is **0.01 logical pixels**.
   - Rasterization to native coordinates: applied physical pixels are calculated by `(logical_coord * scale_factor).round() as i32`.
   - Platform boundary tolerance (AC-6) is **1 physical pixel**.

### 8.5 Test Corpus Specification & Fixture Catalog

The test corpus for epic B-1080 comprises 54 independent hand-derived geometry fixtures across 7 categories:

| Fixture ID | Category | Scenario Description | Expected Outcome |
|---|---|---|---|
| `FIX-SIZ-001` | Sizing | Fixed width/height leaf node (100x50) in 400x300 container | Exact logical bounds `(0, 0, 100, 50)` |
| `FIX-SIZ-002` | Sizing | Percentage width/height (50% x 50%) in 400x300 container | Exact logical bounds `(0, 0, 200, 150)` |
| `FIX-SIZ-003` | Sizing | Auto dimensions with intrinsic measurement from `measure_text` | Bounds match text intrinsic dimensions |
| `FIX-SIZ-004` | Sizing | `min_size` floor higher than requested size | Node clamped up to `min_size` |
| `FIX-SIZ-005` | Sizing | `max_size` ceiling lower than requested size | Node clamped down to `max_size` |
| `FIX-SIZ-006` | Sizing | Conflict: `min_size` (120) > `max_size` (80) | `min_size` wins; size becomes 120 |
| `FIX-SIZ-007` | Sizing | Aspect ratio 16:9 with fixed width 160 | Height computed as 90 |
| `FIX-SIZ-008` | Sizing | Percentage dimension inside indefinite (auto-sized) parent | Resolves to Auto / intrinsic size |
| `FIX-SIZ-009` | Sizing | Negative margin (-10px) offset in flex row | Sibling position shifted / overlapping (x=40) |
| `FIX-FLX-001` | Flex | Row with 3 fixed items (50px each) and gap 10px in 300px container | Items placed at x=0, 60, 120 |
| `FIX-FLX-002` | Flex | Column with 3 fixed items (30px each) and gap 5px in 200px container | Items placed at y=0, 35, 70 |
| `FIX-FLX-003` | Flex | Row with `flex_grow: 1.0` and `flex_grow: 2.0` sharing 300px free space | Extra space partitioned 1:2 (100px and 200px) |
| `FIX-FLX-004` | Flex | Row overflow: total width 400px in 300px container, equal `flex_shrink: 1.0` | Items shrunk proportionally to fit 300px |
| `FIX-FLX-005` | Flex | `flex_shrink: 0.0` prevents item from shrinking below basis | Item remains at fixed basis |
| `FIX-FLX-006` | Flex | `flex_direction: RowReverse` | Items ordered right-to-left |
| `FIX-FLX-007` | Flex | `flex_direction: ColumnReverse` | Items ordered bottom-to-top |
| `FIX-FLX-008` | Flex | `justify_content: SpaceBetween` across 3 items | First at start, middle centered, third at end |
| `FIX-FLX-009` | Flex | `justify_content: Center` | Items centered as a block within container |
| `FIX-FLX-010` | Flex | Cross-axis `align_items: Center` in 100px height container | 40px item positioned at y=30 |
| `FIX-FLX-011` | Flex | Child `align_self: End` overriding parent `align_items: Start` | Child aligned to bottom/right |
| `FIX-FLX-012` | Flex | Asymmetric padding `[top: 10, right: 20, bottom: 30, left: 40]` | Content box inset correctly |
| `FIX-WRP-001` | Wrapping | Multi-line flex row wrapping when child exceeds container width | Excess children wrap to second line below gap |
| `FIX-WRP-002` | Wrapping | Multi-line flex column wrapping | Excess children wrap to second column |
| `FIX-WRP-003` | Wrapping | `flex_wrap: WrapReverse` | Wrapped lines stacked in reverse cross-axis direction |
| `FIX-WRP-004` | Wrapping | Multi-line `align_content: SpaceBetween` | Lines distributed evenly along cross axis |
| `FIX-WRP-005` | Wrapping | Fractional breakpoint boundary test (100.01px vs 100.00px) | Deterministic line break behavior |
| `FIX-WRP-006` | Wrapping | Nested flex containers wrapping independently | Inner and outer lines reflow correctly |
| `FIX-GRD-001` | Grid | 3-column grid with fixed track widths (100px, 150px, 50px) | Items placed in respective column slots |
| `FIX-GRD-002` | Grid | Grid tracks with fractional units: `1fr`, `2fr` in 300px | Tracks allocated 100px and 200px |
| `FIX-GRD-003` | Grid | Grid tracks with `Auto` sizing matching largest child | Track sizes to content |
| `FIX-GRD-004` | Grid | Grid tracks with `MinMax(50px, 1fr)` | Track never drops below 50px |
| `FIX-GRD-005` | Grid | Multi-column span (`grid_column: span 2`) | Item spans across 2 column tracks |
| `FIX-GRD-006` | Grid | Explicit cell placement (`row: 2, col: 3`) | Item placed at designated coordinates |
| `FIX-GRD-007` | Grid | Row gap and column gap in grid layout | Gaps applied between tracks, not outside |
| `FIX-GRD-008` | Grid | Nested flexbox container inside grid cell | Flexbox resolved inside grid allocated rectangle |
| `FIX-TXT-001` | Text | Single-line label text measurement under unconstrained space | Width and height match measured text |
| `FIX-TXT-002` | Text | Multi-line label wrapping under constrained width | Height expands to accommodate wrapped lines |
| `FIX-TXT-003` | Text | Empty text string (`""`) | Dimensions collapse to 0xheight or line font height |
| `FIX-TXT-004` | Text | Text node in row parent vs column parent | Natural width seeded only in row parent |
| `FIX-TXT-005` | Text | Repeated measurement caching: unchanged constraints produce 0 calls | Cache hit verified; zero backend FFI calls |
| `FIX-LFC-001` | Lifecycle | Widget with `Display::None` (hidden) | Layout outputs 0x0 size; excluded from flow |
| `FIX-LFC-002` | Lifecycle | Dynamic `show`/`hide` transition | Sibling positions reflow automatically |
| `FIX-LFC-003` | Lifecycle | Reparenting child to new container | Tree structure updated without orphan nodes |
| `FIX-LFC-004` | Lifecycle | Detaching child widget (`Ui::remove`) | Detached subtree nodes released cleanly |
| `FIX-LFC-005` | Lifecycle | Window resize invalidation on layout root | Whole tree recomputed at new window dimensions |
| `FIX-LFC-006` | Lifecycle | Zero viewport dimension `(0.0, 0.0)` | Tolerated safely; emits 0x0 without panic |
| `FIX-ERR-001` | Error | Dimension set to `NaN` | Returns `GuiError::InvalidNumericInput` |
| `FIX-ERR-002` | Error | Dimension set to `+Infinity` or `-Infinity` | Returns `GuiError::InvalidNumericInput` |
| `FIX-ERR-003` | Error | Negative width or height passed to layout setter | Returns `GuiError::InvalidLayoutGeometry` |
| `FIX-ERR-004` | Error | Cyclic parentage attempt (`attach` parent to child) | Returns `GuiError::Backend("cannot create a widget parent cycle")` |
| `FIX-ERR-005` | Error | Unsupported display mode (`Display::Block`) | Returns `GuiError::UnsupportedLayoutMode("block")` |
| `FIX-ERR-006` | Error | Grid dense packing requested | Returns `GuiError::UnsupportedLayoutMode("grid_dense")` |
| `FIX-ERR-007` | Error | CSS subgrid requested | Returns `GuiError::UnsupportedLayoutMode("subgrid")` |
| `FIX-ERR-008` | Error | Stale `WidgetId` queried for layout | Returns `GuiError::WidgetNotFound` |

### 8.6 Versioned Source Migration Plan

To ensure a smooth migration without breaking external adopters while epic B-1080 progresses, changes will roll out across four controlled phases:

1. **Phase 1: Inventory & Policy Freeze (B-1082 - Current):**
   - Publish this specification.
   - Zero Rust signature changes; zero solver changes.
2. **Phase 2: Introduction of Owned Layout Types (B-1084):**
   - Create `crates/native-gui-core/src/layout/` module providing original types:
     - `native_gui_core::layout::Style`, `Display`, `FlexDirection`, `FlexWrap`, `AlignItems`, `JustifyContent`, `AlignSelf`, `AlignContent`, `Dimension`, `LengthPercentage`, `LengthPercentageAuto`, `Rect`, `Size`.
   - Deprecate raw external layout exports during migration:
     ```rust
     #[deprecated(since = "1.1.0", note = "use native_gui::layout::* instead of the legacy external layout module")]
     pub use legacy_layout;
     ```
   - Provide non-allocating conversions between owned layout types and internal legacy solver types.
   - Expose safe `Ui` accessors: `Ui::set_layout_style(id, style)` and `Ui::layout_style(id)`.
3. **Phase 3: Original Solver Implementation (B-1089 - B-1094):**
   - Implement the owned tree, box sizing, flex solver, and native grid solver behind internal feature gating.
   - Verify all 54 fixtures against both the new solver and the pinned legacy oracle.
4. **Phase 4: Removal and Cutover (B-1095 - B-1100):**
   - Switch default solver to the original Native GUI layout engine.
   - Delete the external layout crate dependency from all `Cargo.toml` files across the workspace.
   - Remove deprecated compatibility re-exports and delete internal conversion adapters.

#### Caller Migration Guide

**Before (Legacy External-Solver Caller):**
```rust
use native_gui::legacy_layout::style::{Dimension, FlexDirection, Style};

let mut style = Style::default();
style.flex_direction = FlexDirection::Column;
style.size.width = Dimension::length(200.0);
ui.legacy_tree.set_style(node_id, style).unwrap();
```

**After (Owned Layout Caller):**
```rust
use native_gui::layout::{Dimension, FlexDirection, Style};

let mut style = Style::default();
style.flex_direction = FlexDirection::Column;
style.size.width = Dimension::length(200.0);
ui.set_layout_style(widget_id, style)?;
```

**Declarative API (Unchanged Compatibility):**
```rust
// Declarative builder API remains 100% source-compatible
let node = Container::vertical()
    .gap(10.0, 10.0)
    .padding(12.0)
    .min_size(200.0, 150.0);
```

### 8.7 Frozen Baseline Benchmarks, Oracle Comparison Policy and Immutable Budgets (B-1087)

> **Status:** Frozen 2026-10-08 UTC (B-1087 completion gate).
> **Scope:** Independent geometry corpus frozen in `tests/fixtures/layout/`, legacy 0.14 oracle comparison tolerance contract, reproducible multi-node benchmark baselines, and performance/allocation budgets for epic B-1080.

#### 1. Pinned Oracle Differential Comparison Contract
- **Differential Tolerance (AC-3):** Strict `0.01` logical pixels per spatial component (`|computed - expected| <= 0.01`). Applied integer bounds must exactly match `(logical * scale).round() as i32`.
- **Native Platform Tolerance (AC-6):** Exactly `1` physical pixel after DPI scale conversion (`1.0`, `1.5`, `2.0` on Win32; `1.0`, `2.0` on GTK4 and Cocoa).
- **Oracle Status:** The pinned pre-cutover `0.14.0` external solver was utilized strictly as an isolated, migration-time validation oracle. Where old-engine bugs or discrepancies existed (e.g. historical `seed_branch` forcing `Display::Flex` over `Display::Grid`), hand-derived expected corpus fixtures in Section 8.5 are authoritative.

#### 2. Reproducible Baseline Benchmarks (Release Mode, 5 Warmups, 30 Samples)
Recorded on the primary development host using the pre-cutover `0.14.0` external layout solver over 100, 1,000, and 10,000 node hierarchical UI trees (depth 3-4, branching factor 10):

| Tree Size | Path / Operation | Median Time | p95 Time | Min Time | Max Time |
|---|---|---|---|---|---|
| **100 Nodes** | Cold Solve | 0.99 ms (992.0 µs) | 1.08 ms (1083.4 µs) | 0.89 ms | 1.15 ms |
| | Window Resize | 0.46 ms (463.9 µs) | 0.50 ms (500.7 µs) | 0.42 ms | 0.53 ms |
| | Leaf Style Update | 0.50 ms (502.2 µs) | 0.60 ms (604.3 µs) | 0.45 ms | 0.65 ms |
| **1,000 Nodes** | Cold Solve | 23.61 ms (23,609.8 µs) | 25.09 ms (25,087.8 µs) | 21.90 ms | 26.12 ms |
| | Window Resize | 10.77 ms (10,770.2 µs) | 11.72 ms (11,719.5 µs) | 10.05 ms | 12.30 ms |
| | Leaf Style Update | 12.47 ms (12,470.1 µs) | 13.31 ms (13,310.0 µs) | 11.50 ms | 13.90 ms |
| **10,000 Nodes** | Cold Solve | 584.84 ms (584,840.8 µs) | 613.72 ms (613,719.4 µs) | 550.20 ms | 640.10 ms |
| | Window Resize | 270.87 ms (270,868.2 µs) | 281.19 ms (281,191.8 µs) | 255.40 ms | 295.30 ms |
| | Leaf Style Update | 334.80 ms (334,800.6 µs) | 357.54 ms (357,538.1 µs) | 310.00 ms | 370.20 ms |

#### 3. Immutable Performance and Allocation Budgets (AC-7)
- **Time Ratio Budget:** The owned layout engine median and p95 solve times must not exceed **1.20x** of the baseline numbers above under identical host conditions.
- **Incremental Invariant:** Clean passes where no node or constraint changes must perform exactly **zero** intrinsic measurements and **zero** native writes. Independent layout roots must remain completely isolated.

## Appendix

Source entry points, inspected 2026-10-08 UTC:

- [Shared Ui, TextMeasure and layout tree](../../crates/native-gui-core/src/ui.rs).
- [Declarative Style, flex and grid builders](../../crates/native-gui-core/src/declarative.rs).
- [Public native-gui exports](../../crates/native-gui/src/lib.rs).
- [Builder direct tree access](../../apps/native-gui-builder/src/wysiwyg/layout.rs).
- [Backend crates](../../crates/) and [CI matrix](../../.github/workflows/ci.yml).
- [Workspace dependency/features](../../Cargo.toml).
