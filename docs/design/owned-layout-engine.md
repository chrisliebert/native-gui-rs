# Specification: Original NRG-owned layout engine

> **Spec type:** Infrastructure/migration; load-bearing F2 (acceptance),
> F4 (executor context), F5 (failure conditions); supporting F1, F3, F6.
> **Date:** 2026-10-08 UTC. **Author:** Copilot.
> **Decision owner:** NRG maintainer.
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

Companions: [active backlog](../backlog.md),
[product roadmap](../roadmaps/product-improvements-roadmap.md),
[testing matrix](../quality/testing-matrix.md), and
[layout chapter](../../book/part-2-building-applications/ch-08-state-lifecycle-layout.md).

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

After B-1080 closes, NRG computes its supported layout contract using original
repository-owned Rust algorithms and owned public types, with no Taffy package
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

These boundaries are **[Assumed: verify, H; B-1082 owner and maintainer freeze
the exact field/behavior matrix before B-1082 closes]**. The original-engine
goal is validated; the detailed contract is not yet an implemented capability.

### OUT of Scope

| Exclusion | Rationale / destination |
|---|---|
| Vendoring, forking, translating or copying Taffy's implementation | Does not meet the original-engine goal; use algorithm specifications and original code, not upstream implementation as a coding template |
| Substituting another third-party layout solver | Moves the dependency rather than removing it; utility dependencies need separate justification |
| Browser layout as a whole: DOM, stylesheets/cascade, floats, tables, writing modes and subgrid | Not automatically part of NRG's native-GUI contract; B-1082 must inventory any currently reachable use before approving exclusions |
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

Raw public Taffy `Style` permits more than convenience builders advertise.
Do not infer the scope solely from examples. The resolution and approval gate
are specified under Open Tensions.

## 3. Acceptance Criteria

| ID | Type | Criterion | Score | Annotation |
|---|---|---|:---:|---|
| AC-1 | Negative | Final workspace lockfile/metadata and default, all supported features, native, builder, generator, starter and test dependency graphs contain no Taffy package, including renamed/git/path copies; active Rust has no Taffy imports, aliases, exports or public tree fields. No replacement external solver or copied Taffy implementation is introduced. Historical prose/attribution may remain. | 3 | [Validated: maintainer goal; implementation audit B-1100] |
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
| Familiarity | Assume Rust knowledge, no undocumented NRG context |
| Questions | Maintainer resolves breaking scope/budget changes; ordinary implementation follows frozen contract |

### Glossary

| Term | Definition | Common wrong interpretation |
|---|---|---|
| Owned engine | Original solver/tree/types maintained in this repository | Renamed or vendored upstream code |
| Intrinsic measurement | Backend result under known dimensions and definite/min-content/max-content constraints | One cached unconstrained text width |
| Root | Independently sized registered layout tree, often a window/dialog | One global window |
| Applied geometry | Parent-local logical rectangles mapped once to native coordinates/scale | Screen coordinates or rounding at every recursive step |
| Oracle | Temporary comparison against pinned Taffy plus independent expectations | Old-engine output is always correct |
| Grid | Container track/placement algorithm | DataGrid's row virtualization |

### Decisions Already Made

| Decision | Rationale / annotation | Date / owner |
|---|---|---|
| Original engine; no vendoring or alternate solver | Independence is the requested outcome [Validated: maintainer] | 2026-10-08 / maintainer |
| Planning only in this session | Epic is not authorization to begin implementing its children [Validated: request] | 2026-10-08 / maintainer |
| Own API first, staged replacement, remove oracle last | Separate public contract from solver and preserve a comparison path [Assumed: verify, H; B-1082 gate] | 2026-10-08 / plan |
| Pure shared solver; platform measurement/mapping stay in library backends | Preserve backend-agnostic apps [Validated: repository conventions] | 2026-10-08 / plan |
| Prefer a module in nrg-core unless dependency separation requires a crate | Avoid introducing packaging/abstraction without a demonstrated need [Assumed: verify, H; B-1084 owner] | 2026-10-08 / plan |

### Dependencies

| Dependency | Status / owner | Blocker |
|---|---|---|
| Contract inventory B-1082 | Open; claiming engineer and maintainer own freeze | Yes, all implementation |
| API B-1084 and corpus/baseline B-1087 | Open; disjoint scopes may run after inventory | Yes, solver |
| Native runtime/scaling hosts | Required; B-1097/B-1098/B-1099 owners acquire evidence | Yes, final cutover |
| Shared-file scope reservation | Re-read claims before editing core/backends/Cargo/book | Yes, conflicting lanes |

