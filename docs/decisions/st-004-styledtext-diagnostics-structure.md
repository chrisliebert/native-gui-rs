# ST-004 Decision: StyledText Diagnostics, Markers, and Structural Folding (S11–S13)

- **Backlog row:** B-081 (`ST-004`), Lane L9 (`adv-styledtext-b`) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Accepted Design Contract** — Ready for implementation under `styled-text`.
- **Date:** 2026-09-28
- **Author:** GitHub Copilot (cli-dispatch L9 adv-styledtext-b)
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§4 Capability Manifests: S11–S13; Bet 3).
  - `docs/quality/advanced-controls-test-plan.md` (§8 StyledText Cases: ST-S11-001..009, ST-S12-001..009, ST-S13-001..009).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: extension traits, capability records, no silent no-ops).
  - `docs/spikes/st-001-scintilla-lexilla-provider-spike.md` (ST-001: Win32/Cocoa Scintilla 5.6.6 + Lexilla 5.5.3; GTK4 GtkSourceView 5 provider strategy).
  - `docs/decisions/adr-widgetspec-typing.md` & `docs/decisions/cap-008-extended-windows-contract.md` (decision conventions).

---

## 1. Executive Summary

This document specifies the architecture, public API, and cross-backend behavioral contract for **StyledText Diagnostics, Markers, and Structure**, encompassing manifest groups **S11 (Margins and Markers)**, **S12 (Indicators and Annotations)**, and **S13 (Folding)**.

### Key Decisions

1. **Strict Type Safety Over Raw Numeric Slots:** Raw Scintilla margin indices (`0..4`), marker bitmasks (`1 << n`), indicator slots (`0..31`), and fold level flags (`0x0FFF`) are completely forbidden from leaking into the portable Rust API. They are replaced by strongly typed, opaque identifiers: `MarginId`, `MarkerId`, `IndicatorId`, and structured bitflag/enum types (`FoldLevel`, `MarkerSymbol`, `IndicatorStyle`).
2. **First-Class Diagnostics Pipeline:** Inline squiggles, highlights, hit-testing, and line/EOL annotations are designed around modern language tooling (LSP diagnostics, compiler messages, debugger state, git gutter). Indicators support arbitrary range tagging with associated payload data (`DiagnosticSeverity`, `DiagnosticValue`).
3. **Deterministic Tracked State Machine:** Markers, indicators, and annotations automatically shift and adjust across document insertions, replacements, and deletions. The Mock backend implements a reference document state machine with zero native dependencies, ensuring full headless conformance testing.
4. **Platform Parity & Honest Capability Gating:** Where underlying native engines differ (e.g., Scintilla on Win32/Cocoa vs. GtkSourceView 5 on GTK4), capabilities are explicitly reported via `StyledTextCapabilities`. Unsupported optional features return typed `GuiError::UnsupportedCapability` rather than silent approximations or no-ops.
5. **Screen-Reader & Keyboard Accessibility:** Margins and markers participate in keyboard navigation (`Ctrl+F2` bookmark jumping, `F9` breakpoint toggles), and fold blocks expose accessible expanded/collapsed states to screen readers.

---

## 2. Problem Statement & Historical Context

In traditional wxWidgets desktop development, `wxStyledTextCtrl` exposed Scintilla's flat C-style message interface almost verbatim. Developers dealt with:
- Numeric margin indices colliding between line numbers, breakpoints, and code folding.
- 32-bit marker allocation conflicts where third-party plugins overwrote bookmark masks.
- Indicator numbers colliding with lexer styling bytes, causing text color corruption.
- Undefined behavior when folding collapsed lines that contained active selections.

`native-gui-rs` rejects this leaky abstraction. The desktop editor surface must support industrial IDE capabilities—rich debuggers, diagnostics squiggles, inline linter annotations, and hierarchical code folding—through a coherent, idiomatic Rust model that compiles down cleanly to Scintilla (Win32, Cocoa), GtkSourceView 5 (GTK4), and an in-memory headless Mock backend for deterministic CI.

---

## 3. Core Domain Model & Public API Contract

The types below reside in `src/styled_text/` (feature-gated behind `styled-text`) and re-exported via `native_gui_rs::styled_text::*`.

### 3.1 Group S11: Margins & Markers

#### Margins (`MarginId`, `MarginKind`, `MarginSpec`)

