# ST-003 Decision: StyledText Editing Presentation, Styling, and Lexing (S6–S10)

- **Backlog row:** B-080 (`ST-003`), Lane L4 (`adv-styledtext-presentation`) of the 2026-09-30 concurrent backlog wave.
- **Status:** **Accepted Design Contract** — Ready for implementation under `styled-text`.
- **Date:** 2026-09-30
- **Author:** Antigravity (cli-dispatch L4 adv-styledtext-presentation)
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§4 Capability Manifests: S6–S10; Bet 3; Five-Year Outcome Map).
  - `docs/quality/advanced-controls-test-plan.md` (§8 StyledText Cases: ST-S6-001..008, ST-S7-001..008, ST-S8-001..009, ST-S9-001..009, ST-S10-001..010; §13 Performance Fixture).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: extension traits, capability records, no silent no-ops).
  - `docs/spikes/st-001-scintilla-lexilla-provider-spike.md` (ST-001: Win32/Cocoa Scintilla 5.6.6 + Lexilla 5.5.3; GTK4 GtkSourceView 5 provider strategy).
  - `docs/decisions/st-004-styledtext-diagnostics-structure.md`, `docs/decisions/st-005-styledtext-assistance-selection.md`, & `docs/decisions/st-006-styledtext-production-ga.md` (companion decisions).

---

## 1. Executive Summary

This normative decision contract specifies the domain architecture, public API, backend seam, platform mappings, and conformance test suite for **StyledText Editing Presentation, Styling, and Lexing**, encompassing manifest groups:
- **S6 (EOL, Tabs, and Indentation):** Cross-platform line endings (`Cr`, `Lf`, `CrLf`), buffer conversion, configurable tab and indentation widths, soft/hard tabs, indentation guide lines, and whitespace glyph visibility.
- **S7 (View Presentation & Layout):** Soft word wrapping (`WrapMode`), wrap visual markers, scroll-width tracking, zoom step factors, long-line column edges, caret-line highlighting, and read-only view styling.
- **S8 (Named Style Definitions & Spans):** Strongly typed `StyleId` catalog, comprehensive font/color/attribute definitions (`StyleDefinition`), style run assignments (`StyleSpan`), cascade/reset mechanics, and selection/caret color overrides.
- **S9 (Lexing & Syntax Colorization):** First-class `LexerKind` (PlainText, Rust, JSON, Markdown, and custom grammars), four independent keyword banks, lexer properties tables, and a bounded incremental styling protocol (`StyleNeededEvent`) guaranteeing $p95 \le 100$ ms latency for 500-line blocks.
- **S10 (Core Event Taxonomy):** High-fidelity, deterministic event dispatching (`TextChanged`, `SelectionChanged`, `CaretMoved`, `StyleNeeded`, `FocusChanged`, `ErrorOccurred`) with strict before/after sequencing, modification masks, and freeze/batch coalescing.

### Key Architectural Decisions

1. **Strongly Typed Models Over Raw Bitmasks:** Scintilla's legacy numeric style bytes (`0..31` / `0..255`), character masks, and raw window messages (`SCI_*`) are completely forbidden from leaking into the public Rust API. All operations use typed identifiers (`StyleId`, `KeywordBank`), structured records (`IndentationSpec`, `StyleDefinition`, `EdgeSpec`), and safe enumerations.
2. **Viewport-First Incremental Lexing:** Full-document synchronous re-lexing is rejected. Documents are styled lazily in bounded viewport chunks triggered by `StyleNeeded` events, preventing UI thread freezes on multi-megabyte files.
3. **Decoupled Presentation View vs. Underlying Buffer:** View presentation properties (wrapping, zoom level, edge guides, caret-line highlights) operate on the presentation layer without mutating buffer text or dirtying the document save point.
4. **Transparent Platform Parity & Honest Capability Gating:** Operations map to Lexilla / Scintilla 5.6 on Windows and macOS, and to GtkSourceView 5 on Linux GTK4. Where underlying engine features diverge (e.g. specialized wrap visual flags or indentation guide styles), differences are explicitly advertised via `StyledTextCapabilities`. Unsupported capabilities return `Err(GuiError::UnsupportedCapability(...))` rather than silently failing.
5. **Headless Deterministic Test Oracle:** The `MockBackend` implements a reference in-memory presentation and styling engine that executes without a display server or native C++ dependencies, powering deterministic L1–L2 CI conformance.

---

## 2. Problem Statement & wxWidgets / Scintilla Traps

Historically, bindings to Scintilla such as `wxStyledTextCtrl` exposed low-level C-style abstractions directly to application code. Decades of production experience reveal severe recurring design traps:

### 2.1 The Raw Style Byte Trap & Bitmask Collisions
In early Scintilla versions, each character cell was represented as a 16-bit pair: 8 bits of character byte and 8 bits of styling byte. The styling byte was further subdivided into 5 bits for style ID (`0..31`) and 3 bits for indicator masks. When developers defined more than 32 syntax styles, or when lexer styles overlapped with user indicators, styles silently corrupted one another. While modern Scintilla 5.x supports 16-bit styles, many wrappers still expose legacy integer messages. `native-gui-rs` completely eliminates numeric style slots from the public API, enforcing typed `StyleId` handles and separating indicator spans into an independent layer (S12).

### 2.2 Synchronous Full-Document Restyling Stalls
In naive `wxStyledTextCtrl` integrations, every document modification triggers an immediate synchronous call to recolor the entire document from line 0 to EOF. In files with $10,000+$ lines, a single keystroke can consume $300\text{--}800$ ms on the UI thread, causing severe typing stutter, dropped keystrokes, and OS "Application Not Responding" watchdog alerts. `native-gui-rs` specifies a strict incremental styling protocol with an enforced $p95 \le 100$ ms budget for 500-line blocks.

### 2.3 Synchronous Paint Locks & Font Metric Invalidation
When inline styles change font weights (e.g. bold keywords) or font families (e.g. monospace code spans inside Markdown prose), the horizontal character metrics diverge. If style application occurs during an active platform paint event, geometry recomputation can trigger recursive paint events, leading to redraw loops, window tearing, and platform crashes on Win32 and GTK. `native-gui-rs` separates styling invalidation from painting, guaranteeing that styling updates occur before rasterization passes.

### 2.4 EOL Inconsistency & Buffer Corruption
Pasting text containing Windows CRLF into a Linux LF document or vice-versa frequently produced mixed-EOL buffers in `wxStyledTextCtrl`. Searching with regular expressions or calculating byte offsets across mixed line breaks led to off-by-one errors and caret drifting. The `native-gui-rs` S6 contract enforces explicit EOL modes with automatic normalization on paste.

### 2.5 Inverted Wrap & Reflow Performance Traps
Enabling soft word-wrap on long documents without line-height caching causes Scintilla and GtkTextView to recompute soft-break layouts for millions of characters during window resize, locking the UI thread. The S7 contract defines configurable wrap modes and viewport-bounded reflow tracking.

---

## 3. Core Domain Model & Public API Contract

The types below reside in `src/styled_text/` (feature-gated behind `styled-text`) and are re-exported through `native_gui_rs::styled_text::*`.

### 3.1 Group S6: EOL, Tabs, Indentation, and Whitespace

```rust
use crate::{Color, WidgetId};
use std::collections::BTreeMap;

/// Platform line ending convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EolMode {
    /// Unix line feed (`\n`).
    #[default]
    Lf,
    /// Windows carriage return + line feed (`\r\n`).
    CrLf,
    /// Classic Macintosh carriage return (`\r`).
    Cr,
}

impl EolMode {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        }
    }

    pub const fn byte_len(&self) -> usize {
        match self {
            Self::Lf | Self::Cr => 1,
            Self::CrLf => 2,
        }
    }
}

/// Visual presentation style for vertical indentation guide lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IndentationGuides {
    /// No indentation guides rendered.
    #[default]
    None,
    /// Guides rendered inside indentation whitespace only.
    Real,
    /// Guides extend downward through empty lines until the next indented line.
    LookForward,
    /// Guides extend upward and downward through empty lines.
    LookBoth,
}

/// Whitespace character visibility mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WhitespaceVisibility {
    /// Space and tab characters are invisible (rendered as blank space).
    #[default]
    Invisible,
    /// All space and tab characters render visible indicator glyphs.
    VisibleAlways,
    /// Whitespace glyphs render only within leading indentation.
    VisibleOnlyIndent,
    /// Whitespace glyphs render only after the leading indentation.
    VisibleAfterIndent,
}

/// Configuration specification for editor indentation and tabs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndentationSpec {
    /// Width of a tab character in monospace column units (default: 4).
    pub tab_width: u32,
    /// Width of an indentation level in columns (default: 4).
    pub indent_width: u32,
    /// If true, pressing Tab inserts a hard tab (`\t`); if false, inserts spaces.
    pub use_tabs: bool,
    /// Style of vertical indentation guides.
    pub indentation_guides: IndentationGuides,
    /// Whether backspace at indentation boundary unindents by a full indent width.
    pub backspace_unindents: bool,
}

impl Default for IndentationSpec {
    fn default() -> Self {
        Self {
            tab_width: 4,
            indent_width: 4,
            use_tabs: false,
            indentation_guides: IndentationGuides::None,
            backspace_unindents: true,
        }
    }
}
```

---

### 3.2 Group S7: View Presentation, Wrapping, Scrolling, Zoom, Edge & Caret Line