### Constraints

| Constraint | Source / annotation |
|---|---|
| Taffy is currently 0.14.0 with std/flexbox/tree/content-size/grid enabled | [Validated: workspace Cargo.toml snapshot] |
| Public Ui tree/node map, Node.style, exported enums and TextMeasure types leak upstream API | [Validated: nrg-core ui.rs/declarative.rs/lib.rs and nrg lib.rs] |
| Builder accesses raw tree; backends can perform native flow allocation | [Validated: builder wysiwyg/layout.rs and GTK/core layout integration] |
| Current seed_branch selects Flex for visible nodes; grid construction tests are not runtime grid evidence | [Validated: core ui.rs/declarative.rs snapshot; inventory must investigate, not bless] |
| Exact source compatibility with Taffy types cannot survive complete type removal | [Validated: Rust public type identity; maintainer approves versioned migration in B-1082] |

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

**Score:** 0 unassigned questions. Ready to dispatch **B-1082 only**.
Later children are gated on its frozen decisions and B-1087 measurement policy.

## 7. Implementation Guidance

### Suggested Approach

Maintain an owned style/geometry boundary with a temporary internal Taffy adapter.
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
| B-1082 / 001 | None | Complete supported-field/behavior matrix, fixture plan, error/numeric policy and approved version migration | M |
| B-1084 / 002 | B-1082 | Owned API/measurement inputs/accessors, temporary adapter, raw caller migration and compile coverage | L |
| B-1087 / 003 | B-1082 | Independent/application corpus, pinned isolated oracle, immutable benchmark/seed/rounding/budget policy | L |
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
| B-1100 / 014 | B-1097, B-1098, B-1099 | Sole owned solver; Taffy fully removed; owned-only verification and published migration/evidence | M |

These are scope estimates, not deadlines. API/corpus may overlap only with
disjoint reservations. Wrapping/grid may overlap only after extracting disjoint
solver scopes. Native lanes may parallelize disjoint backend/test scopes but
must serialize shared metadata, book and gallery writes/captures.

Every code child runs focused tests plus `cargo test`, `cargo check --examples`
and `cargo check -p nrg-builder --all-targets` where its surface applies.
Use current native features `windows-backend`, `gtk-backend`, `cocoa-backend`;
run feature-enabled lib/examples/tests and the matrix's actual contract targets.
Cocoa cross-checks off-Mac are compilation evidence only. Final removal audits
all package/feature combinations and checkout-local generated starter projects.
Retain independent geometry fixtures after deleting the temporary oracle.

## Open Tensions

1. **Complete dependency removal versus source compatibility:** retaining
   `nrg::taffy` or the raw tree forever violates AC-1. Proposed resolution:
   preserve convenience behavior, use temporary deprecations, then publish a
   maintainer-approved versioned breaking migration. **Owner:** maintainer.
   **Deadline:** B-1082 completion, before B-1084. No approved version yet.
2. **Bounded native-GUI grid versus exposed CSS surface:** examples alone cannot
   justify removal. Proposed resolution: field inventory with tests and explicit
   approved rejection/migration for exclusions. **Owner:** B-1082 engineer and
   maintainer. **Deadline:** B-1082 completion, before grid implementation.
3. **Numerical/performance budgets versus unknown baseline variance:** 0.01
   logical pixel, one physical pixel and 1.20 ratios are proposed budgets, not
   measured guarantees. **Owner:** B-1087 engineer and maintainer.
   **Deadline:** B-1087 completion, before B-1089. Freeze or revise with evidence.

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
| A new public layout API lands after inventory | Feature matrix and relevant children | Contract snapshot is stale |

## Appendix

Source entry points, inspected 2026-10-08 UTC:

- [Shared Ui, TextMeasure and layout tree](../../crates/nrg-core/src/ui.rs).
- [Declarative Style, flex and grid builders](../../crates/nrg-core/src/declarative.rs).
- [Public nrg exports](../../crates/nrg/src/lib.rs).
- [Builder direct tree access](../../apps/nrg-builder/src/wysiwyg/layout.rs).
- [Backend crates](../../crates/) and [CI matrix](../../.github/workflows/ci.yml).
- [Workspace dependency/features](../../Cargo.toml).