```rust
use crate::WidgetId;

/// Strongly typed identifier for an editor margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarginId(pub u8);

impl MarginId {
    pub const LINE_NUMBERS: MarginId = MarginId(0);
    pub const SYMBOLS: MarginId = MarginId(1);
    pub const FOLDING: MarginId = MarginId(2);
    pub const DIAGNOSTICS: MarginId = MarginId(3);
}

/// The visual and functional category of a margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarginKind {
    /// Displays 1-based line numbers.
    LineNumbers,
    /// Displays breakpoint icons, bookmarks, or status glyphs.
    Symbols,
    /// Displays fold disclosure triangles/chevrons or tree lines.
    Folding,
    /// Custom interactive gutter for diagnostics or blame.
    Custom,
}

/// Specification for configuring an editor margin.
#[derive(Debug, Clone, PartialEq)]
pub struct MarginSpec {
    pub id: MarginId,
    pub kind: MarginKind,
    pub width_pixels: u32,
    pub visible: bool,
    pub clickable: bool,
    pub sensitive: bool,
    pub background_color: Option<crate::Color>,
    pub mask: MarkerMask,
}

/// Bitmask defining which markers are permitted to render in a symbol margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MarkerMask(pub u32);

impl MarkerMask {
    pub const ALL: MarkerMask = MarkerMask(u32::MAX);
    pub const NONE: MarkerMask = MarkerMask(0);
    
    pub fn contains(self, marker: MarkerId) -> bool {
        (self.0 & (1 << (marker.0 % 32))) != 0
    }
}
```

#### Markers (`MarkerId`, `MarkerSymbol`, `MarkerSpec`)

```rust
/// Strongly typed identifier for a marker type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u8);

impl MarkerId {
    pub const BREAKPOINT_ENABLED: MarkerId = MarkerId(0);
    pub const BREAKPOINT_DISABLED: MarkerId = MarkerId(1);
    pub const CURRENT_EXECUTION_LINE: MarkerId = MarkerId(2);
    pub const BOOKMARK: MarkerId = MarkerId(3);
    pub const FOLD_EXPANDED: MarkerId = MarkerId(4);
    pub const FOLD_COLLAPSED: MarkerId = MarkerId(5);
}

/// Visual representation of a line marker.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkerSymbol {
    Circle { radius: u16 },
    RoundRectangle { corner_radius: u16 },
    ArrowRight,
    ChevronRight,
    ChevronDown,
    Minus,
    Plus,
    BackgroundHighlight,
    CustomPixmap { width: u16, height: u16, rgba_bytes: Vec<u8> },
}

/// Detailed specification of a line marker.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerSpec {
    pub id: MarkerId,
    pub symbol: MarkerSymbol,
    pub foreground_color: crate::Color,
    pub background_color: crate::Color,
    pub layer: MarkerLayer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerLayer {
    MarginOnly,
    TextBackground,
    Both,
}

/// Opaque handle returned when placing an instance of a marker on a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MarkerHandle(pub u64);
```

#### Margin & Marker Events

```rust
/// Event emitted when an interactive margin is clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarginClickEvent {
    pub widget_id: WidgetId,
    pub margin_id: MarginId,
    pub document_line: usize,
    pub modifiers: crate::events::Modifiers,
}
```

---

### 3.2 Group S12: Indicators & Annotations

#### Diagnostic Indicators (`IndicatorId`, `IndicatorStyle`, `IndicatorSpan`)

```rust
/// Strongly typed identifier for a diagnostic indicator category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IndicatorId(pub u8);

impl IndicatorId {
    pub const ERROR_SQUIGGLE: IndicatorId = IndicatorId(0);
    pub const WARNING_SQUIGGLE: IndicatorId = IndicatorId(1);
    pub const INFO_DOTTED: IndicatorId = IndicatorId(2);
    pub const SEARCH_MATCH: IndicatorId = IndicatorId(3);
    pub const HIGHLIGHT: IndicatorId = IndicatorId(4);
}

/// Visual rendering style for an indicator over a range of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndicatorStyle {
    /// Classic wavy squiggle under text.
    Squiggle,
    /// Solid underline.
    StraightUnderline,
    /// Dotted underline.
    DottedUnderline,
    /// Dashed underline.
    DashedUnderline,
    /// Rounded translucent box enclosing the text.
    RoundBox,
    /// Full box enclosing the text.
    Box,
    /// Translucent colored background fill.
    Highlight,
    /// Text color tint override.
    TextColor,
}

/// Configuration specification for an indicator.
#[derive(Debug, Clone, PartialEq)]
pub struct IndicatorSpec {
    pub id: IndicatorId,
    pub style: IndicatorStyle,
    pub color: crate::Color,
    pub alpha: u8,
    pub outline_alpha: u8,
    pub hover_style: Option<IndicatorStyle>,
    pub hover_color: Option<crate::Color>,
}

/// Represents an active indicator span in a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndicatorSpan {
    pub id: IndicatorId,
    pub start_byte: usize,
    pub length_bytes: usize,
    pub value: u32,
}
```