```rust
/// Word wrapping mode for lines extending beyond the visible viewport width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WrapMode {
    /// No line wrapping; lines extend horizontally with a horizontal scrollbar.
    #[default]
    None,
    /// Wrap lines on word boundaries.
    Word,
    /// Wrap lines on exact character boundaries.
    Char,
    /// Wrap lines on whitespace or word boundaries.
    Whitespace,
}

/// Visual flags indicating where line wrap glyphs/markers appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WrapVisualFlags {
    /// Display a wrap marker at the end of a wrapped line.
    pub end_of_line: bool,
    /// Display a wrap marker at the start of a continuation line.
    pub start_of_line: bool,
    /// Display wrap markers in the line margin rather than text area.
    pub in_margin: bool,
}

/// Horizontal scroll width tracking mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollWidthTracking {
    /// If true, automatically track and expand horizontal scroll width to the longest line.
    pub tracking: bool,
    /// Explicit width in pixels (used when tracking is disabled).
    pub explicit_width_pixels: u32,
}

impl Default for ScrollWidthTracking {
    fn default() -> Self {
        Self {
            tracking: true,
            explicit_width_pixels: 2000,
        }
    }
}

/// Visual edge column mode for indicating column limits (e.g. 80 or 120 chars).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EdgeMode {
    /// No long-line edge indicator.
    #[default]
    None,
    /// A single vertical line drawn at the specified column.
    Line,
    /// Background color changes for all text extending beyond the column limit.
    Background,
    /// Multiple distinct edge columns.
    MultiLine,
}

/// Long-line visual edge specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeSpec {
    pub column: u32,
    pub color: Color,
    pub mode: EdgeMode,
}

impl Default for EdgeSpec {
    fn default() -> Self {
        Self {
            column: 80,
            color: Color::from_rgb(220, 220, 220),
            mode: EdgeMode::None,
        }
    }
}

/// Configuration for highlighting the line containing the active caret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaretLineSpec {
    /// Whether the background of the caret's current line is highlighted.
    pub visible: bool,
    /// Highlight background color (defaults to subtle theme tint if None).
    pub background: Option<Color>,
    /// If true and supported, renders a rectangular frame outline instead of solid background.
    pub frame_only: bool,
}

impl Default for CaretLineSpec {
    fn default() -> Self {
        Self {
            visible: true,
            background: None,
            frame_only: false,
        }
    }
}
```

---

### 3.3 Group S8: Named Style Definitions and Spans

```rust
use crate::pickers::FontWeight;

/// Strongly typed identifier for a syntax or presentation style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StyleId(pub u16);

impl StyleId {
    /// Default document style from which other styles inherit unspecified attributes.
    pub const DEFAULT: StyleId = StyleId(0);
    /// Style applied to line numbers in the gutter margin.
    pub const LINE_NUMBER: StyleId = StyleId(1);
    /// Highlight style for matching brace pairs.
    pub const BRACE_LIGHT: StyleId = StyleId(2);
    /// Highlight style for unmatched/bad brace pairs.
    pub const BRACE_BAD: StyleId = StyleId(3);
    /// Style for non-printable control characters.
    pub const CONTROL_CHAR: StyleId = StyleId(4);
    /// Style for indentation guide lines.
    pub const INDENT_GUIDE: StyleId = StyleId(5);
    /// Style for call tip popups.
    pub const CALL_TIP: StyleId = StyleId(6);

    // Predefined Lexer Token Styles (Common across Rust, JSON, Markdown)
    pub const COMMENT: StyleId = StyleId(10);
    pub const COMMENT_LINE: StyleId = StyleId(11);
    pub const COMMENT_DOC: StyleId = StyleId(12);
    pub const NUMBER: StyleId = StyleId(13);
    pub const KEYWORD: StyleId = StyleId(14);
    pub const KEYWORD_TYPE: StyleId = StyleId(15);
    pub const STRING: StyleId = StyleId(16);
    pub const CHARACTER: StyleId = StyleId(17);
    pub const OPERATOR: StyleId = StyleId(18);
    pub const IDENTIFIER: StyleId = StyleId(19);
    pub const PREPROCESSOR: StyleId = StyleId(20);
    pub const REGEX: StyleId = StyleId(21);
    pub const ATTRIBUTE: StyleId = StyleId(22);

    /// Base ID for application-defined custom styles.
    pub const USER_BASE: StyleId = StyleId(32);
}

/// Visual typography and color attributes for a style.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StyleDefinition {
    /// Monospace or proportional typeface family name.
    pub font_family: Option<String>,
    /// Font size in points (e.g. 10.5).
    pub size_points: Option<f32>,
    /// Typographic weight (e.g. Regular, Bold).
    pub weight: Option<FontWeight>,
    /// Italic slant.
    pub italic: Option<bool>,
    /// Underline decoration.
    pub underline: Option<bool>,
    /// Foreground glyph color.
    pub foreground: Option<Color>,
    /// Background fill color.
    pub background: Option<Color>,
    /// Whether the background color fills through the end of the line (EOL filled).
    pub eol_filled: Option<bool>,
}

/// Range of bytes associated with a specific style ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StyleSpan {
    pub style: StyleId,
    pub start_byte: usize,
    pub length_bytes: usize,
}

impl StyleSpan {
    pub const fn new(style: StyleId, start_byte: usize, length_bytes: usize) -> Self {
        Self { style, start_byte, length_bytes }
    }

    pub const fn end_byte(&self) -> usize {
        self.start_byte + self.length_bytes
    }
}
```

