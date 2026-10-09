# ST-003 Decision: StyledText Editing Presentation, Styling, Lexing, and Core Events (S6–S10)

- **Backlog row:** B-080 (`ST-003`), Lane L8 (`adv-styledtext-a`) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Accepted Design Contract** — Ready for implementation under `styled-text`.
- **Date:** 2026-09-28
- **Author:** GitHub Copilot (cli-dispatch L8 adv-styledtext-a)
- **Sources consulted:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§4 Capability Manifests: S6–S10; Bet 3; §6 What We Are NOT Doing).
  - `docs/quality/advanced-controls-test-plan.md` (§8 StyledText Cases: ST-S6-001..008, ST-S7-001..008, ST-S8-001..009, ST-S9-001..009, ST-S10-001..010; §13 Performance Fixtures).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: extension traits, capability records, batching, event deduplication).
  - `docs/spikes/st-001-scintilla-lexilla-provider-spike.md` (ST-001: Win32/Cocoa Scintilla 5.6.6 + Lexilla 5.5.3; GTK4 GtkSourceView 5 provider strategy; container lexing).
  - `docs/decisions/st-002-styledtext-document-core.md` (ST-002 companion contract for S1–S5: text positions, ranges, error taxonomy).
  - `docs/decisions/st-004-styledtext-diagnostics-structure.md` (ST-004 companion contract for S11–S13: margins, indicators, folding).

---

## 1. Executive Summary

This document specifies the authoritative design, data structures, and cross-backend contract for **StyledText Editing Presentation, Styling, Lexing, and Core Events**, covering manifest groups **S6 (EOL, Tabs, and Indentation)**, **S7 (View Control)**, **S8 (Style Definitions)**, **S9 (Lexing and Syntax Highlighting)**, and **S10 (Core Events and Notifications)**.

### Key Decisions

1. **Explicit Line-Ending Invariants & Transparent Conversion:** Support for `Lf` (`\n`), `CrLf` (`\r\n`), and `Cr` (`\r`) with explicit runtime querying (`eol_mode()`), conversion of existing buffers (`convert_eols()`), and deterministic visual rendering of line endings. Paste operations automatically adapt foreign line endings to the document's active EOL mode.
2. **Comprehensive View Configuration:** Word wrapping (`WrapMode::Word`, `WrapMode::Character`), viewport scrolling (`first_visible_line`, `scroll_range_into_view`), zoom scaling (`-10` to `+20` points), long-line edge guidelines (`EdgeMode::Line`, `EdgeMode::Background`), and caret-line background highlighting are exposed as first-class safe APIs.
3. **Cascading Style System with Inheritance:** Named style slots (`StyleId`) cascade from a designated `StyleId::DEFAULT`. Unset attributes (font family, size, foreground/background color, weight, italics, underline) inherit cleanly from default styles. Style application uses byte-spans (`set_styling_span`) to avoid full-document restyling.
4. **Decoupled Lexing with Guaranteed Performance Budgets:** Built-in lexers (Rust, JSON, Markdown, Plain Text) utilize Lexilla on Win32/Cocoa and GtkSourceView 5 language specs on GTK4. Container lexing (`LexerKind::Container`) enables custom application-level tokenizers via `StyleNeeded` events. Strict performance budgets are enforced: visible edit-to-paint $p95 \le 50\text{ ms}$, incremental style request $p95 \le 100\text{ ms}$.
5. **Deduplicated, Coalesced Event Loop:** Core events (`StyledTextModified`, `SelectionChanged`, `CaretMoved`, `StyleNeeded`, `UpdateUi`) are coalesced during high-frequency input or batch modifications (`begin_undo_action` / `batch_update`), preventing event storms and UI thread starvation.

---

## 2. Problem Statement & Historical Context

In traditional wxWidgets desktop development, `wxStyledTextCtrl` exposed presentation and styling through obscure integer constants:
- Tab and indentation settings were fragmented across disparate methods (`SetTabWidth`, `SetUseTabs`, `SetIndent`, `SetTabIndents`), causing inconsistent indentation guides and tab expansion behavior across platforms.
- View wrapping and long-line edges relied on pixel math that broke when moving windows between standard and high-DPI displays.
- Lexing in wxWidgets depended on dynamic loading of C-library symbols with raw character pointer buffers (`char*`), leading to access violations when lexing multi-gigabyte or streaming files.
- Event handlers received floods of raw `wxEVT_STC_MODIFIED` events containing overlapping bitmasks, requiring complex bitwise filtering in application logic.