#### Line & EOL Annotations (`AnnotationSpec`, `AnnotationVisibility`)

```rust
/// Presentation mode for annotations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationVisibility {
    Hidden,
    Standard,
    Boxed,
    Indented,
}

/// Inline annotation text positioned on a document line or line ending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationSpec {
    pub line: usize,
    pub text: String,
    pub style_id: crate::styled_text::StyleId,
    pub is_eol: bool,
}
```

---

### 3.3 Group S13: Structural Folding

#### Fold Levels & State (`FoldLevel`, `FoldAction`)

```rust
/// Structural fold level associated with a document line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FoldLevel(pub u32);

impl FoldLevel {
    pub const BASE: FoldLevel = FoldLevel(1024);
    pub const HEADER_FLAG: u32 = 0x2000;
    pub const WHITE_SPACE_FLAG: u32 = 0x1000;
    pub const LEVEL_MASK: u32 = 0x0FFF;

    pub fn new(level: u32, is_header: bool, is_whitespace: bool) -> Self {
        let mut val = level & Self::LEVEL_MASK;
        if is_header { val |= Self::HEADER_FLAG; }
        if is_whitespace { val |= Self::WHITE_SPACE_FLAG; }
        FoldLevel(val)
    }

    pub fn level(self) -> u32 { self.0 & Self::LEVEL_MASK }
    pub fn is_header(self) -> bool { (self.0 & Self::HEADER_FLAG) != 0 }
    pub fn is_whitespace(self) -> bool { (self.0 & Self::WHITE_SPACE_FLAG) != 0 }
}

/// Actions available for toggling fold blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldAction {
    Expand,
    Collapse,
    Toggle,
}

/// Event emitted when a fold state changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldChangedEvent {
    pub widget_id: WidgetId,
    pub line: usize,
    pub expanded: bool,
}
```

---

## 4. Backend Seam & Extension Trait Contract

Per the ADV-002 architecture RFC, all advanced editor operations live in `StyledTextBackend` and are exposed through the monomorphized `Ui<B>` facade.

```rust
pub trait StyledTextBackend: crate::ui::Backend {
    // S11: Margins & Markers
    fn define_margin(&mut self, widget: WidgetId, spec: &MarginSpec) -> crate::error::GuiResult<()>;
    fn set_margin_width(&mut self, widget: WidgetId, id: MarginId, width: u32) -> crate::error::GuiResult<()>;
    fn define_marker(&mut self, widget: WidgetId, spec: &MarkerSpec) -> crate::error::GuiResult<()>;
    fn add_marker(&mut self, widget: WidgetId, line: usize, id: MarkerId) -> crate::error::GuiResult<MarkerHandle>;
    fn delete_marker(&mut self, widget: WidgetId, line: usize, id: MarkerId) -> crate::error::GuiResult<()>;
    fn delete_marker_handle(&mut self, widget: WidgetId, handle: MarkerHandle) -> crate::error::GuiResult<()>;
    fn delete_all_markers(&mut self, widget: WidgetId, id: Option<MarkerId>) -> crate::error::GuiResult<()>;
    fn line_markers(&self, widget: WidgetId, line: usize) -> crate::error::GuiResult<Vec<MarkerId>>;
    fn marker_line_from_handle(&self, widget: WidgetId, handle: MarkerHandle) -> crate::error::GuiResult<Option<usize>>;
    fn find_next_marker(&self, widget: WidgetId, start_line: usize, mask: MarkerMask) -> crate::error::GuiResult<Option<usize>>;
    fn find_prev_marker(&self, widget: WidgetId, start_line: usize, mask: MarkerMask) -> crate::error::GuiResult<Option<usize>>;

    // S12: Indicators & Annotations
    fn define_indicator(&mut self, widget: WidgetId, spec: &IndicatorSpec) -> crate::error::GuiResult<()>;
    fn add_indicator(&mut self, widget: WidgetId, span: &IndicatorSpan) -> crate::error::GuiResult<()>;
    fn clear_indicator(&mut self, widget: WidgetId, id: IndicatorId, start_byte: usize, length_bytes: usize) -> crate::error::GuiResult<()>;
    fn indicators_at(&self, widget: WidgetId, byte_pos: usize) -> crate::error::GuiResult<Vec<IndicatorSpan>>;
    fn set_annotation(&mut self, widget: WidgetId, spec: &AnnotationSpec) -> crate::error::GuiResult<()>;
    fn clear_annotation(&mut self, widget: WidgetId, line: usize) -> crate::error::GuiResult<()>;
    fn clear_all_annotations(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn set_annotation_visibility(&mut self, widget: WidgetId, visibility: AnnotationVisibility) -> crate::error::GuiResult<()>;

    // S13: Folding
    fn set_fold_level(&mut self, widget: WidgetId, line: usize, level: FoldLevel) -> crate::error::GuiResult<()>;
    fn fold_level(&self, widget: WidgetId, line: usize) -> crate::error::GuiResult<FoldLevel>;
    fn fold_line(&mut self, widget: WidgetId, line: usize, action: FoldAction) -> crate::error::GuiResult<()>;
    fn is_line_expanded(&self, widget: WidgetId, line: usize) -> crate::error::GuiResult<bool>;
    fn fold_all(&mut self, widget: WidgetId, action: FoldAction) -> crate::error::GuiResult<()>;
    fn ensure_visible(&mut self, widget: WidgetId, line: usize) -> crate::error::GuiResult<()>;
    fn visible_line_from_doc_line(&self, widget: WidgetId, doc_line: usize) -> crate::error::GuiResult<usize>;
    fn doc_line_from_visible_line(&self, widget: WidgetId, visible_line: usize) -> crate::error::GuiResult<usize>;
}
```