---

### 3.4 Group S9: Lexer Architecture, Keyword Sets, and Incremental Colorization

```rust
/// Built-in and extensible syntax lexers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum LexerKind {
    /// Plain unstyled text.
    #[default]
    PlainText,
    /// Rust syntax highlighting (keywords, types, lifetimes, attributes, strings, comments).
    Rust,
    /// JSON syntax highlighting (keys, strings, numbers, booleans, null).
    Json,
    /// Markdown document styling (headers, bold/italic, code blocks, links, lists).
    Markdown,
    /// Dynamically registered custom lexer name.
    Custom(String),
}

/// Strongly typed index for one of four independent keyword banks (0..3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeywordBank(pub u8);

impl KeywordBank {
    /// Primary language keywords (e.g. `fn`, `let`, `match`, `if`, `pub`).
    pub const PRIMARY: KeywordBank = KeywordBank(0);
    /// Secondary keywords or built-in types (e.g. `u32`, `String`, `Option`, `Result`).
    pub const TYPES: KeywordBank = KeywordBank(1);
    /// Documentation keywords or annotations (e.g. `@param`, `# Safety`, `TODO`).
    pub const DOC_KEYWORDS: KeywordBank = KeywordBank(2);
    /// User-defined keywords or macro identifiers.
    pub const USER: KeywordBank = KeywordBank(3);
}

/// Key-value tuning properties passed to the underlying lexer engine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LexerProperties(pub BTreeMap<String, String>);

impl LexerProperties {
    pub fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.0.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(|s| s.as_str())
    }
}
```

---

### 3.5 Group S10: Complete Event Taxonomy & Ordering Contract

```rust
/// Modification category describing what text change occurred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModificationType {
    /// Text is about to be inserted into the buffer.
    BeforeInsert,
    /// Text was successfully inserted into the buffer.
    InsertText,
    /// Text is about to be deleted from the buffer.
    BeforeDelete,
    /// Text was successfully deleted from the buffer.
    DeleteText,
}

/// Event notification emitted by the StyledText control.
#[derive(Debug, Clone, PartialEq)]
pub enum StyledTextEvent {
    /// Buffer text was modified (insertion or deletion).
    TextChanged {
        widget: WidgetId,
        position_byte: usize,
        length_bytes: usize,
        lines_delta: isize,
        modification_type: ModificationType,
        text: Option<String>,
    },
    /// The active selection range changed.
    SelectionChanged {
        widget: WidgetId,
        anchor_byte: usize,
        caret_byte: usize,
    },
    /// The primary caret moved to a new document position.
    CaretMoved {
        widget: WidgetId,
        line: usize,
        column: usize,
        byte_position: usize,
    },
    /// The view requests that the application or lexer style text up to the specified byte position.
    StyleNeeded {
        widget: WidgetId,
        target_byte_position: usize,
    },
    /// The control received or lost keyboard focus.
    FocusChanged {
        widget: WidgetId,
        focused: bool,
    },
    /// An asynchronous engine or lexing error occurred.
    ErrorOccurred {
        widget: WidgetId,
        error: String,
    },
}
```

#### Deterministic Event Dispatch Ordering Contract

When a user edit or programmatic mutation occurs, events MUST be dispatched in this strict sequence:
1. `TextChanged { modification_type: BeforeInsert | BeforeDelete }` (if enabled in modification mask).
2. Internal document buffer modification executed; line index updated.
3. `TextChanged { modification_type: InsertText | DeleteText }`.
4. `CaretMoved` and/or `SelectionChanged` (reflecting updated cursor coordinates).
5. Invalidation boundary flagged; if visible viewport contains unstyled bytes, `StyleNeeded` is emitted.
6. Platform repaint pass triggered.

If batching is active (`freeze()` / `thaw()`), intermediate `TextChanged` and `CaretMoved` notifications are coalesced, and a single composite `TextChanged` and final `CaretMoved` are delivered on `thaw()`.

---

## 4. Backend Seam & `StyledTextBackend` Extension Trait

Per the `ADV-002` architecture RFC, StyledText capabilities live in the `StyledTextBackend` extension trait:

```rust
use crate::error::GuiResult;
use crate::styled_text::*;
use crate::WidgetId;