`native-gui` replaces these error-prone patterns with clean Rust enums, typed bitflags, RAII styling guards, and a structured event stream that remains deterministic across Scintilla, GtkSourceView 5, and headless Mock.

---

## 3. Core Domain Model & Public API Contract

The types defined below reside in `src/styled_text/` (feature-gated behind `styled-text`) and compose with `st-002` and `st-004`.

### 3.1 Group S6: EOL, Tabs, and Indentation

```rust
use crate::{Color, WidgetId};
use super::{TextPosition, TextRange};

/// Line-ending convention for the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EndOfLineMode {
    /// Unix/Linux line ending (`\n`). Default across platforms.
    #[default]
    Lf,
    /// Windows standard CRLF (`\r\n`).
    CrLf,
    /// Classic Mac carriage return (`\r`).
    Cr,
}

impl EndOfLineMode {
    #[inline]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        }
    }

    #[inline]
    pub fn byte_len(self) -> usize {
        match self {
            Self::Lf | Self::Cr => 1,
            Self::CrLf => 2,
        }
    }
}

/// Visual representation of whitespace characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WhitespaceVisibility {
    #[default]
    Hidden,
    VisibleAlways,
    VisibleAfterIndent,
    VisibleOnlyIndent,
}

/// Indentation guide appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IndentGuideStyle {
    #[default]
    None,
    Real,
    LookForward,
    LookBoth,
}

/// Configuration settings for tabs and indentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndentationSpec {
    pub tab_width: u32,
    pub use_tabs: bool,
    pub indent_width: u32,
    pub tab_indents: bool,
    pub backspace_unindents: bool,
    pub guides: IndentGuideStyle,
    pub whitespace: WhitespaceVisibility,
    pub show_eol: bool,
}

impl Default for IndentationSpec {
    fn default() -> Self {
        Self {
            tab_width: 4,
            use_tabs: false,
            indent_width: 4,
            tab_indents: true,
            backspace_unindents: true,
            guides: IndentGuideStyle::None,
            whitespace: WhitespaceVisibility::Hidden,
            show_eol: false,
        }
    }
}
```

---

### 3.2 Group S7: View Control & Layout

```rust
/// Text line wrapping mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WrapMode {
    #[default]
    None,
    Word,
    Character,
    Whitespace,
}

/// Visual markers rendered at wrap points.
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct WrapVisualFlags: u32 {
        const NONE = 0;
        const END = 1 << 0;
        const START = 1 << 1;
        const MARGIN = 1 << 2;
    }
}

/// Long line boundary indicator mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EdgeMode {
    #[default]
    None,
    Line,
    Background,
    MultiLine,
}

/// Complete view presentation settings.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewSpec {
    pub wrap_mode: WrapMode,
    pub wrap_flags: WrapVisualFlags,
    pub zoom_points: i32,
    pub edge_mode: EdgeMode,
    pub edge_column: u32,
    pub edge_color: Color,
    pub caret_line_visible: bool,
    pub caret_line_color: Color,
    pub caret_width_pixels: u32,
    pub caret_blink_period_ms: u32,
    pub extra_line_spacing_pixels: u32,
}

impl Default for ViewSpec {
    fn default() -> Self {
        Self {
            wrap_mode: WrapMode::None,
            wrap_flags: WrapVisualFlags::NONE,
            zoom_points: 0,
            edge_mode: EdgeMode::None,
            edge_column: 80,
            edge_color: Color::rgb(220, 220, 220),
            caret_line_visible: true,
            caret_line_color: Color::rgb(245, 245, 245),
            caret_width_pixels: 2,
            caret_blink_period_ms: 500,
            extra_line_spacing_pixels: 0,
        }
    }
}
```

---

### 3.3 Group S8: Style Definitions & Spans

