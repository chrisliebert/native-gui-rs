# CAP-012 decision: rich-text document model scope

- **Backlog row:** B-165 (CAP-012), lane L12 of the 2026-09-25 wave
- **Status:** decision recorded 2026-09-25 - rich-document *editing* is **explicitly delegated** to a
  document-model crate; `native-gui` keeps the presentation, export, and (capability-gated)
  printing substrate only. No rich-document widget family is committed.
- **Sources read:** `docs/prds/prd-core.md`, `docs/roadmaps/product-improvements-roadmap.md`,
  `docs/roadmaps/advanced-controls-five-year-plan.md`, `docs/quality/advanced-controls-test-plan.md`,
  `docs/roadmaps/widget-expansion-roadmap.md`, `docs/audits/wxwidgets-sample-audit.md`, `docs/backlog.md`
  (rows B-077-B-083, B-126, B-128, B-164, B-170), `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/advanced.rs`.

## 1. Problem statement

The wxWidgets `richtext` sample class covers a full document editor: character and paragraph
styles, images, bullet lists, tables, style sheets, undo/redo, load/save/export, and printing
(`docs/audits/wxwidgets-sample-audit.md`, disposition row `richtext` -> **API first**). The audit
already records the entry condition: *"Scope decision on top of B-077 before any example"* and
*"do not fake rich text with `TextArea`"*.

The question this row must answer: are paragraph/character styles, lists, images, tables, save
formats, and printing **in scope on top of the StyledText program (B-077-B-083)**, or are they
**explicitly delegated to a document-model crate** that applications compose with the library's
presentation surfaces? The answer changes what future rows may propose, what adopters can
expect, and what the library must never half-ship.

## 2. Evidence from the current codebase

**Text widgets today are deliberately plain text.**

- `WidgetKind::TextArea` exists in `ALL_KINDS` (`crates/native-gui-core/src/widgets.rs`) and is mapped natively:
  Win32 multiline `EDIT`, GTK `TextView` in a scrolled window, Cocoa `NSTextView`
  (book Appendix A widget table; backend chapters).
- The only structure the shared model carries is a flat character range:
  `WidgetProperty::TextSelection` applies to exactly `[WidgetKind::TextInput, WidgetKind::TextArea]`
  (`crates/native-gui-core/src/widgets.rs`), surfaced as `Ui::set_text` and `Ui::set_text_selection` (`crates/native-gui-core/src/ui.rs`),
  plus clipboard properties `CopyToClipboard`/`PasteFromClipboard` and the `TextChanged` event
  carrying the whole text.
- There is no span, paragraph, list, table, image-run, or page concept anywhere in
  `WidgetSpec`, `UiEvent`, or the `Backend` trait. `TextArea` is read/write plain text; nothing
  may repaint any part of it with formatting.

**StyledText (B-077-B-083) is a code-editor program, not a document model.**

- The five-year plan defines StyledText as a bounded Scintilla/Lexilla integration (Bet 3,
  4.2 engineer-years) whose portable groups S1-S18 cover editing ranges, caret/selection,
  undo/save points, search/replace, clipboard/commands, EOL/indentation, view control, named
  style definitions, lexing, events, margins/markers, indicators, folding, completion, call
  tips, advanced selection, shared documents/large files, and production quality
  (`docs/roadmaps/advanced-controls-five-year-plan.md`; per-group rows B-079-B-083 in `docs/backlog.md`).
- S8 "style definitions" means lexer-oriented character spans (font/color/weight/italic/
  underline, style IDs and spans). It has **no** paragraph model, no numbering/bullets, no
  tables, no inline images, and no pagination; Scintilla's document model cannot express them.
- S18 mentions "print/export capability" only as **capability reporting** on the editor, not a
  paginated document-print system.
- The StyledText kill criteria are strictly about editor packaging/IME/accessibility - nothing
  about documents. Widening the family to documents would consume its remaining risk budget.
- StyledText is optional and feature-gated (`styled-text`; `AdvancedFamily::StyledText` and
  `Backend::host_advanced_control` in `crates/native-gui-core/src/advanced.rs`; RFC
  `docs/spikes/advanced-control-architecture-rfc.md`), with "no base-feature dependency
  growth" as a Year 2 gate. A document model on top of it would inherit an optional engine
  dependency for a *baseline* capability.