pub trait StyledTextBackend: crate::ui::Backend {
    // S6: EOL, Tabs, Indentation & Whitespace
    fn set_eol_mode(&mut self, widget: WidgetId, mode: EolMode) -> GuiResult<()>;
    fn eol_mode(&self, widget: WidgetId) -> GuiResult<EolMode>;
    fn convert_eols(&mut self, widget: WidgetId, mode: EolMode) -> GuiResult<()>;
    fn set_indentation_spec(&mut self, widget: WidgetId, spec: &IndentationSpec) -> GuiResult<()>;
    fn indentation_spec(&self, widget: WidgetId) -> GuiResult<IndentationSpec>;
    fn set_whitespace_visibility(&mut self, widget: WidgetId, vis: WhitespaceVisibility) -> GuiResult<()>;
    fn whitespace_visibility(&self, widget: WidgetId) -> GuiResult<WhitespaceVisibility>;

    // S7: View Presentation & Layout
    fn set_wrap_mode(&mut self, widget: WidgetId, mode: WrapMode) -> GuiResult<()>;
    fn wrap_mode(&self, widget: WidgetId) -> GuiResult<WrapMode>;
    fn set_wrap_visual_flags(&mut self, widget: WidgetId, flags: WrapVisualFlags) -> GuiResult<()>;
    fn set_scroll_width_tracking(&mut self, widget: WidgetId, tracking: ScrollWidthTracking) -> GuiResult<()>;
    fn set_zoom_level(&mut self, widget: WidgetId, zoom_points: i32) -> GuiResult<()>;
    fn zoom_level(&self, widget: WidgetId) -> GuiResult<i32>;
    fn set_edge_spec(&mut self, widget: WidgetId, edge: &EdgeSpec) -> GuiResult<()>;
    fn edge_spec(&self, widget: WidgetId) -> GuiResult<EdgeSpec>;
    fn set_caret_line_spec(&mut self, widget: WidgetId, caret_line: &CaretLineSpec) -> GuiResult<()>;
    fn caret_line_spec(&self, widget: WidgetId) -> GuiResult<CaretLineSpec>;

    // S8: Style Definitions & Spans
    fn define_style(&mut self, widget: WidgetId, id: StyleId, style: &StyleDefinition) -> GuiResult<()>;
    fn style_definition(&self, widget: WidgetId, id: StyleId) -> GuiResult<StyleDefinition>;
    fn clear_styles(&mut self, widget: WidgetId) -> GuiResult<()>;
    fn apply_style_spans(&mut self, widget: WidgetId, spans: &[StyleSpan]) -> GuiResult<()>;
    fn style_at(&self, widget: WidgetId, byte_position: usize) -> GuiResult<StyleId>;

    // S9: Lexer Selection, Keywords & Incremental Lexing
    fn set_lexer(&mut self, widget: WidgetId, lexer: LexerKind) -> GuiResult<()>;
    fn lexer(&self, widget: WidgetId) -> GuiResult<LexerKind>;
    fn set_keywords(&mut self, widget: WidgetId, bank: KeywordBank, words: &str) -> GuiResult<()>;
    fn set_lexer_properties(&mut self, widget: WidgetId, props: &LexerProperties) -> GuiResult<()>;
    fn start_styling(&mut self, widget: WidgetId, start_byte: usize) -> GuiResult<()>;
    fn set_styling(&mut self, widget: WidgetId, length_bytes: usize, style: StyleId) -> GuiResult<()>;