---

## 5. Provider Mapping & Platform Matrix

| Capability Area | Scintilla 5.6 (Win32 & Cocoa) | GtkSourceView 5 (GTK4) | Mock Reference Backend |
|---|---|---|---|
| **Margins** | `SCI_SETMARGINTYPEN`, `SCI_SETMARGINWIDTHN`, `SCI_SETMARGINMASKN`, `SCI_SETMARGINSENSITIVEN` | `GtkSourceGutter`, `GtkSourceGutterRendererText`, `GtkSourceGutterRendererPixbuf` | Stored in `MockStyledText::margins: BTreeMap<MarginId, MarginSpec>`. Width & clicks tracked. |
| **Markers** | `SCI_MARKERDEFINE`, `SCI_MARKERADD`, `SCI_MARKERDELETE`, `SCI_MARKERGET`, `SCI_MARKERNEXT` | `GtkSourceMark`, `GtkSourceMarkAttributes` attached to `GtkTextBuffer` | Stored in `MockStyledText::markers: BTreeMap<usize, Vec<MarkerInstance>>`. Tracks line shifts. |
| **Indicators** | `SCI_INDICSETSTYLE`, `SCI_INDICSETFORE`, `SCI_INDICSETALPHA`, `SCI_INDICATORFILLRANGE` | `GtkTextTag` with squiggles, underlines, background colors | Stored in `MockStyledText::indicators: Vec<IndicatorSpan>`. Range math & overlaps fully tested. |
| **Annotations** | `SCI_ANNOTATIONSETTEXT`, `SCI_ANNOTATIONSETSTYLE`, `SCI_ANNOTATIONSETVISIBLE` | In-buffer custom widget layout or overlay labels on GTK4 | Stored in `MockStyledText::annotations: BTreeMap<usize, AnnotationSpec>`. Lines shift on edits. |
| **Folding** | `SCI_SETFOLDLEVEL`, `SCI_GETFOLDLEVEL`, `SCI_TOGGLEFOLD`, `SCI_ENSUREVISIBLE` | `GtkSourceGutterRendererLines` + custom fold block state machine | `MockStyledText::fold_levels: Vec<FoldLevel>`, `collapsed: HashSet<usize>`. Exact line mapping. |

### Capability Discovery Flags (`StyledTextCapabilities`)

```rust
pub struct StyledTextCapabilities {
    pub custom_marker_pixmaps: bool,
    pub indicator_alpha: bool,
    pub inline_eol_annotations: bool,
    pub code_folding: bool,
    pub fold_tree_lines: bool,
}
```

If an application requests `custom_marker_pixmaps` on a platform where pixmap gutters are unsupported, `add_marker` returns `Err(GuiError::UnsupportedCapability("styled_text_custom_pixmap"))`. No silent blank gutter renders.

---

## 6. Document Mutation & Line Invariant Tracking

When a document edit occurs (text insertion, range replacement, line deletion), the underlying engine and Mock backend must maintain strict structural invariants:

1. **Marker Line Tracking:**
   - Insertion of $N$ lines before line $L$ shifts all markers at $\ge L$ by $+N$.
   - Deletion of $K$ lines covering lines $[L_1, L_2]$ collapses all markers within the deleted region to $L_1$, or removes them if the policy specifies `EvictOnDelete`.