**Adjacent programs already own pieces of the richtext surface.**

- Canvas text layout (`B-126`, `FontDescriptor`, shaping/metrics) and the retained Canvas scene
  (`B-118`-`B-131`) are the rendering substrate.
- Target-independent rendering/export (`B-128`) is the export substrate; typed image resources
  (`B-125`) and codec coverage (`B-175`) own images.
- Document printing/preview is its own gated capability (`B-170`, CAP-017), gated on B-128 -
  it explicitly requires a platform support matrix and stays out of CanvasRecorder.
- Content viewing/help - including "embedded rich content" and "typed renderers" - is the
  separate CAP-011 decision (B-164). Read-only content display, if wanted, belongs there, not
  in an editing-class document model.

**Capacity and positioning make a fourth family unaffordable.**

- The five-year plan requires 14.0 engineer-years against 3.5 available; the funded plan is
  PropertyGrid, then StyledText, then optionally WebView, with explicit gates. A rich-document
  family would be a fourth adjacent/transformational bet with no allocation, no provider spike,
  and no adopter evidence in the repository (no open row cites an adopter of document editing).
- The PRD (v1.0) lists 26 widget kinds and user stories around text entry, localization,
  clipboard, and notepad-class editing; it contains no document-formatting or rich-text user
  story. The `docs/audits/gtk-sample-audit.md` and `docs/audits/qt-sample-audit.md` rows note the same:
  plain-text editing is covered; rich text is flagged **API first** pending this decision.

## 3. Options and trade-offs

| Option | What it means | Trade-offs |
|---|---|---|
| **A. In-scope family on top of StyledText** | Add a rich-document model (paragraph/character styles, lists, images, tables, save formats, printing) as a new portable family layered on the Scintilla-backed StyledText. | Rejects engine-model reality: Scintilla cannot express paragraphs/tables/images/pagination, so this becomes a *second* engine program. Duplicates Scintilla packaging, IME, and accessibility risk; forces a baseline-quality capability onto an optional engine dependency; injects a multi-year fourth bet into a plan already 4x oversubscribed. Highest cost, highest risk, no adopter evidence. |
| **B. Delegate to a document-model crate (recommended)** | The document schema, style model, and file formats live in application/shared-core code or a third-party document-model crate. The library supplies only: text layout and metrics (B-126), retained Canvas rendering (B-118-B-131), export (B-128), typed images (B-125/B-175), an optional content-viewer host per B-164, and capability-gated printing per B-170 once it lands. | Keeps the "no bespoke HTML/document engine" line, keeps default features clean, respects the existing gates and capacity plan. Costs: adopters must provide/bind a document model themselves; no turnkey `RichText` widget; in-GUI rich editing will not "just work" for the `richtext` sample class; the wx `richtext` example stays unported (its scenarios are demonstrated, if at all, as composition recipes using a third-party model). |
| **C. Bounded display/editing subset now** (styled spans + paragraphs only, no tables/images/print) | A small first-class "styled text block" widget: character emphasis plus paragraph attributes, read-mostly. | Still a new `WidgetKind` + spec + events across Mock/GTK/Win32/Cocoa, still needs a portable paragraph/style vocabulary, and it overlaps B-164 (content viewing) and S8 (StyledText spans) without serving the document-editing class that motivated the row. Defer; revisit only if B-164's typed renderer need and adopter demand converge. |

## 4. Recommendation

**Option B - explicit delegation.** The rich-document model is **out of scope** for the shared
widget API and is delegated to a document-model crate consumed by applications. Concretely:

1. `native-gui` commits to **nothing new** for this row: no `RichText` `WidgetKind`, no
   paragraph/list/table/image-run vocabulary in `WidgetSpec`, no save-format code, no document
   print UI. `TextArea` stays plain text forever; rich behavior must never be faked on it.
2. The library's contribution to richtext-class applications is the **substrate it is already
   building**: Canvas text layout (B-126), retained scene rendering (B-118-B-131), export
   (B-128), typed images (B-125/B-175), and - when they land - the B-164 content-viewer host
   and the B-170 platform print layer. Those rows are unchanged by this decision; they simply
   become the sanctioned integration points.
3. Applications that need document editing compose a third-party or shared-core document model
   with a Canvas-based or content-host-based presentation surface. The wx `richtext` sample
   class remains **API first / deferred**: it is not an admissible example until an adopter
   supplies a model crate and a documented workflow (see the revisit gate below).