    // S10: Event Subscriptions & Masks
    fn set_event_mask(&mut self, widget: WidgetId, event_mask: u32) -> GuiResult<()>;
    fn drain_styled_text_events(&mut self, widget: WidgetId) -> GuiResult<Vec<StyledTextEvent>>;
}
```

---

## 5. Platform Mapping & Provider Matrix

The table below defines how each capability group maps to the underlying native engine providers:

| Capability Group | Scintilla 5.6 / Lexilla 5.5 (Win32 & Cocoa) | GtkSourceView 5 (Linux GTK4) | Mock Reference Backend |
|---|---|---|---|
| **S6 EOL Mode** | `SCI_SETEOLMODE`, `SCI_GETEOLMODE` | `GtkSourceBuffer` newline type | Tracked in `MockStyledText::eol_mode` |
| **S6 EOL Convert** | `SCI_CONVERTEOLS` | `gtk_text_buffer_set_text` with regex | In-memory string scan & replace |
| **S6 Indentation** | `SCI_SETTABWIDTH`, `SCI_SETINDENT`, `SCI_SETUSETABS` | `gtk_source_view_set_tab_width`, `set_insert_spaces_instead_of_tabs` | Stored in `MockStyledText::indent_spec` |
| **S6 Guides** | `SCI_SETINDENTATIONGUIDES` | `GtkSourceSpaceDrawer` matrix | Stored in spec; verified in unit tests |
| **S6 Whitespace** | `SCI_SETVIEWWS` | `GtkSourceSpaceDrawer` tag config | Tracked in `MockStyledText::whitespace_vis` |
| **S7 Wrapping** | `SCI_SETWRAPMODE`, `SCI_SETWRAPVISUALFLAGS` | `gtk_text_view_set_wrap_mode` | Tracked in `MockStyledText::wrap_mode` |
| **S7 Zoom** | `SCI_SETZOOM`, `SCI_GETZOOM` | CSS font-size transform / `pango_font_description` | Stored in `MockStyledText::zoom_points` |
| **S7 Edge** | `SCI_SETEDGEMODE`, `SCI_SETEDGECOLUMN`, `SCI_SETEDGECOLOUR` | `gtk_source_view_set_show_right_margin`, `set_right_margin_position` | Stored in `MockStyledText::edge_spec` |
| **S7 Caret Line** | `SCI_SETCARETLINEVISIBLE`, `SCI_SETCARETLINEBACK` | `gtk_source_view_set_highlight_current_line` | Stored in `MockStyledText::caret_line` |
| **S8 Styles** | `SCI_STYLESETFORE`, `BACK`, `FONT`, `SIZE`, `BOLD`, `ITALIC`, `UNDERLINE` | `GtkTextTagTable`, `GtkTextTag` styling attributes | `BTreeMap<StyleId, StyleDefinition>` |
| **S8 Style Runs** | `SCI_STARTSTYLING`, `SCI_SETSTYLING` | `gtk_text_buffer_apply_tag` ranges | `Vec<StyleSpan>` interval tree |
| **S9 Lexer** | Lexilla `CreateLexer(name)`, `SCI_SETILEXER` | `GtkSourceLanguageManager` lookup by ID/MIME | Stored `LexerKind`; validates tokens |
| **S9 Keywords** | `SCI_SETKEYWORDS` | Custom `GtkSourceLanguage` syntax specs | `[HashSet<String>; 4]` bank storage |
| **S9 Incremental** | `SCN_STYLENEEDED` notification hook | `GtkSourceBuffer` idle highlight queue | Synthetic `StyleNeeded` triggers on edit |
| **S10 Events** | `WM_NOTIFY` / `SCNotification` translation | GObject signal connections (`changed`, `mark-set`) | Deterministic event queue |

### Capability Discovery Flags (`StyledTextCapabilities`)

```rust
pub struct StyledTextCapabilities {
    pub word_wrap: bool,
    pub wrap_visual_flags: bool,
    pub indentation_guides: bool,
    pub caret_line_frame: bool,
    pub multi_edge: bool,
    pub dynamic_lexing: bool,
    pub lexer_property_tuning: bool,
}
```

If an application attempts to set `WrapVisualFlags` on a platform where wrap glyphs cannot be drawn, `set_wrap_visual_flags` returns `Err(GuiError::UnsupportedCapability("styled_text_wrap_visual_flags"))`.

---

## 6. Incremental Styling Protocol & Performance Budgets

To achieve industrial responsiveness on large source files, `native-gui-rs` ratifies strict performance budgets:

### 6.1 Performance Ceilings
- **Keystroke-to-Paint Latency ($p95$):** $\le 50$ ms on reference hardware.
- **Incremental Lexing Latency ($p95$):** $\le 100$ ms for 500-line blocks.
- **Full Restyling Prevention:** Documents exceeding 500 lines MUST NEVER be restyled in a single blocking synchronous UI pass.

### 6.2 Viewport-First Invalidation State Machine

```text
       User types character
                │
                ▼
   Insert text into buffer
                │
                ▼
 Mark styling invalid from byte P
                │
                ▼
 Viewport checks: [V_start, V_end]
                │
         Is V_start < styled_end?
          ├── Yes: Render styled portion immediately
          └── No: Emit `StyleNeeded(V_end)`
                │
                ▼
 Application/Lexer styles [styled_end, V_end]
                │
                ▼
 Paint pass completes within 50 ms