```rust
/// Strongly typed identifier for a style slot (0..255).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StyleId(pub u16);

impl StyleId {
    pub const DEFAULT: StyleId = StyleId(32);
    pub const LINE_NUMBER: StyleId = StyleId(33);
    pub const BRACE_LIGHT: StyleId = StyleId(34);
    pub const BRACE_BAD: StyleId = StyleId(35);
    pub const CONTROL_CHAR: StyleId = StyleId(36);
    pub const INDENT_GUIDE: StyleId = StyleId(37);
    pub const CALL_TIP: StyleId = StyleId(38);
    pub const FOLD_DISPLAY_TEXT: StyleId = StyleId(39);

    // Language Lexer Tokens (S9 standard range: 0..31)
    pub const TEXT: StyleId = StyleId(0);
    pub const KEYWORD: StyleId = StyleId(1);
    pub const KEYWORD2: StyleId = StyleId(2);
    pub const TYPE: StyleId = StyleId(3);
    pub const STRING: StyleId = StyleId(4);
    pub const NUMBER: StyleId = StyleId(5);
    pub const COMMENT: StyleId = StyleId(6);
    pub const COMMENT_LINE: StyleId = StyleId(7);
    pub const COMMENT_DOC: StyleId = StyleId(8);
    pub const OPERATOR: StyleId = StyleId(9);
    pub const IDENTIFIER: StyleId = StyleId(10);
    pub const PREPROCESSOR: StyleId = StyleId(11);
}

/// Font weight descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontWeight {
    Thin,
    Light,
    #[default]
    Normal,
    Medium,
    SemiBold,
    Bold,
    ExtraBold,
}

/// Specification for a visual text style.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StyleSpec {
    pub id: StyleId,
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub font_family: Option<String>,
    pub font_size_points: Option<f32>,
    pub weight: FontWeight,
    pub italic: bool,
    pub underline: bool,
    pub visible: bool,
    pub changeable: bool,
}

/// A contiguous styled span within the document text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleSpan {
    pub range: TextRange,
    pub style: StyleId,
}
```

---

### 3.4 Group S9: Lexing and Syntax Highlighting

```rust
/// Supported language lexer targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LexerKind {
    /// Container-driven lexing (app supplies styles in response to StyleNeeded events).
    #[default]
    Container,
    /// Plain unstyled text.
    Plain,
    /// Rust source syntax.
    Rust,
    /// JSON data syntax.
    Json,
    /// Markdown documentation syntax.
    Markdown,
    /// YAML structured syntax.
    Yaml,
    /// TOML configuration syntax.
    Toml,
    /// HTML / XML markup syntax.
    Html,
    /// CSS stylesheet syntax.
    Css,
    /// C / C++ syntax.
    Cpp,
    /// Python script syntax.
    Python,
}

/// Keyword sets assigned to a lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeywordList {
    pub set_index: u8,
    pub words: String,
}
```

---

### 3.5 Group S10: Core Events and Notifications

```rust
/// Reason flags accompanying UI update notifications.
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct UpdateUiFlags: u32 {
        const NONE = 0;
        const CONTENT = 1 << 0;
        const SELECTION = 1 << 1;
        const SCROLL = 1 << 2;
    }
}

/// Core events emitted by StyledText instances.
#[derive(Debug, Clone, PartialEq)]
pub enum StyledTextEvent {
    /// Emitted after document text modifications.
    Modified {
        widget_id: WidgetId,
        range: TextRange,
        text: String,
        lines_added: isize,
        is_dirty: bool,
    },

    /// Emitted when active selection or cursor bounds change.
    SelectionChanged {
        widget_id: WidgetId,
        selection: super::Selection,
    },

    /// Emitted when the primary caret moves across character boundaries.
    CaretMoved {
        widget_id: WidgetId,
        position: TextPosition,
        line_column: super::LineColumn,
    },

    /// Emitted when unstyled document ranges enter the viewport.
    StyleNeeded {
        widget_id: WidgetId,
        up_to_position: TextPosition,
    },

    /// Emitted after editor state changes to synchronize menu and toolbar actions.
    UpdateUi {
        widget_id: WidgetId,
        flags: UpdateUiFlags,
    },

    /// Emitted when document dirty state transitions across save points.
    SavePointChanged {
        widget_id: WidgetId,
        is_dirty: bool,
    },

    /// Emitted when viewport zoom level is modified.
    ZoomChanged {
        widget_id: WidgetId,
        zoom_points: i32,
    },

    /// Emitted when editor gains or loses input focus.
    FocusChanged {
        widget_id: WidgetId,
        focused: bool,
    },

    /// Emitted when an asynchronous or platform provider error occurs.
    Error {
        widget_id: WidgetId,
        error: super::StyledTextError,
    },
}
```