4. This decision is recorded as done when this document lands. The wx audit's `richtext` entry
   ("API first... do not fake rich text with `TextArea`") stays accurate as written; no roadmap,
   sprint, or example row is created by this decision.

**Rationale in one line:** every in-scope ingredient has an owner already (B-126 text, B-118
rendering, B-128 export, B-125/B-175 images, B-164 content display, B-170 printing), the missing
piece is a *document model*, which is application domain, not GUI layer - exactly the same
boundary the project already draws for networking, persistence, and archives.

## 5. Consequences

- No new widget family; B-077's manifest stays S1-S18 (code editing), not S1-S18+
  (documents). The "no base-feature dependency growth" and StyledText kill criteria are
  untouched.
- Adopters needing rich editing must bring a model crate; the library documents this as a
  composition boundary rather than a capability gap. Any future "compose a document model with
  Canvas" recipe/example is a new row requiring an adopter and lane isolation.
- Printing of documents remains tied to B-170's gate (platform support matrix, cancellation),
  and export to B-128. Neither is accelerated by this decision.
- If B-164 selects a typed rich-content renderer, read-only rich display may arrive through
  that path; it does not create editing capabilities, and this decision does not pre-approve
  any widget shape for it.
- The claim ledger (CL-014) and book status statements remain accurate: advanced controls stay
  "planned" and no support claim is added.

## 6. Open questions

1. **Model crate survey** - which existing Rust document-model crates have acceptable
   licensing, pinned versions, and a pure-Rust core suitable for adopter guidance? (Deferred to
   the revisit; no dependency is implied today.)
2. **Read-only styled content** - does B-164's typed-renderer decision need a small emphasis/
   paragraph subset for help pages? If yes, that vocabulary belongs to CAP-011, not CAP-012.
3. **Interchange** - should a future export path (B-128) define document-level interchange
   (PDF via Canvas) expectations, or stay app-side? Track once B-128 is scoped.
4. **Demand evidence** - no adopter workflow for in-GUI document editing exists in the
   repository. If one appears (e.g., a WYSIWYG code-pane or a notepad successor), the revisit
   gate below applies.

## 7. Gates

**Revisit gate (what would re-open a first-class rich-document scope).** All must hold:

1. StyledText GA equivalent (B-083 exit) has landed and StyledText adoption is stable.
2. At least three written adopter use cases for in-GUI document editing, including one
   repository adopter with a real workflow and acceptance scenarios.
3. A bounded provider strategy is proven by spike on Mock + all three native backends
   (packaging, licensing/SBOM, IME, accessibility, no default-feature dependency growth).
4. A capacity rebaseline under the B-068 gate funds it without displacing the committed
   PropertyGrid/StyledText/WebView plan.

**Kill criteria for any future attempt** (mirroring the StyledText/WebView pattern): stop if
reproducible builds fail on any backend by its Year-2 gate, or IME/accessibility cannot be
proven, or the plan cannot stay behind an optional feature; in any of those cases publish a
composition recipe/adapter only and leave the family unclaimed.

**Acceptance criteria for this record:** this document exists and is referenced from the B-165
result row; the wx audit's `richtext` row needs no edit (its condition - a scope decision before
any example - is now satisfied by an explicit "delegated" answer); `TextArea` documentation
continues to describe plain-text behavior only.

## 8. References

- `docs/audits/wxwidgets-sample-audit.md` - `richtext`, `stc`, `text`, `html`/`htlbox` disposition rows.
- `docs/roadmaps/advanced-controls-five-year-plan.md` - Bet 3 (StyledText), S1-S18 manifest, capacity
  gate, kill criteria.
- `docs/quality/advanced-controls-test-plan.md` - section 8 (StyledText cases), section 5 (feature
  matrix: `styled-text` optional, default features clean).
- `docs/spikes/advanced-control-architecture-rfc.md` - family features and extension-trait
  pattern.
- `docs/backlog.md` - B-077-B-083 (StyledText), B-126 (Canvas text), B-128 (export),
  B-170 (printing), B-164 (content/help viewer).
- `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` - `TextArea` properties and the absence of document structure.
- `crates/native-gui-core/src/advanced.rs` - `AdvancedFamily::StyledText`, `Backend::host_advanced_control`.
