# Strategy Document: WYSIWYG Builder, 2026-2031

> **Date:** 2026-09-13 | **Source review:** 2026-10-02 | **Time horizon:** 2026 Q4 through 2031 Q3 | **Confidence band:** M | **Next review:** 2026-12-15
>
> **Scope note:** This is a long-range improvement strategy for the WYSIWYG visual designer (GH-035 / M16), not a commitment that overrides current v1 priorities. The v1 design in [WYSIWYG Editor Design](../design/wysiwyg-editor-design.md) (rev r5) remains the implementation baseline for M16.2-M16.4; this plan starts where that design hands off and covers feature ingestion, UI/UX quality, and productization across five years.
>
> **Execution note:** Use the [Five-Year Concurrent Execution Plan](five-year-concurrent-execution-plan.md) for agent lanes and file ownership (builder work runs in the W4 adopter lane plus W10 example/docs lanes). The [Advanced Controls five-year plan](advanced-controls-five-year-plan.md) owns PropertyGrid/ StyledText engineering and schedules the inspector migration; the [Mobile Platform five-year plan](../platforms/mobile-platform-five-year-plan.md) is explicitly out of scope here.
>
> **Capacity note:** Engineering owned by other programs (PropertyGrid, StyledText, shared Canvas platform work, native accessibility/theming mappings, mobile) is **not counted** in this plan's investment totals. Only builder-side integration, UX, quality, and release work is counted.

---

## Executive Summary

The WYSIWYG designer's v1 core is shipped: a retained `Canvas` scene projected from a pure-Rust `DesignDocument`, palette placement, hit-test selection, undo/redo, JSON round-trip, a hand-built property inspector, a widget tree, and a live preview, proven headlessly by an 11-scenario Mock walkthrough. It is a flagship dogfood app and the designated first adopter for PropertyGrid.

The shipped core does not yet meet the full long-range vision. The inspector still uses primitive widgets pending PropertyGrid, and the editor has no drag-to-container reparent gesture even though its command model supports reparenting; this is builder-specific work, not a dependency on the library's file drag-and-drop milestone. Preview updates now patch supported command batches, with a full rebuild for document replacement. Code generation remains deferred to v2. The Canvas API and parity contracts are documented, but they do not imply equal renderer support: text is rendered, image primitives are supported by Cocoa and refused with typed errors by GTK4 and Win32, while editor zoom and Canvas damage/export remain future work. The specific Win32 layout, themed-label, and stale-gallery defects from the September review were resolved and archived.

The recommended five-year shape is: **harden the shipped M16 core, then run a permanent feature-ingestion pipeline that keeps the builder within one quarter of every portable library capability, wrapped in a rigorous, measured UI/UX quality program (WCAG 2.2 AA, keyboard-only parity, heuristic and usability evidence, performance and visual-regression budgets), with code generation, templates, and components gated in only after the quality baseline holds.**

The original five-bet estimate is **6.5 planned engineer-years**, delivered by a reference team of **2.0 engineering FTE plus part-time design/accessibility review**. That estimate includes M16 core-completion work delivered before this plan's horizon; the 3.5-year one-engineer baseline and 3.0-year gap are original planning figures, not a re-estimated remaining-spend forecast. Rebaseline at the next review before using these figures for a resource decision. If the gap is not closed, the reduced plan keeps the shipped core, the ingestion pipeline, and the quality baseline, and drops code generation and the component library.

---

## Step 0: Framework Selection

| Strategy question type | Primary frameworks (apply in full) | Supporting frameworks (scan only) | Skipped (why) |
|---|---|---|---|
| Multi-year tool roadmap on top of a moving widget library | Vision-to-Roadmap Cascade, Strategic Bet-Sizing, Option-Value Sequencing, Resource Allocation | Strategic Tension Surfacing, NOT-Doing, Roadmap Communication | Pricing and GTM are skipped: this plan decides tool outcomes and quality, not commercialization |
| Rigorous UI/UX quality program | Nielsen heuristics (1994/2020) with severity ratings, ISO 9241-210 human-centred design, WCAG 2.2 AA, design tokens + 8-pt spacing grid, task-based usability testing, SUS / UMUX-Lite measurement | Cognitive walkthrough, Fitts' law for target sizing, W3C DTCG token conventions | Brand/marketing voice is skipped; editor interface copy standards are covered, brand campaigns are not |
| Dogfood-first engineering | Adopter-driven capability staging (the File Manager / PropertyGrid / theming review pattern already used in this repo) | Gallery-review visual triage, L0-L4 test taxonomy | Competitor feature-parity cloning is skipped; the roadmap's source of truth is this repo's capability model |

### Context gate

| Check | Result | Consequence |
|---|---|---|
| Problem defined | Pass | GH-035 promises palette, drag-and-drop canvas, inspector, live preview, and JSON round-trip; the shipped v1 shell delivers these in first-cut form, with builder-specific reparenting, PropertyGrid migration, and export remaining strategic work |
| Product baseline known | Pass | `docs/design/wysiwyg-editor-design.md` r5; the B-054-B-060 delivery split is complete, including B-056 (archived as done); Mock walkthrough with 11 scenarios and gallery captures on Win32/Linux |
| Market/customer evidence | Partial | Internal adopters only: file manager, batch apps, and the PRDs reuse the same core patterns; no external design-tool user research exists (T6). Treat demand for code generation and components as unvalidated until the Year 2 disconfirming check |
| Resource constraints known | Pass | PRD records one engineer plus part-time review; the reference team for this plan is 2.0 FTE plus reviewers, additive to the advanced-controls/mobile reference teams |
| Company strategy alignment | Partial | GH-035 is P1 in `prd.md`, but the editor is a local example app, not a commercial product; quality investment must pay back through library dogfooding, app-team adoption, and marketing credibility |

### Current-state evidence

- The editor core exists and is headless: `examples/common/wysiwyg_editor/` holds `document.rs`, `json.rs` (unit-tested), `commands.rs`, `interaction.rs`, `preview.rs`; `examples/mock_wysiwyg_editor.rs` runs 11 scenarios as the L1 oracle.
- The shell exists: `gui_wysiwyg_editor` renders the grid, node frames, selection, and eight handles through `CanvasScene`, places via palette arming, and selects via `hit_test` (B-059).
- The library seams it needs are real: `WidgetKind::Canvas` + `Ui::set_canvas_scene`, pointer/keyboard `UiEvent`s, and `Ui::reparent` are implemented; the editor command model also supports undoable reparenting, but the shell does not yet expose a drag-to-container gesture.
- Canvas truth and evidence work have landed: GTK no longer injects a white background or grid, and unsupported image primitives are rejected rather than silently skipped; native paint-evidence harnesses cover show, replacement, invalidation, and resize. Renderer support still varies by backend, and zoom, damage optimization, and export remain future scope.
- The inspector is temporary: the advanced-controls plan replaces it with PropertyGrid (B-071-B-076; migration is a B-076 deliverable, gated at the Y3 GA), and the editor's toolbar is slated to migrate to `Toolbar` in B-099.
- Quality infrastructure exists to build on: generated screenshot manifest + gallery verification, the `gallery-review` skill, L0-L4 test taxonomy, and the `add-widget` skill's parity checklist.
- The specific Win32 pane-layout, themed-label-contrast, and stale-gallery defects from the September review are resolved in the archived completion evidence. The 2026-10-02 active backlog has no open builder-specific visual-defect row; continue the standard capture and gallery review.