```

1. **Dirty Position Tracking:** When text is inserted or deleted at position $P$, the document marks `end_styled = min(end_styled, P)`.
2. **Viewport Bounding:** The control inspects the currently visible lines in the viewport $[V_{\text{start}}, V_{\text{end}}]$.
3. **StyleNeeded Trigger:** If $V_{\text{end}} > \text{end\_styled}$, the control emits `StyledTextEvent::StyleNeeded { target_byte_position: V_{\text{end}} }`.
4. **Chunked Lexing:** The lexer processes tokens starting from the last valid token boundary before $\text{end\_styled}$ up to $\min(V_{\text{end}} + 1024, \text{EOF})$. This ensures that scrolling and typing remain silky smooth.

---

## 7. Conformance Test Suite (ST-S6..ST-S10)

The conformance suite defines **44 deterministic acceptance test scenarios** implemented in `tests/conformance/styled_text_presentation_flow.rs` and executed against the `MockBackend` and native providers:

### 7.1 ST-S6: EOL, Tabs, Indentation, and Guides (001–008)
- `ST-S6-001`: **EOL Mode Configuration:** Set `EolMode` to `Lf`, `CrLf`, and `Cr`; verify new lines inserted via `InsertText` conform to active mode.
- `ST-S6-002`: **EOL Conversion:** Load mixed CRLF/LF buffer; execute `convert_eols(EolMode::Lf)`; assert 100% LF consistency and accurate byte count.
- `ST-S6-003`: **Tab Width & Soft Tabs:** Configure `tab_width: 8` and `use_tabs: false`; insert Tab; assert 8 space characters inserted.
- `ST-S6-004`: **Indent Width vs. Tab Width:** Configure `tab_width: 8` and `indent_width: 4`; verify indentation guides align to 4-column boundaries.
- `ST-S6-005`: **Indentation Guide Modes:** Set `IndentationGuides` to `Real`, `LookForward`, and `LookBoth`; assert guide coordinates match nesting depth.
- `ST-S6-006`: **Visible Whitespace Modes:** Switch `WhitespaceVisibility` between `Invisible`, `VisibleAlways`, and `VisibleOnlyIndent`; verify visual rendering state flags.
- `ST-S6-007`: **Backspace Unindent:** Position caret at indentation column 8 with `backspace_unindents: true`; trigger Backspace; assert caret jumps to column 4.
- `ST-S6-008`: **Paste EOL Normalization:** Paste multi-line CRLF text into an LF document; verify pasted string normalizes to LF automatically.

### 7.2 ST-S7: View Control, Wrapping, Zoom, and Edge (001–008)
- `ST-S7-001`: **Wrap Modes:** Toggle `WrapMode` between `None`, `Word`, and `Char`; assert visible line count changes while logical document line count remains constant.
- `ST-S7-002`: **Wrap Visual Flags:** Configure `WrapVisualFlags` with `end_of_line` and `in_margin`; assert flags report correctly in capability query.
- `ST-S7-003`: **Scroll Width Tracking:** Add a 500-column line; verify horizontal scrollbar width expands to encompass line when tracking is enabled.
- `ST-S7-004`: **Zoom Level Steps:** Set zoom from -5 to +10; assert `zoom_level()` returns exact values and font scale factor matches $(1.0 + 0.1 \times \text{zoom})$.
- `ST-S7-005`: **Long-Line Edge Guide:** Configure `EdgeSpec` at column 80 with color `RGB(200, 0, 0)`; verify edge positioning geometry.
- `ST-S7-006`: **Caret Line Highlight:** Move caret between lines; verify active line background updates to `CaretLineSpec` color while previous line clears.
- `ST-S7-007`: **High-DPI Scale Preservation:** Verify wrap column and caret line metrics scale proportionally under 200% DPI display scaling.
- `ST-S7-008`: **Read-Only View Presentation:** Set document read-only; assert typing is rejected while caret navigation, selection, and styling remain active.

### 7.3 ST-S8: Style Definitions and Spans (001–009)
- `ST-S8-001`: **Style Definition Lifecycle:** Define `StyleId(32)` with bold monospace font, foreground red, background yellow; query and assert exact attribute match.
- `ST-S8-002`: **Default Style Inheritance:** Define `StyleId::DEFAULT`; verify unspecified attributes in child styles inherit from default.
- `ST-S8-003`: **Style Span Application:** Apply non-overlapping `StyleSpan` instances; verify `style_at(byte)` returns correct style for each range.
- `ST-S8-004`: **Overlapping Style Spans:** Apply overlapping spans; verify last-applied span wins for the intersecting byte range.
- `ST-S8-005`: **Style Reset:** Call `clear_styles()`; assert all text reverts to `StyleId::DEFAULT`.
- `ST-S8-006`: **EOL Filled Styles:** Set `eol_filled: true` on line comment style; assert background color fills to the right edge of the viewport.
- `ST-S8-007`: **Underline and Italic Variations:** Assert combinations of underline, italic, and font weight render without corrupting character cells.
- `ST-S8-008`: **Invalid Style ID Protection:** Attempt to apply out-of-range style IDs; assert typed error returned without buffer corruption.
- `ST-S8-009`: **Selection Color Override:** Verify active text selection styling overrides background/foreground syntax styles without permanently clearing them.

### 7.4 ST-S9: Lexer Architecture & Incremental Styling (001–009)
- `ST-S9-001`: **Plain Text Lexer:** Set `LexerKind::PlainText`; assert no automatic styling is applied and `StyleNeeded` events are suppressed.
- `ST-S9-002`: **Rust Lexer Recognition:** Set `LexerKind::Rust`; assert keywords (`fn`, `pub`), strings (`"..."`), and comments (`//...`) receive distinct style IDs.
- `ST-S9-003`: **JSON Lexer Recognition:** Set `LexerKind::Json`; assert keys, string values, numeric literals, and braces receive distinct style IDs.
- `ST-S9-004`: **Markdown Lexer Recognition:** Set `LexerKind::Markdown`; assert headers (`# Header`), bold spans (`**bold**`), and code blocks receive distinct styles.
- `ST-S9-005`: **Keyword Bank Configuration:** Configure `KeywordBank::TYPES` with custom types; verify lexer recognizes and colors new type identifiers.
- `ST-S9-006`: **Lexer Properties Tuning:** Set property `"lexer.rust.fold.comments" = "1"`; assert lexer property is accepted and queryable.
- `ST-S9-007`: **Incremental Styling Boundary:** Edit line 10 in a 1,000-line file; assert styling is invalidated only from line 10 onward.
- `ST-S9-008`: **StyleNeeded Event Generation:** Scroll viewport to unstyled region; assert `StyleNeeded` is emitted with exact byte boundary.
- `ST-S9-009`: **Lexing Latency Budget Gate:** Style a 500-line block on the reference fixture; assert execution time $\le 100$ ms.