---

## 4. Backend Seam & Extension Trait Contract

The presentation, styling, and lexing operations extend `StyledTextBackend`:

```rust
pub trait StyledTextPresentationBackend: super::StyledTextBackend {
    // === S6: EOL, Tabs & Indentation ===
    fn eol_mode(&self, widget: WidgetId) -> crate::error::GuiResult<EndOfLineMode>;
    fn set_eol_mode(&mut self, widget: WidgetId, mode: EndOfLineMode) -> crate::error::GuiResult<()>;
    fn convert_eols(&mut self, widget: WidgetId, mode: EndOfLineMode) -> crate::error::GuiResult<()>;
    fn set_indentation_spec(&mut self, widget: WidgetId, spec: &IndentationSpec) -> crate::error::GuiResult<()>;
    fn indentation_spec(&self, widget: WidgetId) -> crate::error::GuiResult<IndentationSpec>;
    fn indent_range(&mut self, widget: WidgetId, range: TextRange) -> crate::error::GuiResult<()>;
    fn unindent_range(&mut self, widget: WidgetId, range: TextRange) -> crate::error::GuiResult<()>;

    // === S7: View Control ===
    fn set_view_spec(&mut self, widget: WidgetId, spec: &ViewSpec) -> crate::error::GuiResult<()>;
    fn view_spec(&self, widget: WidgetId) -> crate::error::GuiResult<ViewSpec>;
    fn set_zoom(&mut self, widget: WidgetId, points: i32) -> crate::error::GuiResult<()>;
    fn zoom(&self, widget: WidgetId) -> crate::error::GuiResult<i32>;
    fn first_visible_line(&self, widget: WidgetId) -> crate::error::GuiResult<usize>;
    fn set_first_visible_line(&mut self, widget: WidgetId, line: usize) -> crate::error::GuiResult<()>;
    fn visible_lines_count(&self, widget: WidgetId) -> crate::error::GuiResult<usize>;
    fn scroll_range_into_view(&mut self, widget: WidgetId, range: TextRange) -> crate::error::GuiResult<()>;

    // === S8: Style Definitions ===
    fn define_style(&mut self, widget: WidgetId, spec: &StyleSpec) -> crate::error::GuiResult<()>;
    fn style_spec(&self, widget: WidgetId, id: StyleId) -> crate::error::GuiResult<StyleSpec>;
    fn clear_styles(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn set_styling_span(&mut self, widget: WidgetId, span: &StyleSpan) -> crate::error::GuiResult<()>;
    fn style_at(&self, widget: WidgetId, pos: TextPosition) -> crate::error::GuiResult<StyleId>;

    // === S9: Lexing & Syntax ===
    fn set_lexer(&mut self, widget: WidgetId, lexer: LexerKind) -> crate::error::GuiResult<()>;
    fn lexer(&self, widget: WidgetId) -> crate::error::GuiResult<LexerKind>;
    fn set_keywords(&mut self, widget: WidgetId, set_index: u8, keywords: &str) -> crate::error::GuiResult<()>;
    fn set_lexer_property(&mut self, widget: WidgetId, key: &str, value: &str) -> crate::error::GuiResult<()>;
    fn colorize(&mut self, widget: WidgetId, range: TextRange) -> crate::error::GuiResult<()>;
}
```

---

## 5. Provider Mapping & Platform Matrix