### Local hypothesis and disconfirming check

**Hypothesis:** If the M16 core is completed and kept current through a one-quarter feature-ingestion pipeline, the editor will become the project's most credible dogfood artifact and the natural first adopter for PropertyGrid, theming, accessibility, focus, and DX work.

**Disconfirming check:** By the end of Year 2 Q2, at least two in-repo applications must adopt a builder-produced artifact as a real input (opened design JSON committed as a fixture, an exported layout used by an app, or a template used by a PRD core) and the mock Editor scenario suite must cover every palette kind. If neither holds, stop investing in power features (codegen, components, templates) and keep the builder scoped as a demonstration and test surface.

---

## 1. Vision Statement: The Reference Native UI Builder

By 2031-09-30, any developer can compose, inspect, preview, and export production-quality native-gui-rs interfaces in a keyboard-accessible visual builder that (a) covers every portable `WidgetKind` within one release quarter of its library landing, (b) preserves the library's native-first, backend-agnostic character with Mock-verifiable editing operations, and (c) meets measurable UI/UX quality bars for usability, accessibility, performance, and visual consistency.

**Falsification test:** The vision is false if, on 2031-09-30, any portable capability is absent from the palette, inspector, scene, preview, or headless scenarios for more than one quarter after its library landing; if any core editing task cannot be completed keyboard-only; if the accessibility review finds an open severity-1 or severity-2 defect; or if a documented quality metric misses its target for two consecutive quarterly reviews.

### What "done" means for a builder capability

1. **Portable tier:** One definition per capability, implemented in the shared core and proven on Mock plus all native backends in the browser's test matrix. These are stable commitments.
2. **Capability-gated tier:** Platform differences (system color picker, native notifications, live cursors) are reported through the library's existing capability/error model (`GuiError::UnsupportedCapability`), never silently approximated in the editor.
3. **Evidence tier:** Every capability ships with a Mock scenario, a golden scene or JSON fixture where meaningful, a screenshot on each available native lane, and a documentation row. No capability is "done" on code alone.
4. **One source of truth:** The `DesignDocument` remains the only model; scene, preview, JSON, and exported code are projections of it, per the v1 design's principle 3.

### Quality contract

Quality is a release gate, not a phase. No builder release ships without: the full M16 interaction contract passing in Mock; a heuristic review with no open severity-4 findings and at most two severity-3 findings; keyboard-only completion of the core task list; zero severity-1/2 accessibility defects; and performance budgets green on the reference document sizes.

---

## 2. Strategy Pillars

| # | Pillar | Strategic intent | Maps to vision how |
|---|---|---|---|
| P1 | Core first, then currency forever | Finish the M16 contract, then treat library currency as a permanent pipeline with a one-quarter SLA | Prevents the builder from becoming a museum of an old API |
| P2 | Native UX, not a web tool in a window | Compose native controls, obey platform conventions, reuse the library's own theming, menus, toolbars, and accessibility | Keeps the builder itself proof of the library's promise |
| P3 | Measured quality over taste | Every quality claim maps to a metric, a review cadence, and a named owning row | Turns "polish" from opinion into evidence |
| P4 | Accessibility and keyboard as architecture | Design the focus model, command surface, and screen-reader contract before features accumulate | Retrofitted accessibility is the most expensive kind; CAP-002 landed the library side, the builder must adopt it |
| P5 | Dogfood or don't ship | Every new library capability used by the builder first, or a documented reason why not | The builder is the integration test that no unit test replaces |

### Architecture target (builds on the v1 design)

Keep the v1 architecture unchanged as the contract: one retained `Canvas` scene, pure-function commands, versioned JSON, a preview pipeline applying the same operation list to a real `Ui<B>` or `Ui<MockBackend>`. Additions across the horizon:

- An **inspector adapter layer** that can project the document into either the hand-built inspector (today) or PropertyGrid (B-071-B-076) without changing the document model.
- An **asset registry** for images, fonts, and icons that can adopt the Canvas image-resource design as implementation lands, retaining explicit capability handling while backend support differs.
- A **code-export module** (v2 per the design doc's open questions) emitting idiomatic `Ui`/`ui!` code for the covered capability set, with compile-tested golden outputs.
- A **coverage ledger** (`docs/design/wysiwyg-coverage.md`, generated) proving palette/inspector/scene/preview/scenario coverage per `WidgetKind`, with a Mock test failing when the ledger drifts.
- A **settings and recovery store** under `Ui::app_data_dir()` (window state B-269, recent files, autosave journal), never CWD-relative.

---

## 3. Strategic Bets

### Bet 1: M16 Core Hardening and Adoption

- **Pillar:** P1, P5
- **Category:** Core
- **Hypothesis:** If the shipped M16 core stays green under its Mock and example-target gates while the team measures builder-specific usability and coverage gaps, it remains a credible dogfood foundation rather than a frozen demo.
- **Confidence:** H - command history, gesture handling, undo/redo, and JSON round-trip are delivered; formal usability evidence and several power features remain future scope.
- **Investment:** 1.6 planned engineer-years in the original model; core completion is delivered, and remaining hardening should be re-estimated at the next quarterly gate.
- **Success criteria:** The 11-scenario Mock walkthrough, command-history tests, JSON golden files, and default-feature example checks remain green; every new library capability is either adopted through the coverage ledger or explicitly deferred with evidence.
- **Kill criteria:** Keep the shipped core as the supported scope if adoption evidence is weak; defer code generation and components until the disconfirming check passes.
- **Key assumption:** The existing interaction state machine can support future alignment, multi-selection, and keyboard editing without undermining the shipped command/history model; validate each extension at its own gate.

### Bet 2: One-Quarter Feature-Ingestion Pipeline

- **Pillar:** P1, P5
- **Category:** Adjacent
- **Hypothesis:** If every library capability must appear in the builder within one release quarter through a fixed five-artifact checklist, the builder will stay the canonical adopter and the pipeline will surface API gaps that specs alone miss.
- **Confidence:** H - the repo already has the components (doc-first rule in `widget-expansion-roadmap.md`, `add-widget` parity skill, Mock-first conventions); the pipeline mostly formalizes existing practice (T1).
- **Investment:** 1.5 planned engineer-years, spread across Years 1-5.
- **Success criteria:** Within one quarter of landings: new `WidgetKind`s (e.g. `Calendar`) get palette entries, scene glyphs, inspector editors, preview lowering, and Mock scenarios; editor-facing library features get adopted where they belong - `Toolbar` for chrome, `ColorDialog`/`FontDialog` for color/font properties, menu check state for View toggles, cursor styles for tools, window state for the shell, and theming/accessibility/focus APIs for canvas and chrome. Palette dragging is implemented; editor-specific drag-to-container reparenting remains distinct from operating-system file drag/drop and should receive its own evidence-backed gate.
- **Kill criteria:** If in any two consecutive quarters the pipeline backlog exceeds four quarters of work, cut the candidate list to widget-kind additions plus features the builder itself already uses, and defer the rest explicitly.
- **Key assumption:** The one-quarter SLA is affordable because library rows already carry Mock/native parity work; builder adoption is the thin layer on top.

### Bet 3: Rigorous UI/UX Quality Program

- **Pillar:** P2, P3, P4
- **Category:** Core
- **Hypothesis:** If the builder adopts the library's design tokens, accessibility model, focus/keyboard contract, and a measured review cadence - and if the canvas reaches visual truth on every native lane - then "polish" becomes demonstrable rather than claimed.
- **Confidence:** M - the library's theming, focus, and native accessibility foundations are delivered, but builder adoption and review against a formal UX standard remain future work (T6).
- **Investment:** 1.7 planned engineer-years.
- **Success criteria:** Design-token adoption across chrome and canvas with dark/light verification captures; WCAG 2.2 AA audit with zero severity-1/2 findings; keyboard-only completion of every core task; documented screen-reader scripts passing on Windows (UIA) and Linux (AT-SPI); performance budgets green (section 6); first usability study with SUS >= 80 and >= 90% core task success; visual-regression goldens for 100% of `CanvasPrimitive` variants and the editor's chrome states; the polish registry (section 6.3) fully closed or explicitly re-scoped.
- **Kill criteria:** If the Year 2 Q1 accessibility audit finds severity-1 defects that cannot be fixed within the quarter, freeze new builder features until the audit is green; accessibility debt is the one debt this plan refuses to carry.
- **Key assumption:** The Canvas API, renderer, and release contracts are documented; renderer capabilities still differ by backend. The builder must use explicit capability results and gate image parity, zoom, damage optimization, or export on measured implementation evidence.

### Bet 4: Productivity and Ecosystem (Code Export, Templates, Components)

- **Pillar:** P1, P2
- **Category:** Transformational
- **Hypothesis:** If the quality baseline holds, exporting designs as idiomatic Rust code and offering a template/ first-run gallery and a design-library (components) model will make the builder a daily-use tool for app teams, not a demo.
- **Confidence:** L - the v1 design defers code generation to v2 as a recommendation, and no adopter has yet asked for components in writing (T6). The Year 2 Q2 disconfirming check gates the heavy parts.
- **Investment:** 0.9 planned engineer-years, Years 3-4.
- **Success criteria:** Code export emits compiling `Ui`/`ui!` code for every covered capability, with golden round-trip tests (design -> code -> build in CI with default features) and explicit coverage limits; at least six first-party templates (dialog form, list-detail, settings page, calculator-style grid, data-heavy table, multi-pane layout) loadable at first run; component/symbol support (evaluate-first) has a written design, a schema migration plan, and at least one adopter before implementation.
- **Kill criteria:** Zero in-repo adopters use exported code or templates by the end of Year 3 Q2: stop codegen investment beyond a minimal export and close the components bet as not-pursuing.
- **Key assumption:** Generated code should compose existing DX surfaces (`ui!`, `Node`, routes/bindings from B-256-B-263) instead of inventing a parallel authoring style.

### Bet 5: Release Governance and Evidence

- **Pillar:** P3, P5
- **Category:** Enabler
- **Hypothesis:** A lightweight governance layer (quarterly quality report, coverage ledger, evidence requirements, migration/release notes) keeps the other four bets honest without adding process drag.
- **Confidence:** H - the repo already has release-checklists, generated galleries, and a test matrix; the ledger and report are the missing pieces (T1).
- **Investment:** 0.8 planned engineer-years.
- **Success criteria:** `docs/design/wysiwyg-coverage.md` generated and drift-checked in CI; a one-page quarterly quality report (metrics vs targets, defect burn-down, evidence links); release-checklist entries for builder artifacts; migration notes for every JSON schema change; screenshots regenerated per release lane.
- **Kill criteria:** If the report or ledger consistently lags two quarters behind reality, replace it with a checklist item rather than maintaining ceremony.
- **Key assumption:** Evidence generation can reuse the existing capture scripts and `gallery-review` skill rather than building a parallel pipeline.

### Portfolio Balance Check

| Category | Bets | Planned engineer-years | % of investment | Target range | Assessment |
|---|:---:|---:|---:|---:|---|
| Core | 2 | 3.3 | 51% | 50-70% | In range; funds completion and the permanent quality floor |
| Adjacent | 1 | 1.5 | 23% | 20-30% | In range; the ingestion pipeline is the maintenance engine |
| Transformational | 1 | 0.9 | 14% | 5-15% | In range; gated behind the Year 2 disconfirming check and kill criteria |
| Enabler | 1 | 0.8 | 12% | - | Governance rides existing tooling |
| **Total** | **5** | **6.5** | **100%** | | Requires the reference team; reduced plan drops Bet 4 first |

---

## 4. The Feature-Ingestion Pipeline

### 4.1 SLA and trigger

- **Trigger:** any merged library capability that changes what a design can contain or how it behaves (a new `WidgetKind`, a new setter/event that maps to a document property, a new platform capability the editor can surface, a new shell primitive the editor should use).
- **SLA:** builder support lands **within one quarter** of the library landing; `WidgetKind` additions target the **same release cycle** as the library change.
- **Escalation:** if a library capability is intentionally *not* adopted by the builder, the decision is recorded in the coverage ledger with a one-line reason; silence is not an option.

### 4.2 Definition of done (builder side)

| # | Artifact | Evidence |
|---|---|---|
| 1 | Palette entry (category, default size, icon role) | Mock test; screenshot |
| 2 | Scene glyph or projection rule (wireframe, placeholder, or real content) | Golden `CanvasScene` snapshot |
| 3 | Inspector mapping for every editable field (or an explicit read-only reason) | Mock scenario editing each field |
| 4 | Preview lowering (create/`set_*`/attach sequence) | L2 functional test on `Ui<MockBackend>` |
| 5 | JSON schema impact assessed (migration or no-op note) | Round-trip fixture; version note |
| 6 | Coverage-ledger row + docs table row | Generated ledger diff |
| 7 | Screenshot on every available native lane | Gallery verification pass |

### 4.3 Coverage ledger

`docs/design/wysiwyg-coverage.md` is generated from the core's support tables (palette, scene, inspector, preview) and checked by a Mock unit test in the same style as `every_widget_kind_has_a_builder` (B-015): adding a `WidgetKind` without builder support fails `cargo test` with the missing-capability names. Target: Year 1 Q4.

### 4.4 Pipeline flow

```mermaid
flowchart LR
    A[Library capability lands<br/>doc-first in widget-expansion-roadmap] --> B{Touches the document model?}
    B -- No --> C[Record in coverage ledger<br/>with reason]
    B -- Yes --> D[Palette + scene + inspector + preview]
    D --> E[Mock scenario + golden fixture]
    E --> F[JSON impact + migration note]
    F --> G[Screenshot + gallery + docs]
    G --> H[Coverage ledger green]
    H --> I[Adoption evidence in a real app<br/>or explicit deferral]
```

---

## 5. Sequencing Rationale

| Sequence | Bet | Rationale type | Counterfactual |
|:---:|---|---|---|
| 1st | M16 core hardening | Foundation for trust | The v1 core is shipped; preserving its command, preview, and Mock contracts is the prerequisite for measured quality and expansion |
| 2nd | UI/UX quality program | Foundation for trust | If quality comes later, every prototype and screenshot trains adopters to accept a substandard tool, and accessibility retrofits cost multiples |
| 3rd | Feature-ingestion pipeline | Currency and information | Without it, the builder drifts one design-doc revision behind within a year, exactly as the v1 deferred-features list predicts |
| 4th | Productivity/ecosystem | Option value | Code generation before a stable, quality-proven core exports wrong abstractions that later break adopters |
| 5th | Governance | Evidence and memory | Without a ledger and report, "polish" regresses silently; with them before the core, they measure nothing |

**Critical path:** shipped M16 core -> quality baseline (tokens/accessibility/focus adoption + verified Canvas capability behavior) -> PropertyGrid inspector migration at its advanced-controls gate -> automation of the feature-ingestion pipeline -> code-export gate.

**Information gates:** The Year 1 heuristic review and the Year 2 usability study decide whether the quality targets are calibrated to reality. The Year 2 Q2 disconfirming check decides whether Bet 4 proceeds. The PropertyGrid alpha (Y1 Q3 in the advanced-controls plan) provides the inspector adapter's second implementation, proving the document model survives both inspector styles.

### Five-year outcome map

| Year | Dates | Primary outcome | Release gate |
|---|---|---|---|
| Year 1 | 2026-10-01 to 2027-09-30 | Harden the shipped M16 core; adopt the quality baseline (tokens, accessibility, focus, dark mode); coverage ledger live; heuristic review #1 | Mock walkthrough and example-target tests green; ledger drift check in CI; UX baseline report published |
| Year 2 | 2027-10-01 to 2028-09-30 | Ingestion pipeline at scale; cross-backend Canvas image parity and editor zoom/pan; measure diffed preview updates; keyboard-complete editing; usability study #1 | Every palette kind covered in scene/inspector/preview; SUS >= 80; 100% of core tasks keyboard-only; performance budgets green |
| Year 3 | 2028-10-01 to 2029-09-30 | PropertyGrid inspector migration complete; accessibility audit #1 clean; code-export alpha | Inspector has zero app-local per-field controls; WCAG 2.2 AA audit with zero severity-1/2 findings; exported code compiles in CI |
| Year 4 | 2029-10-01 to 2030-09-30 | Code-export beta and templates; components decision; StyledText code pane evaluation; localization of editor UI | Two in-repo adopters use an exported artifact or template; export coverage >= portable set with typed exclusions; SUS held at target |
| Year 5 | 2030-10-01 to 2031-09-30 | Stabilization, GA-quality evidence, migration and support docs | All quality metrics green for two consecutive quarters; ledger contains zero unexplained gaps; release checklist complete |

---

## 6. UI/UX Quality Program (Rigorous Polish)

### 6.1 Quality rubric

| Area | What "polished" means | Primary evidence |
|---|---|---|
| Interaction integrity | Every edit is undoable and coalesces sensibly; snapping and guides are predictable; selections never alias stale nodes; drag thresholds feel deliberate | Mock scenarios on the interaction state machine; golden history assertions |
| Visual system | One token set drives colors, spacing, and typography across chrome and canvas; dark/light are first-class; HiDPI is verified, not assumed; iconography comes from the shared art provider | Theme captures; contrast checks; screenshot review per lane |
| Accessibility | WCAG 2.2 AA; 100% keyboard-only core tasks; documented screen-reader scripts; visible focus; target sizes >= 24x24 logical px for controls; canvas announces focused node and rectangle | Accessibility audit; screen-reader scripts; keyboard-only test script |
| Performance | Pan/zoom stays interactive; large documents open and save within budget; background work never blocks the loop | Benchmarks on the reference document sizes; profiler captures |
| Reliability | Autosave/recovery; typed error dialogs with valid paths; schema migrations never open lossily; crash-test recovery | Kill-tests; migration fixtures; error-path Mock scenarios |
| Usability evidence | Task-based testing with real newcomers; heuristic review every quarter until Year 3, then semi-annual; defect severity taxonomy | Study reports; SUS/UMUX-Lite scores; review records |
| Documentation and onboarding | A newcomer can produce a first design from the tutorial in <= 10 minutes; templates demonstrate structure; tooltips carry shortcuts; empty states explain the next action | Tutorial smoke; timed onboarding test |
| Content and i18n | Interface copy follows a short style rule; editor UI can adopt the localization API (B-184) when it is prioritized | Copy review; localization spike |

### 6.2 Quality metrics and targets

| Metric | Target | Method | When measured |
|---|---|---|---|
| SUS (core task set) | >= 80 | Moderated study, N >= 5 per round | Year 2 and annually |
| Core task success | >= 90% without assistance | Same study; tasks: create, place, move, resize, reparent, style, save, export | Year 2 and annually |
| Keyboard-only task completion | 100% of core tasks | Scripted keyboard run per release | Every quarter from Year 1 Q4 |
| Accessibility findings | Zero severity-1/2; <= 2 severity-3 | WCAG 2.2 AA audit + screen-reader scripts | Year 2 Q1, then annually |
| Pan/zoom frame rate | >= 60 fps at 2,000 nodes; >= 30 fps at 10,000 nodes | Reference document benchmark on documented hardware | Every quarter from Year 2 |
| Open/save budget | 10,000-node JSON open <= 1 s; save off-thread without visible stall | Benchmark harness | Every quarter from Year 2 |
| Undo latency | <= 50 ms for move/resize/property commands | Benchmark | Year 2 onward |
| Visual regression | 100% of `CanvasPrimitive` variants + chrome states have goldens; zero unreviewed diffs | Golden suite + gallery review | Every release |
| Defect budget at release | 0 open severity-4; <= 2 severity-3 with dates | Heuristic review burn-down | Every release |
| Recovery | Autosave recovers 100% of committed edits in kill-tests | Fault-injection scenario | Year 2 onward |

Severity taxonomy (Nielsen-derived): 1 = cosmetic; 2 = minor friction/workaround; 3 = major task failure or accessibility barrier; 4 = catastrophe/data loss. Severity-4 defects stop releases; severity-3 requires an owner and a date.

### 6.3 Polish registry (current gaps with owning rows)

The September Win32 pane-layout, themed-label, and stale-gallery findings are
resolved in the archived completion evidence; none remains an active builder
defect. The live Canvas gaps below are strategic implementation work, not open
archive rows.

| Area | Current state | Target | Owning row(s) |
|---|---|---|---|
| Canvas capability parity | Text renders; images render on Cocoa and return typed capability errors on GTK4/Win32; the builder has no zoom/pan; Canvas damage optimization and export are not implemented | Add per-lane image support and editor zoom/pan when prioritized; measure before adding damage optimization or export; keep unsupported paths explicit | No active implementation row; re-evaluate at a quarterly gate |
| Toolbar | Hand-rolled horizontal `Container` | Shared `Toolbar` with icons/text/separators | B-098, B-099 |
| Property editors | Text inputs/checkboxes per field, hand-wired | PropertyGrid editors (color, date, choice, numeric) | B-071-B-076 |
| Menus | View toggles without check state | Checkable/radio items + enabled states | B-278 |
| Cursors | Arrow only (except Win32 LinkLabel hand) | Tool-specific cursors via shared API | B-275 |
| Window state / recent files | Fixed size, no persistence | State restore, recent designs, dirty-guard on exit | B-269, B-278 |
| Grid/snap/guides polish | 8 px grid, basic snapping | Guides, alignment/distribute actions, measurement feedback | new rows at claim time (section 13) |
| Preview refresh | Full rebuild on demand | Auto-refresh with diffed `set_*` operations | design doc v2 item; schedule Year 2 |
| Empty/loading/error states | Partial (status bar) | First-run templates, progress for large loads, typed recovery dialogs | B-276, new rows at claim time |
| Focus/keyboard/IME | Library landed (B-223-B-226); editor adoption incomplete | Full keyboard map, tab order, IME-safe text editing | B-223-B-228 + builder adoption |
| Localization | Editor UI is English-only | Adopt i18n catalog (B-184) when prioritized | new row at claim time |
| Dark mode | Library landed (B-229-B-232) | Editor chrome + canvas render correctly in both modes | B-230 + builder adoption |

---

## 7. Capability Manifests

### 7.1 Builder feature groups (WYS-F)

| ID | Capability group | Minimum outcome | Target |
|---|---|---|---|
| F1 | Canvas interaction core | Place, select, multi-select (Shift+click), move, resize, reparent (cut/paste + tree reorder in v1; drag-onto-container at M13), snap, threshold, nudge, z-order | Y1 |
| F2 | Palette and placement | All placeable kinds, categories, defaults, drag-to-place where DnD lands, keyboard placement | Y1-Y2 |
| F3 | Inspector coverage | Every editable `WidgetSpec` field mapped; multi-select common fields; validation mirroring `GuiError` semantics; PropertyGrid swap | Y2-Y3 |
| F4 | Document model and JSON | Versioned schema, migrations, structural invariants, 10k-node cap, golden fixtures | Y1 |
| F5 | Preview pipeline | Mock + native application of the same op list; auto-refresh with diffed updates; preview error surfacing | Y2 |
| F6 | Code export | Compiling `Ui`/`ui!` code for the covered set; golden round-trip tests; coverage limits documented | Y3-Y4 |
| F7 | Templates and onboarding | First-run gallery (six templates), tutorial path, in-app hints | Y3 |
| F8 | Components and libraries | Evaluated symbol/component model with schema plan and adopter gate | Y4 (gated) |
| F9 | Asset registry | Images, fonts, icons with typed resources, missing-asset reporting, export embedding rules | Y3 |
| F10 | Data, events, and sample content | Sample data sets for tables/lists, event wiring preview, generated mock content | Y3 |
| F11 | Workspace and persistence | Multi-document tabs (v2 per design), window state, recent files, autosave/recovery | Y3-Y4 |
| F12 | Coverage ledger and drift check | Generated coverage doc + failing Mock test on drift | Y1 |

### 7.2 UX quality groups (WYS-UX)

| ID | Capability group | Minimum outcome | Target |
|---|---|---|---|
| UX1 | Interaction integrity | Undo/redo/coalescing/goldens; no aliasing; predictable snapping | Y1 |
| UX2 | Visual system | Token-driven chrome + canvas; dark/light; HiDPI verified; icon system | Y1-Y2 |
| UX3 | Accessibility | WCAG 2.2 AA; keyboard-only parity; screen-reader scripts; contrast; target sizes | Y2 |
| UX4 | Performance | Pan/zoom, open/save, undo budgets on reference documents | Y2 |
| UX5 | Resilience and recovery | Autosave, kill-test recovery, typed error dialogs, migration safety | Y2 |
| UX6 | Usability evidence | Heuristic reviews, task studies, SUS/UMUX-Lite, defect taxonomy | Y1 baseline; ongoing |
| UX7 | Onboarding and docs | Templates, tutorial <= 10 min, tooltips with shortcuts, empty states | Y2-Y3 |
| UX8 | Content and i18n | Copy standards; editor localization path | Y4 |

---

## 8. Quarterly Gates

Quarters are program-relative: Year 1 Q1 is October-December 2026; Year 5 Q4 is July-September 2031. Each gate lists the pass condition, the adaptation trigger, and the kill/defer rule.

| Quarter | Primary focus | Gate criteria (pass/fail) | Adaptation trigger | Kill or defer criterion |
|---|---|---|---|---|
| Y1 Q1 | Core quality baseline | Verify the shipped Mock walkthrough and example-target tests; start quality-baseline intake (tokens/accessibility/focus adoption plan) | Core scenario regressions or gaps in the source review | File evidence-backed follow-up work and re-sequence before expanding scope |
| Y1 Q2 | Interaction completeness | Snap/threshold/multi-select/undo scenarios green in Mock; preview pipeline asserts on `Ui<MockBackend>` | State machine requires redesign | Split the redesign into its own row rather than silently expanding |
| Y1 Q3 | Quality baseline | Chrome + canvas use theme tokens in both modes; focus order and keyboard map drafted; coverage ledger generated | Token adoption exposes library gaps | File library gaps; do not fork styling per example |
| Y1 Q4 | First quality report | Heuristic review #1 with burn-down; keyboard-only script v1; ledger drift check green in CI | Review finds > 2 severity-3 findings | Freeze new palette features until severity-3s have owners and dates |
| Y2 Q1 | Accessibility conformance | WCAG 2.2 AA audit; screen-reader scripts pass on Windows + Linux lanes | Severity-1/2 findings | Freeze features until green (quality contract) |
| Y2 Q2 | Disconfirming check | Two in-repo adopters use a builder artifact; every palette kind covered; usability study #1 | Fewer than two adopters | Defer Bet 4 (codegen/components) to a re-evaluation |
| Y2 Q3 | Canvas visual truth | Cross-backend image capability and editor zoom/pan evaluated; GTK truth fixes and native paint evidence retained; profile before damage optimization | Adopted Canvas implementation work slips > 1 quarter | Keep typed fallbacks; do not emulate rendering in the editor |
| Y2 Q4 | Preview and performance | Measure the shipped diffed preview refresh and establish performance budgets | Budget misses on two native backends | Narrow the reference document sizes honestly rather than hiding misses |
| Y3 Q1 | Inspector migration | PropertyGrid swap behind the adapter; zero app-local per-field controls | PropertyGrid alpha slips | Keep the hand-built inspector as the documented interim; re-gate |
| Y3 Q2 | Code-export alpha | Export for F1-F5 coverage compiles in CI; round-trip goldens | Generated code needs unsafe or OS branches | Stop alpha and narrow the export to the proven subset |
| Y3 Q3 | Templates and onboarding | Six templates load; tutorial timed <= 10 min | Template maintenance exceeds value | Ship three curated templates instead of six |
| Y3 Q4 | Evidence year | Full metric table green for one quarter; SUS held; defect budget honored | Two consecutive metric misses | Convene a scope review before adding any Bet 4 feature |
| Y4 Q1 | Export beta and components decision | Beta export coverage documented; components design recorded with adopter gate | No adopter for components | Close components as not-pursuing |
| Y4 Q2 | StyledText integration evaluation | Code pane design evaluated on B-077-B-083 semantics (no raw engine access) | StyledText slips | Defer the pane; export remains text-output only |
| Y4 Q3 | Ecosystem adoption | Two adopters use exports/templates in real app paths; docs and migration notes current | Adopters stall | Maintenance mode for export; no new breadth |
| Y4 Q4 | Pre-GA hardening | Crash/recovery, kill-tests, long-document soaks pass | Recovery design requires rework | No GA claim without recovery |
| Y5 Q1 | Localization and content | i18n spike or adoption decision recorded; copy standards applied | i18n competes with GA evidence | Defer i18n to post-horizon |
| Y5 Q2 | GA evidence I | All WYS-F and WYS-UX groups at or above target for one quarter | Any severity-1 a11y or data-loss defect | Release blocked until fixed |
| Y5 Q3 | GA evidence II | Second consecutive green quarter; ledger zero unexplained gaps | Regression in a previous group | Re-open the specific group; GA waits |
| Y5 Q4 | GA decision | Quality contract satisfied end to end; migration/support docs published | Final audit gap | Ship only the green scope; document exclusions |

**Replanning protocol:** Monthly confidence updates; quarterly continue/pivot/defer decisions. The Year 2 Q2 disconfirming check and any accessibility severity-1 finding trigger immediate reviews. Never fill a slipped quarter by consuming the 20% reactive reserve.

---

## 9. Capacity Model

The reference team is **2.0 engineering FTE on builder work plus 0.5 FTE design/UX review and a part-time accessibility reviewer**, additive to other programs. At 70% planned capacity over five years: 2.0 x 5 x 0.70 = **7.0 planned engineer-years available**; the plan needs **6.5**, leaving 0.5 for program-level contingency inside builder scope. Reactive and exploration capacity remain 30% and are not scheduled into bets.

**Original baseline:** the PRD's one engineer plus part-time reviewer was estimated to supply 3.5 planned engineer-years if fully dedicated to this plan, versus the original 6.5-year full-scope estimate. These figures include M16 core work since delivered and are not a current remaining-work forecast; re-estimate capacity at the next review.

### Per-bet allocation

| Bet | Planned eng-years | Design/UX support | Accessibility support | Dependencies |
|---|---:|---:|---:|---|
| M16 core hardening and adoption | 1.6 (original estimate; core completion delivered) | 0.1 FTE in Y1 | Consultation | Shipped core, design doc r5, existing Canvas/events APIs; rebaseline remaining effort |
| Feature-ingestion pipeline | 1.5 | 0.1 FTE ongoing | As adopted | Library rows across widget/CAP programs |
| UX quality program | 1.7 | 0.3 FTE Y1-Y3 | 0.1 FTE at audit gates | Delivered theming, accessibility, and focus APIs; current Canvas capability profile and builder adoption |
| Productivity/ecosystem | 0.9 | 0.1 FTE Y3-Y4 | Consultation | Stable core + quality baseline + DX B-256-B-263 |
| Release governance | 0.8 | - | - | Gallery/test tooling that already exists |
| **Total** | **6.5** | **Within 0.5 FTE** | **Within reviewer time** | |

### Annual allocation

| Year | Core | Ingestion | Quality | Productivity | Governance | Total planned FTE |
|---|---:|---:|---:|---:|---:|---:|
| Year 1 | 1.0 | 0.2 | 0.5 | 0.0 | 0.0 | 1.7 |
| Year 2 | 0.3 | 0.5 | 0.4 | 0.3 | 0.0 | 1.5 |
| Year 3 | 0.3 | 0.4 | 0.4 | 0.2 | 0.2 | 1.5 |
| Year 4 | 0.0 | 0.4 | 0.2 | 0.4 | 0.2 | 1.2 |
| Year 5 | 0.0 | 0.0 | 0.2 | 0.0 | 0.4 | 0.6 |

Row totals (1.7 + 1.5 + 1.5 + 1.2 + 0.6) and column totals (1.6 + 1.5 + 1.7 + 0.9 + 0.8) both equal 6.5 planned engineer-years; the ramp reflects the Year 1-2 build-up and the Year 4-5 taper into maintenance.

**Ownership:** one builder owner (core + pipeline), one quality/design-system owner (metrics, a11y, reviews, evidence), with the release/integration owner from W0 absorbing governance. Without a named quality owner, Bet 3 silently degrades into taste-based fixes.

**Non-double-count rule:** PropertyGrid, StyledText, Canvas drawing-engine, native accessibility/theming mappings, and mobile work are costed in their own programs. This plan costs only builder-side adoption (palette/scene/inspector/preview scenarios, chrome, UX, evidence). Any row that would appear in both plans must be assigned to exactly one at the quarterly gate.

---

## 10. What We Are NOT Doing

| # | Item | Category | Why not | What we lose | Reconsider if |
|---|---|---|---|---|---|
| 1 | Web-hosted or cloud editor; collaboration | Declined | `prd.md` explicitly excludes a cloud/web editor; the value is local, native, dogfood-first | Browser access, multiplayer design sessions | Product scope formally changes |
| 2 | Custom-drawn replacement widget set for fidelity | Declined | The v1 design's non-goal stands: wireframes on canvas, fidelity from the live preview; a second rendering system doubles the truth surface | Pixel-identical in-canvas previews | The completed Canvas API and renderer contracts define the shared native-rendering boundary without requiring a second widget system |
| 3 | Code generation before the disconfirming check | Deferred | Exporting abstractions before adopters exist risks publishing the wrong contract | Earlier positioning as a "low-code" tool | Y2 Q2 check passes and Y3 gates hold |
| 4 | Component/symbol system without an adopter | Deferred | Schema and UX cost is high; no evidence of demand yet | Faster reuse for large designs | A funded adopter commits to using it and the schema migration plan is approved |
| 5 | Raw StyledText engine access for a code pane | Declined | The advanced-controls plan forbids exposing raw Scintilla surface; the pane will consume the bounded API only | Engine-level editor tricks | Never through the portable API; native extension tier only |
| 6 | Mobile document profiles in this horizon | Deferred | Mobile is a separate v2+ program; its plans explicitly forbid mixing into desktop v1 | Design targets for Android/iOS | The mobile program reaches its profile-1.0 decision and requests a builder profile |
| 7 | Telemetry for usability measurement | Declined | Zero-telemetry positioning (EULA draft, brand guidelines); measurement stays local and study-based | Passive funnel data | An explicit opt-in model with adopters is designed and approved |
| 8 | Per-backend workarounds inside the editor example | Declined | `AGENTS.md` forbids platform code in examples; all platform behavior lives in the library with parity | Shortcut fixes | Never - file a library gap instead |

---

## 11. Strategic Tensions

| Tension | Bet A | Bet B | Type | Resolution | What we lose |
|---|---|---|---|---|---|
| Currency vs stability | Permanent pipeline (one-quarter SLA) | Stable core and low churn | Timing | Freeze the document schema per year; currency applies to features, not schema churn | Constant small integration work even in "stable" periods |
| Builder as flagship vs builder as product | Dogfood and demonstrate | Ship power features to users | Strategic | Flagship status funds the quality bar; power features stay gated on evidence | The simplest possible feature roadmap |
| Native controls vs custom interaction feel | Platform conventions (GTK/Win32/Cocoa look) | A distinctive, consistent tooling feel | Platform | Own layout, keyboard map, and content; delegate widget rendering to native controls | Pixel-identical look across OSes |
| Measured quality vs delivery pace | Audits, studies, budgets | More features per year | Resource | Quality gates are non-negotiable; scope flexes instead | Faster visible progress |
| PropertyGrid dependency vs inspector independence | Shared PropertyGrid | Hand-built inspector today | Dependency | Adapter layer keeps both viable; the swap is a gate, not a rewrite | Duplicated inspector code until Y3 |

**Strategic debt created:** the hand-built inspector persists until the PropertyGrid swap (acceptable, adapter-isolated); the scene glyphs stay wireframe until the Canvas program lands real primitives (acceptable, typed); GTK/macOS runtime evidence lanes remain CI-gated from a Windows host (tracked, not hidden).

---

## 12. Risks

| Risk | Likelihood | Impact | Mitigation | Trigger to act |
|---|---|---|---|---|
| The shipped core regresses against its acceptance scenarios | M | H | Keep the Mock walkthrough and example-target tests in the quality gate | Any acceptance scenario fails |
| Builder drifts behind the library | M | H | One-quarter SLA + generated coverage ledger with a failing Mock test | A `WidgetKind` without coverage for a full quarter |
| Future Canvas renderer work slips, blocking planned visual features | M | H | Preserve typed fallbacks and sequence dependent quality gates after implementation | An adopted Canvas implementation milestone slips one quarter |
| Accessibility retrofit proves expensive | L-M | H | Adopt the landed library model early; freeze features at any severity-1 finding | Audit finding at any gate |
| Capacity never reaches reference team | M | H | Reduced plan: core + ingestion + quality baseline only; drop Bet 4 first | Capacity below 1.5 FTE for two consecutive quarters |
| Quality metrics become ceremony | M | M | Reuse existing capture/gallery tooling; kill the report before letting it lag | Report lags reality by two quarters |
| Scope creep via "small" power features | M | M | Kill criteria per bet; new rows require a quarterly gate decision | A feature lands outside the manifest |
| External evidence of demand never materializes | M | M | Year 2 Q2 disconfirming check; internal adoption is the primary evidence source | Check fails |

---

## 13. Follow-up Rows

Filed 2026-09-13 at user request: the program epic is **B-292**, and these follow-ups are **B-293-B-302** (`PLAN-002`-`PLAN-011`). The list is retained here as the rationale summary.

1. B-293 (`PLAN-002`) - snap guides, alignment/distribute, measurement feedback in `interaction.rs`, plus marquee selection as a post-v1 interaction extension.
2. B-294 (`PLAN-003`) - autosave/journal + recovery UI in the editor shell. **Landed 2026-09-24**: versioned journal (`examples/common/wysiwyg_editor/journal.rs`) with atomic last-good writes, at-rest flushing, the launch Recover/Discard/Later prompt, the dirty guard on New/Open/Exit, and five kill-test scenarios in `mock_wysiwyg_editor` (16 → 21); the work also exposed and fixed the sibling-`z` save regression (two placements shared `z: 0`, failing validation on save).
3. B-295 (`PLAN-004`) - preview auto-refresh via diffed `set_*` operations (design doc v2 item).
4. B-296 (`PLAN-005`) - multi-document tabs + recent design list (design doc v2 item).
5. B-297 (`PLAN-006`) - `docs/design/wysiwyg-coverage.md` generator + drift test (P1).
6. B-298 (`PLAN-007`) - code-export skeleton behind the Bet 4 gate (gated on the Year 2 Q2 disconfirming check).
7. B-299 (`PLAN-008`) - first-run template/onboarding gallery.
8. B-300 (`PLAN-009`) - component/symbol design spike (gated on the adopter check).
9. B-301 (`PLAN-010`) - editor UI localization adoption (B-184 consumer row).
10. B-302 (`PLAN-011`) - builder screenshot lanes in the release checklist and gallery review.

The epic closes only when the WYS-F and WYS-UX groups are green per the quarterly gates.

---

## 14. Adversarial Self-Critique

**Weakness 1: The builder may be a demo wearing a roadmap.** GH-035 is a developer-experience story, not a paid product; if internal adopters never consume designs, the quality program is polish for its own sake. The Year 2 Q2 disconfirming check is the honest test, and Bet 4 is already gated on it.

**Weakness 2: The plan inherits dependencies it does not control.** PropertyGrid, the Canvas program, DnD, and the native evidence lanes all sit in other programs. The plan mitigates with adapters and typed fallbacks, but a two-quarter Canvas slip still degrades Bet 3's visual-truth gate.

**Weakness 3: Quality metrics can be gamed or diluted.** SUS from an N=5 study is directional, not statistical. The plan pairs self-reported scores with behavioral measures (keyboard-only completion, task success, performance budgets) and treats all of them as gates rather than dashboards.

**Weakness 4: The one-quarter SLA may be the wrong number.** It is a discipline device, not a law of nature; large capabilities (components, codegen) legitimately take longer. The resolution is explicit scope tiers and deferral records, not silent slippage.

---

## 15. Assumption Registry

| # | Assumption | Bets | Confidence | Evidence | What would invalidate it |
|---|---|---|:---:|---|---|
| 1 | The v1 design contract (M16) remains the right baseline | All | H | Design doc r5 reviewed; B-057-B-060 shipped against it (T1) | A fundamental architecture change is approved |
| 2 | At least two in-repo apps will consume builder artifacts | 2, 4 | M | Internal dogfood patterns and PRD reuse (T1); no written commitments yet | Year 2 Q2 check fails |
| 3 | Library programs (PropertyGrid, Canvas, a11y, theming) deliver within a quarter of their gates | 2, 3 | M | Their plans and backlog rows are active and detailed (T1) | Two consecutive quarterly slips |
| 4 | Mock-first editing keeps the builder testable without a display | All | H | 11-scenario walkthrough runs with default features (T1) | Interaction semantics that cannot be modeled on Mock |
| 5 | WCAG 2.2 AA is achievable with the landed accessibility/focus model | 3 | M | B-204/B-223 landed; native application in progress (T1) | Platform APIs cannot expose required semantics |
| 6 | Code export can compose `ui!`/DX surfaces without a new authoring style | 4 | L | DX research proposes the staged surfaces (T1) | Generated code requires macros that do not exist |

---

## 16. Revision Triggers

| Trigger | Re-assess | Timeline |
|---|---|---|
| A builder core acceptance criterion regresses or remains unmet beyond one sprint | Core bet scope, sequence, and the Y1 gates | Immediate |
| Accessibility audit finds a severity-1 defect | Feature freeze and Bet 3 plan | Immediate |
| Canvas program slips more than one quarter | Bet 3 visual-truth gates and Bet 1 preview work | Next monthly review |
| Year 2 Q2 disconfirming check fails | Bet 4 scope (codegen/components) and external framing | Immediate |
| Capacity below 1.5 FTE for two quarters | Activate the reduced plan (drop Bet 4, freeze breadth) | At the quarterly gate |
| PropertyGrid GA slips past Y3 Q4 | Inspector migration gate and Bet 3 sequence | Next quarterly gate |
| Two consecutive metric misses | Quality targets (calibrate), not the gates themselves | Immediate review |

---

## Sources

### Repository evidence

- [PRD](../../prd.md): GH-035 acceptance criteria, Phase 3 sequencing, capacity note, non-goals - T1 internal source, reviewed 2026-09-13.
- [WYSIWYG Editor Design](../design/wysiwyg-editor-design.md): architecture, interaction contract, JSON schema, testing strategy, v2 open questions - T1 baseline, reviewed 2026-09-13.
- [Backlog](../backlog.md) and [backlog archive](../archive/backlog-archive.md): active work remains in the backlog; completed B-056, B-118-B-131, and B-252-B-254 history is in the archive. The 2026-10-02 review found no active builder-specific row for those completed items.
- [Advanced Controls Five-Year Plan](advanced-controls-five-year-plan.md): PropertyGrid migration gate, capability manifests, capacity conventions - T1 companion strategy, reviewed 2026-09-13.
- [Five-Year Concurrent Execution Plan](five-year-concurrent-execution-plan.md): W4 adopter lane, file ownership, sprint shape - T1 execution model, reviewed 2026-09-13.
- [Product Improvements Roadmap](product-improvements-roadmap.md): M8-M16 milestone context and Phase 3 execution order - T1, reviewed 2026-10-02.
- [Widget Expansion Roadmap](widget-expansion-roadmap.md): doc-first rule and WYSIWYG support section - T1, reviewed 2026-09-13.
- [Testing Matrix](../quality/testing-matrix.md), [Test Plan](../quality/test-plan.md), [Backend Development](../guides/backend-development.md) - T1 verification lanes and conventions, reviewed 2026-09-13.
- `examples/common/wysiwyg_editor/`, `examples/gui_wysiwyg_editor.rs`, `examples/mock_wysiwyg_editor.rs` - T1 implementation and current preview/interaction behavior, reviewed 2026-10-02.
- [Gallery Review skill](../../.github/skills/gallery-review/SKILL.md), [Add Widget skill](../../.github/skills/add-widget/SKILL.md) - T1 quality/pipeline tooling, reviewed 2026-09-13.

### External references

- Nielsen, J. "10 Usability Heuristics for User Interface Design" (1994, revised 2020) and severity-rating practice - T3 framework reference, reviewed 2026-09-13.
- ISO 9241-210:2019, human-centred design for interactive systems - T3 framework reference.
- W3C, "Web Content Accessibility Guidelines (WCAG) 2.2" (including target size and focus appearance criteria) - T3 framework reference.
- Brooke, J. "SUS: A quick and dirty usability scale" (1996); Lewis, J. "UMUX-Lite" - T3 measurement references.
- W3C Design Tokens Community Group format and 8-pt spacing practice - T3 design-system references.
- Platform human interface guidance (Microsoft Fluent/Windows UX, GNOME HIG, Apple HIG) - T3 convention references for chrome behavior.

### Confidence tags

- **H:** based on direct repository evidence (code, tests, shipped rows).
- **M:** based on active in-repo plans with dependencies that can slip.
- **L:** based on inference or unvalidated demand (the disconfirming checks target these).

---

*This plan is a strategy companion, not a commitment. Each capability group lands only when its gate passes, and the disconfirming checks exist precisely so this document can be revised in public rather than defended past its evidence.*