### 7.5 ST-S10: Core Event Taxonomy & Mechanics (001–010)
- `ST-S10-001`: **Insert Text Notification:** Insert `"hello"`; assert `TextChanged` event emitted with `InsertText`, length 5, and lines delta 0.
- `ST-S10-002`: **Delete Text Notification:** Delete 10 characters across 2 lines; assert `TextChanged` emitted with `DeleteText`, length 10, lines delta -1.
- `ST-S10-003`: **Caret Movement Events:** Move caret across lines; assert `CaretMoved` contains exact line, column, and byte position.
- `ST-S10-004`: **Selection Change Events:** Drag selection from byte 10 to byte 25; assert `SelectionChanged` has anchor 10 and caret 25.
- `ST-S10-005`: **Event Ordering Guarantees:** On character typing, assert `TextChanged` precedes `CaretMoved` and both precede paint events.
- `ST-S10-006`: **Focus Change Events:** Transfer focus to and from the control; assert `FocusChanged` matches active focus ring state.
- `ST-S10-007`: **Event Mask Filtering:** Set event mask to suppress `CaretMoved`; assert typing emits `TextChanged` but suppresses `CaretMoved`.
- `ST-S10-008`: **Batch Coalescing (Freeze/Thaw):** Enclose 50 individual edits in `freeze()` / `thaw()`; assert exactly one coalesced `TextChanged` event emitted on `thaw()`.
- `ST-S10-009`: **Async Error Notification:** Trigger simulated engine error; assert `ErrorOccurred` delivers structured error description.
- `ST-S10-010`: **Parent Teardown Cleanliness:** Destroy parent window while StyledText events are pending; assert all queued events drain cleanly without use-after-free.

---

## 8. Screen Reader, Theming & Accessibility

1. **Screen Reader Text Attributes:**
   - Text styles (bold, italic, underline, syntax kind) map to platform accessibility attribute runs (`IAccessible2`, `UIA_FontWeightAttributeId`, `NSFontAttributeName`).
   - The active caret line exposes `AccessibleState::Selected` or announces the active line number upon navigation.
2. **Accessible Indentation Announcements:**
   - When navigating with a screen reader, lines with indentation changes announce their indentation depth (e.g. *"Indented 2 tabs"*, *"Indented 4 spaces"*).
3. **High-Contrast Theme Adaptation:**
   - In system High Contrast mode (Windows High Contrast, GTK High Contrast), syntax foreground colors map to system palette tokens (`WindowText`, `HighlightText`), while background fills default to transparent or high-contrast backgrounds to maintain minimum $7:1$ contrast ratios.
4. **Zoom & DPI Synchronization:**
   - Zoom level adjustments via `Ctrl + Plus` / `Ctrl + Minus` or mouse wheel zoom update text scaling synchronously with system accessibility magnification tools.

---

## 9. Verification & Conclusion

This decision contract establishes the authoritative specification for **B-080 (`ST-003`)**. By ratifying strongly typed domain models, viewport-first incremental styling, and rigorous performance budgets, `native-gui-rs` provides a modern text presentation foundation that avoids historical Scintilla traps while ensuring seamless cross-platform parity on Windows, Linux, and macOS.