2. **Indicator Span Adjustment:**
   - Text inserted strictly within an indicator span expands `length_bytes` by the inserted byte length.
   - Text inserted strictly before the span shifts `start_byte` by $+N$ bytes.
   - Deletion overlapping the span contracts `length_bytes` proportionally; if the entire span is deleted, the indicator span is automatically evicted.
3. **Fold Hierarchy Validity:**
   - Indentation or token edits recompute fold levels for affected lines only.
   - Collapsing an ancestor fold hides all child lines in `visible_line_from_doc_line`.
   - `ensure_visible(target_line)` walks up the fold tree and forces all enclosing parent folds to `Expand`, emitting `FoldChangedEvent` for each modified block.

---

## 7. Conformance Test Suite (ST-S11..S13)

The conformance suite defines 27 deterministic acceptance tests implemented in `tests/styled_text_diagnostics_flow.rs`:

### ST-S11: Margins & Markers (001–009)
- `ST-S11-001`: Configure line number, symbol, and fold margins; assert geometry and visibility.
- `ST-S11-002`: Emit and route `MarginClickEvent` on line numbers and symbol gutters.
- `ST-S11-003`: Define standard marker symbols (Circle, Arrow, Chevron) with colors.
- `ST-S11-004`: Add, query, and delete markers on lines via `MarkerId`.
- `ST-S11-005`: Verify marker line shifts when text lines are inserted/deleted above.
- `ST-S11-006`: `find_next_marker` and `find_prev_marker` traversal across non-contiguous markers.
- `ST-S11-007`: Complete debugger workflow: toggle breakpoint, step line, assert current execution arrow.
- `ST-S11-008`: Marker masks filtering: verify symbol margin only displays permitted markers.
- `ST-S11-009`: Accessibility: verify marker descriptions are exposed to screen readers on focused lines.

### ST-S12: Indicators & Annotations (001–009)
- `ST-S12-001`: Define diagnostic indicators (Squiggle, RoundBox, StraightUnderline).
- `ST-S12-002`: Apply indicator spans over UTF-8 byte ranges; verify range queries.
- `ST-S12-003`: Attach diagnostic payload values (error codes, severity tags) to indicators.
- `ST-S12-004`: Hit-test indicator at byte offset; verify multiple overlapping indicator queries.
- `ST-S12-005`: Dynamic range adjustments: assert indicator expands/contracts on text insertion/deletion.
- `ST-S12-006`: Clear indicators by ID within range; verify untouched indicators survive.
- `ST-S12-007`: Add and update line and EOL annotations.
- `ST-S12-008`: Switch `AnnotationVisibility` (Hidden, Standard, Boxed) and verify layout response.
- `ST-S12-009`: Evict annotations when annotated lines are deleted.

### ST-S13: Code Folding (001–009)
- `ST-S13-001`: Assign `FoldLevel` to lines; verify header flags and numeric depth.
- `ST-S13-002`: Toggle fold on header line; assert child lines hidden from visible projection.
- `ST-S13-003`: `fold_all(Collapse)` and `fold_all(Expand)` batch operations.
- `ST-S13-004`: Logical document line $\leftrightarrow$ visible display line coordinate mapping.
- `ST-S13-005`: `ensure_visible` on deep collapsed line triggers ancestor expansion.
- `ST-S13-006`: Text editing within collapsed block preserves fold structure.
- `ST-S13-007`: Fold margin click toggles disclosure chevrons and emits `FoldChangedEvent`.
- `ST-S13-008`: Keyboard folding shortcuts (`Ctrl+Shift+[` / `]`) operate on caret scope.
- `ST-S13-009`: Serialization and restoration of document fold expansion state.

---

## 8. Accessibility & Usability

1. **Screen Reader Integration:**
   - Active markers on the current line are announced as line attributes (e.g., *"Line 42, Breakpoint enabled, Warning"*).
   - Collapsed fold regions expose `AccessibleRole::Group` with `state: Collapsed` to screen readers.
2. **Keyboard Traversal:**
   - `F2` / `Shift+F2`: Jump to next / previous bookmark.
   - `F9`: Toggle breakpoint marker on current line.
   - `Ctrl+M, Ctrl+M`: Toggle fold under caret.
3. **High-Contrast & Theming:**
   - Indicators provide high-contrast fallback underlines when translucency/alpha is disabled by system accessibility settings.

---

## 9. Verification & Conclusion

This decision contract delivers the authoritative specification for B-081. Once implemented under `styled-text`, applications can construct full-featured IDE editors, syntax-aware log viewers, and interactive debuggers entirely through `native-gui-rs`'s shared API.