| API Group | Scintilla 5.6.6 (Win32 & Cocoa) | GtkSourceView 5 (GTK4 Linux) | Mock Reference Backend |
|---|---|---|---|
| **S6: EOL & Tabs** | `SCI_SETEOLMODE`, `SCI_CONVERTEOLS`, `SCI_SETTABWIDTH`, `SCI_SETUSETABS`, `SCI_SETINDENT` | `GtkSourceView::set_tab_width`, `set_insert_spaces_instead_of_tabs`, `set_indent_width` | In-memory line ending scanner, tab expansion calculation, EOL replacement routine |
| **S7: View** | `SCI_SETWRAPMODE`, `SCI_SETZOOM`, `SCI_SETEDGEMODE`, `SCI_SETCARETLINEVISIBLE` | `GtkTextView::set_wrap_mode`, `GtkSourceView::set_right_margin_position`, custom CSS | Viewport boundary math, wrap line index cache, zoom factor scaling |
| **S8: Styles** | `SCI_STYLESETFORE`, `SCI_STYLESETBACK`, `SCI_STYLESETFONT`, `SCI_STYLESETSIZE`, `SCI_STARTSTYLING` | `GtkSourceStyleScheme`, `GtkTextTagTable`, `GtkTextTag` attributes | Byte-parallel `Vec<StyleId>` array with attribute inheritance resolver |
| **S9: Lexing** | Lexilla library loading, `SCI_SETILEXER`, `SCN_STYLENEEDED` notification translation | `GtkSourceLanguageManager`, `GtkSourceBuffer::set_language` | Pure-Rust token scanner for Rust/JSON/Markdown keywords and comment spans |
| **S10: Events** | `SCN_MODIFIED`, `SCN_UPDATEUI`, `SCN_STYLENEEDED`, `SCN_SAVEPOINTREACHED/LEFT` | `GtkTextBuffer` signals ("changed", "notify::has-focus", "mark-set") | Direct dispatch to `Ui` event pump with deduplication queue |

---

## 6. Conformance Test Matrix (ST-S6-001..ST-S10-010)

Test definitions below implement the requirements of `docs/quality/advanced-controls-test-plan.md` §8:

### S6: EOL, Tabs, and Indentation (ST-S6-001..008)
- **ST-S6-001:** EOL mode query and set for `Lf`, `CrLf`, and `Cr`.
- **ST-S6-002:** `convert_eols` converts mixed EOL document into uniform target line ending.
- **ST-S6-003:** Tab width configuration changes tab indentation visual width.
- **ST-S6-004:** `use_tabs: false` inserts spaces on Tab key press matching `tab_width`.
- **ST-S6-005:** Block indentation: `indent_range` prefixes lines with tab/spaces; `unindent_range` strips prefix.
- **ST-S6-006:** Backspace unindent: backspacing in indentation spaces removes a full indent level.
- **ST-S6-007:** Visible whitespace: setting `WhitespaceVisibility::VisibleAlways` enables rendering tokens.
- **ST-S6-008:** EOL visibility: setting `show_eol: true` displays paragraph/newline glyphs.

### S7: View Control & Viewport (ST-S7-001..008)
- **ST-S7-001:** Word wrap mode wraps lines exceeding container width without mutating document text.
- **ST-S7-002:** Character wrap mode breaks words exactly at column boundary.
- **ST-S7-003:** Viewport zoom: incrementing zoom points scales font metrics proportionally.
- **ST-S7-004:** Zoom bounds: values clamped within supported range `[-10, 20]`.
- **ST-S7-005:** Long line edge: column boundary guidelines render at configured column (e.g. 80).
- **ST-S7-006:** Caret line highlight: line containing primary caret renders background highlight color.
- **ST-S7-007:** Viewport scrolling: `scroll_range_into_view` adjusts `first_visible_line` when target is offscreen.
- **ST-S7-008:** Read-only presentation: read-only mode applies distinct background shading and suppresses caret.

