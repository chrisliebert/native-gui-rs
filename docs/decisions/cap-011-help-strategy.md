# CAP-011 decision: content viewing and help strategy

- **Backlog row:** B-164 (CAP-011), lane L12 of the 2026-09-25 wave
- **Status:** decision recorded 2026-09-25 - **two-tier strategy**: a bounded, typed help/content
  viewer composed from existing primitives (no engine, no new `WidgetKind` in v0), plus the
  already-gated optional WebView program as the HTML-class complement. Arbitrary HTML never
  becomes a baseline dependency, never enters list/grid cells, and no bespoke HTML engine is
  built.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`help`, `html`, `htlbox`, `vscroll` rows),
  `docs/roadmaps/advanced-controls-five-year-plan.md` (Bet 4, W1-W12), `docs/backlog.md` (B-084-B-090,
  B-125, B-126, B-128, B-149, B-170), `docs/roadmaps/widget-expansion-roadmap.md`,
  `docs/roadmaps/product-improvements-roadmap.md`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`,
  `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/routes.rs`, `docs/reference/widget-reference.md`, example sources.

## 1. Problem statement

The wxWidgets `help`, `html`, and `htlbox` families describe a help controller, an HTML
component with *virtual pages* and archives, and HTML-rendered list rows. The audit keeps all
three **API first** with one shared entry condition (B-164): *"Uses optional WebView or typed
renderers; no baseline HTML engine"*, and for rows: *"Prefer typed rich cells/renderers; do not
make arbitrary HTML a baseline list dependency."*

This row must decide: how does the library deliver in-app help and content viewing - a typed
renderer path, the optional WebView path, or both - and what is the smallest bounded delivery
that can honestly ship without dragging an HTML engine, network stack, or scripting sandbox into
the baseline crate?

## 2. Evidence from the current codebase

**Nothing HTML-class exists today, and nothing should be faked.**

- Source audit (as re-verified 2026-09-25): no WebView hosting, no HTML parser/renderer, no
  `ContentSource`/viewer abstraction in `src/` or `apps/native-gui-examples/examples/`. The previous row note stands:
  *"no WebView or typed rich-cell renderer is currently present in source."*
- Content surfaces today are plain text: `Label`, `TextArea` (plain text; read-only mode is a
  known `text`-family gap), tooltips (`Ui::set_tooltip`), `AlertDialog`/confirm dialogs
  (`Ui::show_confirm_dialog`, B-032), menus, and `LinkLabel` with the cross-backend
  `UiEvent::LinkActivated { widget_id, url }` (`crates/native-gui-core/src/events.rs`; producers in Mock, GTK, Cocoa,
  Win32 backends).
- Several examples already need a help surface but make do: `gui_calculator`, `gui_file_manager`,
  `gui_photo_gallery`, and `gui_paint` wire a Help menu with an **About** action only
  (message-style), confirming real but currently shallow demand.
- Typed assets exist to build on: stock icons (`IconRole::Help`, `crates/native-gui-core/src/artprov.rs`; art provider
  shipped under B-232), typed image resources (B-125), Canvas text layout (B-126, planned),
  export (B-128, planned), UI-thread proxy for async sources (B-149, shipped), and typed event
  routing for viewer navigation (`Routes<M>`, `crates/native-gui-core/src/routes.rs`, DX-004).
- Collection renderers are single-strings per row: `WidgetProperty::DataListItems`
  (`DataList`, `ListView`) and `DataGrid` rows carry text plus limited per-column formatting;
  there is no cell renderer protocol, and the `vscroll` audit row already says virtualization
  work "should evolve data widgets, not spawn a special example API."
- The optional WebView program is a **separate, fully specified, gated** effort: groups W1-W12
  with its own entry gate (B-085: three written adopter use cases, "no webview shell"
  positioning, threat model, provider embeds, default-deny policy) and kill criteria in
  `docs/roadmaps/advanced-controls-five-year-plan.md` (Bet 4). Its success criteria already name a
  "documentation-browser" example - i.e. help/content viewing is one of WebView's intended
  adoption scenarios, not a reason to front-run it.
- Document printing for help/content is owned by CAP-017 (B-170, gated on B-128); its row
  already covers the "HTML-printing scenarios". Nothing here may duplicate it.

## 3. Options and trade-offs

| Option | What it means | Trade-offs |
|---|---|---|
| **A. Baseline HTML engine** | Add an HTML parser/renderer to the default crate; help content is HTML everywhere. | Contradicts the project position ("no webview shell"; native controls), adds a parser + CSS + layout substrate with no owner, guarantees cross-platform drift, and would silently become an HTML rendering commitment. The audit explicitly forbids it. Rejected. |
| **B. Typed content viewer composed from primitives (recommended v0)** | A shared-core content model with a small typed block set (heading, paragraph, bullet list, code block, image, link, separator), a `ContentSource` pattern for paged/virtual sources, and a viewer assembled from existing widgets (`Container` scroll, `Label`, `Image`, `LinkLabel`, `TextArea`) with `Routes`-based navigation. No new `WidgetKind` in v0. | Bounded and honest: uses only shipped/committed primitives, works on Mock + all native backends by construction, no dependency growth. Costs: fidelity is deliberately limited (no CSS, no embedded HTML), long-paragraph wrapping/typography needs care, and it will not satisfy HTML-shaped content. Adopters who need HTML wait for Tier 2 or use WebView externally. |
| **C. WebView first / WebView only** | Decline typed content; direct all help/content to the optional WebView when B-084-B-090 lands. | Cannot be the primary answer today: the WebView entry gate (B-085) may fail (fewer than three adopters, no maintainer, policy gaps), and default-feature purity means HTML help would be unavailable in many builds. Heavy for plain-text/structured help; a documentation page set rarely needs a browser engine. Rejected as the sole strategy - kept as the gated complement. |
| **D. No viewer; About boxes + external browser links** | Status quo: `LinkLabel`/`LinkActivated` opens system browser; in-app help stays message-level. | Zero cost and truthful, but fails the audit's `help`/`htlbox` families outright and leaves everyday desktop expectations (F1, contents/back buttons, offline topics) unmet. Acceptable only as the interim state if Tier 1 is not funded. |

## 4. Recommendation

**Option B as the committed bounded path; Option C strictly as the already-gated complement.**

1. **Tier 1 - typed help/content viewer v0 (bounded delivery, no engine).** Define the viewer as
   a *shared-core pattern plus example pair*, not a widget family: a typed `HelpContent` block
   model, a `ContentSource` trait (page id -> metadata -> typed blocks; optional lazy/async fetch
   through `UiProxy` B-149), navigation history (back/forward/home), and a widget-graph
   composition using `Container` (scroll) + `Label` + `Image` + `LinkLabel` + `TextArea`, with
   `Routes` mapping link activations and menu commands to viewer actions. Works headless on Mock
   (CI oracle) and natively on GTK/Win32; Cocoa renders through the same composition once its
   lane runs.
2. **Tier 2 - optional WebView hosted HTML source (unchanged program).** If and only if
   B-084-B-090 passes its entry gate, an `HtmlSource`-style `ContentSource` backed by the
   optional WebView becomes an *available alternative source type* for HTML-shaped content
   (including the plan's documentation-browser scenario). This decision adds no WebView scope,
   no dependency, and no schedule change; if the gate fails, HTML-class content stays external
   to the library.
3. **Rich list rows (`htlbox`): explicitly not in scope.** No HTML, markup, or rich-content
   protocol in list/grid cells. Only typed, strictly-limited row extensions (e.g. secondary text
   or icon affordances) may be proposed later, each behind a concrete adopter and a new row;
   current single-string row contracts stay as they are.
4. **Virtual content sources: owned by the viewer's shared core, not the widget layer.** Page
   paging/lazy loading is a `ContentSource` responsibility with an async path via the shipped
   `UiProxy`; the viewer must prove bounded memory on a generated large source in the Mock lane
   (e.g. tens of thousands of synthesized pages, navigate + jump without preloading all).
5. **Printing stays delegated** to CAP-017 (B-170) / export (B-128). The viewer neither plans
   nor promises pagination; adopters needing printed help use the B-170 capability when it
   lands.

## 5. Bounded delivery plan (what a follow-up row would carry)

| Step | Artifact | Scope | Acceptance evidence | Depends on |
|---|---|---|---|---|
| D1 | This decision | Strategy, boundaries, gates | This document recorded | - |
| D2 | Help/core viewer v0 (future row) | `HelpContent` typed blocks; `ContentSource` (with Mock fixture + async hook); `apps/native-gui-examples/examples/common/help_core.rs`; `gui_help_viewer`/`mock_help_viewer` pair; roadmap design section | Mock walkthrough: paged navigation, back/forward, link activation routing, generated-large-source bounded navigation; native lane renders same core; `cargo check --examples` clean | none hard; benefits from TextArea read-only and label-wrap decisions (open questions) |
| D3 | HTML source via WebView (adoption scenario, not new scope) | An `HtmlSource` for the D2 viewer only if WebView lands | Delivered under B-084-B-090's own gates and examples; the viewer docs add the integration note | B-085 entry gate pass |

**Explicitly not included:** any HTML parser/renderer; CSS; scripting; archives; downloads;
printing; HTML in cells; networking; a new `WidgetKind` in v0; default-feature dependency growth.

## 6. Consequences

- The `help`/`html` audit rows can move from "needs a decision" to "decision recorded; delivery
  bounded to D2" without changing any committed schedule; `htlbox` becomes a documented
  non-goal (typed rows only, no HTML).
- Documentation, About screens, and topic pages can be delivered offline with zero new
  dependencies once D2 is funded - matching the project's native-controls position.
- HTML-class help is available *only* through the optional WebView program; any future demand
  must go through its gate, not around it.
- No capability claim changes: nothing is shipped by this decision, and the claim ledger entry
  for advanced controls stays `planned`.

## 7. Open questions

1. **TextArea read-only and label wrapping** - a viewer needs read-only code blocks and reliable
   paragraph wrapping. Both are `text`-family gaps today (the audit lists "password/read-only
   modes remain gaps"); D2 should either consume existing behavior or depend on small,
   separately tracked rows.
2. **Image sizing in content** - `ImageFit` exists (B-236) but content images may need
   intrinsic sizing rules; resolve inside D2 design.
3. **Search in content** - deferred from v0; the StyledText search contract (S4, B-079) is an
   editor feature and should not be borrowed. Revisit with adopters.
4. **Localization of help content** - the shipped `i18n` module (B-184) covers UI strings; whether
   the content model carries localized page variants is a D2 design question.
5. **Demand evidence** - three concretely documented help/viewer use cases would justify
   promoting D2 out of the wave-3b pool; today's evidence is limited to About-menu stubs.

## 8. Gates and kill criteria

**Acceptance criteria for this record:** this document exists and is referenced from the B-164
result row; the audit rows need no edit (their condition - a viewer strategy decision - is now
satisfied by a "typed-first, WebView-gated, no baseline HTML" answer); no example is filed and
no capability is claimed by the decision itself.

**Kill criteria for the follow-up D2 work** (if funded):

- Stop if the composed viewer cannot hold bounded memory on the large generated source with the
  async path, or cannot run identically on Mock + one native backend without new widget support.
- Stop if long-paragraph wrapping/typography cannot be made portable without introducing a text
  engine (that outcome re-opens scope, it does not get half-shipped).
- Stop if adopters actually need HTML fidelity - in that case the correct answer is the WebView
  gate (Tier 2), not an in-house HTML engine.

**WebView side (Tier 2) keeps its existing kill criteria unchanged** - deferred if fewer than
three credible adopters, no maintainer path, or default-deny policy cannot be enforced
(`docs/roadmaps/advanced-controls-five-year-plan.md`, Bet 4).

## 9. References

- `docs/audits/wxwidgets-sample-audit.md` - `help`, `html`, `htlbox`, `vscroll`, `webview` rows;
  "Capabilities newly tracked" table (B-164 entry condition).
- `docs/roadmaps/advanced-controls-five-year-plan.md` - Bet 4 (WebView), W1-W12, entry/kill criteria;
  Year-4 documentation-browser scenario.
- `docs/backlog.md` - B-084-B-090 (WebView), B-125 (images), B-126 (Canvas text), B-128
  (export), B-149 (UiProxy), B-170 (printing).
- `crates/native-gui-core/src/events.rs` (`LinkActivated`), `crates/native-gui-core/src/routes.rs` (`Routes<M>`), `crates/native-gui-core/src/artprov.rs`
  (`IconRole::Help`), `crates/native-gui-core/src/widgets.rs` (`DataListItems`), `docs/reference/widget-reference.md`
  (LinkLabel, tooltips, containers/scrolling).
- Related decision: `docs/decisions/cap-012-rich-text-scope.md` (B-165) - rich-document
  *editing* is delegated; rich *display* for content is this decision's Tier 1/Tier 2 surface.