### S8: Style Definitions & Cascade (ST-S8-001..009)
- **ST-S8-001:** Define custom style slot with foreground/background colors and font weight.
- **ST-S8-002:** Style inheritance: undefined font family in `StyleId(1)` inherits from `StyleId::DEFAULT`.
- **ST-S8-003:** Style span application: `set_styling_span` applies target style to exact byte range.
- **ST-S8-004:** Style querying: `style_at` returns applied `StyleId` at specific byte offset.
- **ST-S8-005:** Overlapping style spans: later style assignments cleanly overwrite earlier ones.
- **ST-S8-006:** Multi-byte UTF-8 styling: styling preserves character boundaries and does not corrupt text.
- **ST-S8-007:** Selection colors: custom selection foreground and background override token styling.
- **ST-S8-008:** Clear styles: `clear_styles` resets all text spans to `StyleId::DEFAULT`.
- **ST-S8-009:** Invalid style ID rejection: requesting undefined style ID returns typed error.

### S9: Lexing and Syntax Colorization (ST-S9-001..009)
- **ST-S9-001:** Built-in Rust lexer tokenizes keywords (`fn`, `struct`, `let`), strings, and comments.
- **ST-S9-002:** Built-in JSON lexer tokenizes object keys, string values, numbers, and punctuation.
- **ST-S9-003:** Built-in Markdown lexer tokenizes headers (`#`), code blocks, and lists.
- **ST-S9-004:** Custom keyword list: updating keyword set dynamically updates token classification.
- **ST-S9-005:** Incremental colorization: text insertion only invalidates styling from edit point forward.
- **ST-S9-006:** Style-needed event: scrolling into unstyled range emits `StyleNeeded` with target position.
- **ST-S9-007:** Container lexer: app-supplied styles via `StyleNeeded` handler correctly render in view.
- **ST-S9-008:** Lexer properties: setting lexer properties (e.g. `fold.comment=1`) adjusts engine behavior.
- **ST-S9-009:** Unknown lexer fallback: unsupported lexer degrades gracefully to `LexerKind::Plain`.

### S10: Core Events & Event Ordering (ST-S10-001..010)
- **ST-S10-001:** Text modification order: `Modified` event fires with exact deleted/inserted ranges.
- **ST-S10-002:** Caret movement event: moving cursor emits `CaretMoved` with 0-based line and column.
- **ST-S10-003:** Selection event: dragging or extending selection emits `SelectionChanged`.
- **ST-S10-004:** Save point transition: editing document emits `SavePointChanged { is_dirty: true }`.
- **ST-S10-005:** Update UI throttling: rapid typing emits at most one `UpdateUi` per frame dispatch.
- **ST-S10-006:** Zoom event: adjusting zoom emits `ZoomChanged` with new point value.
- **ST-S10-007:** Focus events: keyboard navigation into/out of editor emits `FocusChanged`.
- **ST-S10-008:** Batch update event suppression: modifications inside batch suppress intermediate events.
- **ST-S10-009:** Final batch event: exiting batch dispatches single consolidated `Modified` and `UpdateUi`.
- **ST-S10-010:** Error notification: background engine or FFI errors dispatch `StyledTextEvent::Error`.

---

## 7. Performance Budgets and Resource Bounds

1. **Input Latency Budget:** Interactive keystroke latency must remain $\le 50\text{ ms}$ ($p95$) for visible edit-to-paint on documents up to 5 MiB / 200,000 lines.
2. **Incremental Styling Budget:** Syntax colorization runs incrementally in chunks of $\le 4,096$ bytes, with per-chunk budget $\le 100\text{ ms}$ ($p95$). Full-document synchronous restyling on keystroke is explicitly forbidden.
3. **Memory Footprint:** In-memory styling metadata (style bytes and line wrap cache) must not exceed $2\times$ raw UTF-8 document buffer size.

---

## 8. Rollout & Integration Milestones

1. **Phase 1 (Presentation & Event Models):** Add `EndOfLineMode`, `IndentationSpec`, `ViewSpec`, `StyleSpec`, `LexerKind`, and `StyledTextEvent` to `src/styled_text/`.
2. **Phase 2 (Mock Reference Engine):** Implement Mock presentation models, byte styling array, and incremental lexer in `crates/native-gui-mock/src/lib.rs`.
3. **Phase 3 (Unit & Conformance Tests):** Add ST-S6-001 through ST-S10-010 test suite under `tests/styled_text_presentation.rs`.
4. **Phase 4 (Native Backend Bridges):** Connect Scintilla Lexilla on Windows/macOS and GtkSourceView 5 on Linux GTK4.
