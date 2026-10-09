# ST-002 Decision: StyledText Document Core, Selection, Undo, Search, and Commands (S1–S5)

- **Backlog row:** B-079 (`ST-002`), Lane L8 (`adv-styledtext-a`) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Accepted Design Contract** — Ready for implementation under `styled-text`.
- **Date:** 2026-09-28
- **Author:** GitHub Copilot (cli-dispatch L8 adv-styledtext-a)
- **Sources consulted:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§4 Capability Manifests: S1–S5; Bet 3; §6 What We Are NOT Doing).
  - `docs/quality/advanced-controls-test-plan.md` (§8 StyledText Cases: ST-S1-001..010, ST-S2-001..009, ST-S3-001..008, ST-S4-001..010, ST-S5-001..008).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: extension traits, capability records, no silent no-ops, operation correlation).
  - `docs/spikes/st-001-scintilla-lexilla-provider-spike.md` (ST-001: Win32/Cocoa Scintilla 5.6.6 + Lexilla 5.5.3 vendored prototype; GTK4 GtkSourceView 5 provider strategy; licensing & packaging).
  - `docs/decisions/st-004-styledtext-diagnostics-structure.md` (Companion ST-004 decision contract for S11–S13: trait conventions, naming, error semantics).

---

## 1. Executive Summary

This document establishes the authoritative architecture, data structures, and cross-backend contract for the **StyledText Document Core**, covering manifest groups **S1 (Document Editing)**, **S2 (Caret and Selection)**, **S3 (Undo and Save Points)**, **S4 (Search and Replace)**, and **S5 (Clipboard and Commands)**.

### Key Decisions

1. **UTF-8 Byte Position Contract with Strict Boundary Validation:** All document offsets, ranges, and lengths in public APIs are 0-based byte offsets into UTF-8 encoded text. Any request passing an offset that falls inside a multi-byte UTF-8 sequence or exceeds document length is rejected with a typed error (`GuiError::OutOfBounds` or `StyledTextError::InvalidUtf8Boundary`) rather than corrupting memory or snapping silently.
2. **First-Class Transactional History & Save Points:** Undo and redo actions support both discrete fine-grained operations and composite grouped transactions (`begin_undo_action` / `end_undo_action`). Save points track modification states against durable storage, dispatching `SavePointReached` and `SavePointLeft` events.
3. **Rust-Native In-Memory Reference Model for Headless Conformance:** Mock implements a complete, dependency-free reference text buffer with full editing, line-indexing, caret/selection, undo/redo trees, regex search, and clipboard emulation, enabling 100% of L1/L2 conformance suites to pass headless on Linux, Windows, and macOS CI.
4. **Target-Based High-Performance Search & Replacement:** Text search uses explicit search ranges and typed `SearchFlags` (case sensitivity, whole-word matching, regular expressions). Regex search supports target substitution with numbered capture references (`$1`..`$9`).
5. **Decoupled Command Architecture & Configurable Keymaps:** Standard editing actions (navigation, selection expansion, deletion, clipboard, undo/redo) are represented as typed `EditorCommand` enum variants. The default keybindings mirror workstation desktop standards with support for custom binding overlays.
6. **Provider Mapping Fidelity Without Message Leaks:** Native providers (Scintilla 5.6.6 on Windows/macOS, GtkSourceView 5 on Linux GTK4) map to the safe `StyledTextBackend` trait. Scintilla's legacy 32-bit integer commands (`SCI_*`) and raw pointers are strictly encapsulated within backend implementations.

---

## 2. Problem Statement & Design Motivation

In `wxWidgets`, `wxStyledTextCtrl` exposed raw Scintilla messages directly (`SendMsg(SCI_...)`) using signed integer positions (`int`), which created substantial hazards:
- In mixed Unicode text, byte indices vs. UTF-16 code units vs. Unicode character counts were frequently conflated, causing severe buffer overflows and crashes.
- Undo transactions lacked RAII safety, leading to mismatched begin/end pairs that permanently corrupted the undo buffer.
- Search and replace routines relied on global internal state targets (`SCI_SETTARGETSTART`, `SCI_SETTARGETEND`), resulting in race conditions and reentrancy bugs during background tasks or event callbacks.
- On Linux GTK4, Scintilla's lack of GTK4 support (ST-001 finding) necessitates an alternative engine (GtkSourceView 5); exposing Scintilla message IDs directly would make cross-platform GTK4 parity impossible.

`native-gui` addresses these challenges by defining an immutable, strongly-typed document contract centered on Rust idioms, providing safe abstraction layers that compile cleanly to Scintilla, GtkSourceView 5, and headless Mock.

---

## 3. Core Domain Model & Public API Contract

The types defined below reside in `src/styled_text/` (feature-gated behind `styled-text`) and are exposed through the library prelude when enabled.

### 3.1 Group S1: Document Editing

#### Positions and Ranges

```rust
use crate::WidgetId;

/// A 0-based byte position within the UTF-8 document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TextPosition(pub usize);

impl TextPosition {
    pub const ZERO: TextPosition = TextPosition(0);
    
    #[inline]
    pub fn as_usize(self) -> usize {
        self.0
    }
}

/// A contiguous half-open span of text `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TextRange {
    pub start: TextPosition,
    pub end: TextPosition,
}

impl TextRange {
    #[inline]
    pub fn new(start: TextPosition, end: TextPosition) -> Self {
        debug_assert!(start <= end, "TextRange start must be <= end");
        Self { start, end }
    }

    #[inline]
    pub fn from_bounds(start_byte: usize, end_byte: usize) -> Self {
        Self::new(TextPosition(start_byte), TextPosition(end_byte))
    }

    #[inline]
    pub fn len(self) -> usize {
        self.end.0.saturating_sub(self.start.0)
    }

    #[inline]
    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    #[inline]
    pub fn contains(self, pos: TextPosition) -> bool {
        pos >= self.start && pos < self.end
    }
}

/// Details of a modification applied to the document text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextModification {
    pub range: TextRange,
    pub text: String,
    pub lines_added: isize,
    pub undo: bool,
}
```

#### Document Error Taxonomy

```rust
/// Typed errors returned by StyledText document operations.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StyledTextError {
    #[error("Document is in read-only mode")]
    ReadOnly,

    #[error("Position {0} falls within a multi-byte UTF-8 sequence boundary")]
    InvalidUtf8Boundary(usize),

    #[error("Range [{start}, {end}) is out of bounds for document of length {length}")]
    OutOfBounds { start: usize, end: usize, length: usize },

    #[error("Invalid regular expression pattern: {0}")]
    InvalidRegex(String),

    #[error("Clipboard operation failed: {0}")]
    ClipboardError(String),

    #[error("Mismatched undo transaction boundary (depth={0})")]
    UndoTransactionError(usize),
}
```

---

### 3.2 Group S2: Caret and Selection

#### Caret and Coordinate Conversion

```rust
/// Position representation in 0-based line and character column coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LineColumn {
    /// 0-based logical line index.
    pub line: usize,
    /// 0-based character (code point) column index.
    pub column: usize,
    /// 0-based byte offset from the start of the line.
    pub byte_offset_in_line: usize,
}

/// Primary document selection state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Selection {
    /// Stationary anchor point of the selection.
    pub anchor: TextPosition,
    /// Active moving end (caret position) of the selection.
    pub caret: TextPosition,
}

impl Selection {
    #[inline]
    pub fn collapsed(pos: TextPosition) -> Self {
        Self { anchor: pos, caret: pos }
    }

    #[inline]
    pub fn is_collapsed(self) -> bool {
        self.anchor == self.caret
    }

    #[inline]
    pub fn range(self) -> TextRange {
        if self.anchor <= self.caret {
            TextRange::new(self.anchor, self.caret)
        } else {
            TextRange::new(self.caret, self.anchor)
        }
    }

    #[inline]
    pub fn is_forward(self) -> bool {
        self.caret >= self.anchor
    }
}
```

---

### 3.3 Group S3: Undo Transactions and Save Points

```rust
/// Token representing an active grouped undo transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UndoTransactionToken(pub u64);

/// Save point state transition event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavePointEvent {
    pub widget_id: WidgetId,
    pub is_dirty: bool,
}
```

---

### 3.4 Group S4: Search and Replace

```rust
bitflags::bitflags! {
    /// Bitflags controlling text search semantics.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct SearchFlags: u32 {
        const NONE = 0;
        const MATCH_CASE = 1 << 0;
        const WHOLE_WORD = 1 << 1;
        const WORD_START = 1 << 2;
        const REGEX = 1 << 3;
        const REGEX_POSIX = 1 << 4;
        const BACKWARD = 1 << 5;
    }
}

/// Result of a successful search operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub range: TextRange,
    pub captured_text: String,
    pub submatches: Vec<TextRange>,
}
```

---

### 3.5 Group S5: Clipboard & Typed Commands

```rust
/// Typed commands representing user and programmatic editing operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditorCommand {
    // Navigation
    CharLeft,
    CharRight,
    CharLeftExtend,
    CharRightExtend,
    WordLeft,
    WordRight,
    WordLeftExtend,
    WordRightExtend,
    LineUp,
    LineDown,
    LineUpExtend,
    LineDownExtend,
    LineStart,
    LineEnd,
    LineStartExtend,
    LineEndExtend,
    DocumentStart,
    DocumentEnd,
    DocumentStartExtend,
    DocumentEndExtend,
    PageUp,
    PageDown,
    PageUpExtend,
    PageDownExtend,

    // Deletion
    DeleteBack,
    DeleteForward,
    DeleteWordLeft,
    DeleteWordRight,
    DeleteLineLeft,
    DeleteLineRight,

    // Insertion
    NewLine,
    Tab,
    BackTab,

    // Clipboard & Selection
    Cut,
    Copy,
    Paste,
    SelectAll,
    ClearSelection,

    // History
    Undo,
    Redo,

    // View
    ScrollLineUp,
    ScrollLineDown,
    CenterCaret,
}

/// Key combination bound to an editor command.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyBinding {
    pub key: crate::events::KeyCode,
    pub modifiers: crate::events::Modifiers,
}
```

---

## 4. Backend Seam & Extension Trait Contract

Per `ADV-002`, advanced controls implement backend extension traits. The S1–S5 core operations are declared on `StyledTextBackend`:

```rust
pub trait StyledTextBackend: crate::ui::Backend {
    // === S1: Document Editing ===
    fn get_text(&self, widget: WidgetId) -> crate::error::GuiResult<String>;
    fn set_text(&mut self, widget: WidgetId, text: &str) -> crate::error::GuiResult<()>;
    fn text_length(&self, widget: WidgetId) -> crate::error::GuiResult<usize>;
    fn get_text_range(&self, widget: WidgetId, range: TextRange) -> crate::error::GuiResult<String>;
    fn insert_text(&mut self, widget: WidgetId, pos: TextPosition, text: &str) -> crate::error::GuiResult<()>;
    fn append_text(&mut self, widget: WidgetId, text: &str) -> crate::error::GuiResult<()>;
    fn delete_range(&mut self, widget: WidgetId, range: TextRange) -> crate::error::GuiResult<()>;
    fn replace_range(&mut self, widget: WidgetId, range: TextRange, text: &str) -> crate::error::GuiResult<()>;
    fn clear_all(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn set_read_only(&mut self, widget: WidgetId, read_only: bool) -> crate::error::GuiResult<()>;
    fn is_read_only(&self, widget: WidgetId) -> crate::error::GuiResult<bool>;

    // === S2: Caret & Selection ===
    fn caret_position(&self, widget: WidgetId) -> crate::error::GuiResult<TextPosition>;
    fn set_caret_position(&mut self, widget: WidgetId, pos: TextPosition) -> crate::error::GuiResult<()>;
    fn selection(&self, widget: WidgetId) -> crate::error::GuiResult<Selection>;
    fn set_selection(&mut self, widget: WidgetId, selection: Selection) -> crate::error::GuiResult<()>;
    fn selected_text(&self, widget: WidgetId) -> crate::error::GuiResult<String>;
    fn line_count(&self, widget: WidgetId) -> crate::error::GuiResult<usize>;
    fn line_from_position(&self, widget: WidgetId, pos: TextPosition) -> crate::error::GuiResult<usize>;
    fn position_from_line(&self, widget: WidgetId, line: usize) -> crate::error::GuiResult<TextPosition>;
    fn line_column_from_position(&self, widget: WidgetId, pos: TextPosition) -> crate::error::GuiResult<LineColumn>;
    fn position_from_line_column(&self, widget: WidgetId, line_col: LineColumn) -> crate::error::GuiResult<TextPosition>;
    fn line_range(&self, widget: WidgetId, line: usize) -> crate::error::GuiResult<TextRange>;
    fn goto_line(&mut self, widget: WidgetId, line: usize) -> crate::error::GuiResult<()>;
    fn goto_position(&mut self, widget: WidgetId, pos: TextPosition) -> crate::error::GuiResult<()>;
    fn ensure_caret_visible(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;

    // === S3: Undo & Save Points ===
    fn undo(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn redo(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn can_undo(&self, widget: WidgetId) -> crate::error::GuiResult<bool>;
    fn can_redo(&self, widget: WidgetId) -> crate::error::GuiResult<bool>;
    fn empty_undo_buffer(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn begin_undo_action(&mut self, widget: WidgetId) -> crate::error::GuiResult<UndoTransactionToken>;
    fn end_undo_action(&mut self, widget: WidgetId, token: UndoTransactionToken) -> crate::error::GuiResult<()>;
    fn set_save_point(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn is_dirty(&self, widget: WidgetId) -> crate::error::GuiResult<bool>;

    // === S4: Search & Replace ===
    fn find_text(
        &self,
        widget: WidgetId,
        query: &str,
        range: TextRange,
        flags: SearchFlags,
    ) -> crate::error::GuiResult<Option<SearchMatch>>;
    fn replace_target(
        &mut self,
        widget: WidgetId,
        target: TextRange,
        replacement: &str,
        is_regex: bool,
    ) -> crate::error::GuiResult<usize>;

    // === S5: Clipboard & Commands ===
    fn cut(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn copy(&self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn paste(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn execute_command(&mut self, widget: WidgetId, command: EditorCommand) -> crate::error::GuiResult<()>;
}
```

---

## 5. Provider Mapping & Platform Matrix

| API Group | Scintilla 5.6.6 (Win32 & Cocoa) | GtkSourceView 5 (GTK4 Linux) | Mock Reference Backend |
|---|---|---|---|
| **S1: Editing** | `SCI_SETTEXT`, `SCI_GETTEXT`, `SCI_INSERTTEXT`, `SCI_DELETERANGE`, `SCI_SETREADONLY` | `gtk_text_buffer_set_text`, `gtk_text_buffer_insert`, `gtk_text_buffer_delete`, `gtk_text_view_set_editable` | `MockStyledTextDocument` UTF-8 memory buffer with strict boundary assertions |
| **S2: Caret & Sel** | `SCI_GETCURRENTPOS`, `SCI_SETCURRENTPOS`, `SCI_GETANCHOR`, `SCI_SETSEL`, `SCI_LINEFROMPOSITION` | `GtkTextMark` ("insert" & "selection_bound"), `GtkTextIter` offset/line routines | Stored `Selection { anchor, caret }` with line-index offset cache |
| **S3: Undo** | `SCI_UNDO`, `SCI_REDO`, `SCI_BEGINUNDOACTION`, `SCI_ENDUNDOACTION`, `SCI_SETSAVEPOINT` | `gtk_text_buffer_undo`, `gtk_text_buffer_begin_user_action`, `gtk_source_buffer` modified flag | Stack of delta edits with transaction depth counter and save-point position tag |
| **S4: Search** | `SCI_SETTARGETSTART`, `SCI_SETTARGETEND`, `SCI_SETSEARCHFLAGS`, `SCI_SEARCHINTARGET`, `SCI_REPLACETARGETRE` | `GtkSourceSearchContext`, `GtkSourceSearchSettings`, `GRegex` substitution | Safe Rust regex crate (`regex::Regex`) search engine on document slice |
| **S5: Commands** | Direct message calls (`SCI_CHARLEFT`, `SCI_WORDLEFT`, `SCI_LINEUP`, `SCI_CUT`, `SCI_COPY`, etc.) | GtkTextView standard actions / keybindings (`gtk_text_view_move_cursor`, clipboard API) | Pure command dispatcher mapping `EditorCommand` directly to state mutations |

---

## 6. Conformance Test Matrix (ST-S1-001..ST-S5-008)

Every test ID below corresponds to a required test in `docs/quality/advanced-controls-test-plan.md` §8:

### S1: Document Editing (ST-S1-001..010)
- **ST-S1-001:** Set and get full document text across ASCII, multi-byte UTF-8, and CJK text.
- **ST-S1-002:** Insert text at position 0, middle of line, and document end (`append_text`).
- **ST-S1-003:** Delete range: single character, multi-character, spanning line breaks, and clear-all.
- **ST-S1-004:** Replace range: expand text length, contract text length, same length.
- **ST-S1-005:** UTF-8 boundary safety: assert inserting or deleting at mid-codepoint offset yields `InvalidUtf8Boundary`.
- **ST-S1-006:** Range boundary check: assert out-of-bounds start or end returns `OutOfBounds`.
- **ST-S1-007:** Read-only enforcement: mutating calls return `ReadOnly` error and preserve document text.
- **ST-S1-008:** Embedded NUL policy: inserting `\0` does not truncate text; byte length is preserved.
- **ST-S1-009:** Large document insertion: 1 MiB chunk insertion preserves data integrity and line offsets.
- **ST-S1-010:** Modification events: each change emits a single `TextModification` with correct line delta.

### S2: Caret & Selection (ST-S2-001..009)
- **ST-S2-001:** Caret navigation: position to line/column and line/column to position round-tripping.
- **ST-S2-002:** Caret placement across multi-byte UTF-8 grapheme clusters (never splits characters).
- **ST-S2-003:** Forward selection: anchor < caret; selected text matches range.
- **ST-S2-004:** Backward selection: anchor > caret; selected text matches normalized range.
- **ST-S2-005:** Collapsed selection: setting selection where anchor == caret updates caret and clears selection.
- **ST-S2-006:** Out-of-bounds selection: positions clamped or rejected deterministically.
- **ST-S2-007:** `goto_line` moves caret to first non-whitespace or start of line, updates visible view.
- **ST-S2-008:** Text replacement while selection active replaces selected text and collapses caret to insertion end.
- **ST-S2-009:** Ensure caret visible requests viewport scroll without altering document state.

### S3: Undo Transactions & Save Points (ST-S3-001..008)
- **ST-S3-001:** Single edit undo/redo round-trip preserves exact original text.
- **ST-S3-002:** Grouped transaction: 5 sequential edits within `begin_undo_action` / `end_undo_action` revert in 1 `undo()`.
- **ST-S3-003:** Nested transactions: nested token pairs collapse properly into the outer transaction.
- **ST-S3-004:** Redo truncation: performing an edit after undo truncates redo history.
- **ST-S3-005:** Save point clean state: `set_save_point()` marks dirty = false.
- **ST-S3-006:** Save point dirty transition: first edit after save point emits `SavePointEvent { is_dirty: true }`.
- **ST-S3-007:** Return to save point: undoing back to save point emits `SavePointEvent { is_dirty: false }`.
- **ST-S3-008:** Empty undo buffer: `empty_undo_buffer()` clears history; `can_undo()` becomes false.

### S4: Search & Replace (ST-S4-001..010)
- **ST-S4-001:** Forward literal search with `MATCH_CASE` finds exact match range.
- **ST-S4-002:** Case-insensitive search finds lowercase and uppercase variants.
- **ST-S4-003:** `WHOLE_WORD` search matches identifier boundaries, skips sub-word occurrences.
- **ST-S4-004:** Backward search finds the prior occurrence before start offset.
- **ST-S4-005:** Regex search: basic patterns (e.g., `[0-9]+`) return exact match and submatch ranges.
- **ST-S4-006:** Regex capture replacement: replacing with `$1` substitutes captured subgroup.
- **ST-S4-007:** Zero-length match: regex matching empty line or word boundary does not infinite loop.
- **ST-S4-008:** Search not found: returns `None` without altering caret or selection.
- **ST-S4-009:** Invalid regex: returns `StyledTextError::InvalidRegex` without panicking.
- **ST-S4-010:** Scoped range search: searching within `[pos1, pos2)` ignores matches outside the range.

### S5: Clipboard & Typed Commands (ST-S5-001..008)
- **ST-S5-001:** `copy()` copies active selection to system clipboard; document remains unchanged.
- **ST-S5-002:** `cut()` copies active selection and deletes text; undo restores text and selection.
- **ST-S5-003:** `paste()` inserts clipboard text at caret or replaces active selection.
- **ST-S5-004:** `select_all()` expands selection to `[0, text_length())`.
- **ST-S5-005:** Read-only clipboard interaction: `copy()` succeeds; `cut()` and `paste()` fail or are no-ops.
- **ST-S5-006:** Word navigation commands: `WordLeft` and `WordRight` move caret across whitespace and tokens.
- **ST-S5-007:** Selection extension commands: `CharLeftExtend` and `LineDownExtend` update caret while keeping anchor.
- **ST-S5-008:** Unicode clipboard round-trip: emojis and non-BMP characters round-trip via clipboard accurately.

---

## 7. Accessibility, Safety, and Boundary Invariants

1. **Memory Safety & No Unchecked Slicing:** Text indexing operations must never perform unchecked byte slicing (`&text[start..end]`). All slices must be guarded by `text.is_char_boundary(idx)` checks.
2. **Screen Reader Integration:** Caret navigation triggers OS accessibility caret-moved events (Win32 UIA Text Pattern, GTK AtkText / AccessibleText). Text selections update accessible selection state.
3. **Reentrancy Protection:** All backend callbacks during undo/redo or batch modifications must prevent reentrant mutating calls using an internal modification lock (`is_modifying` flag).

---

## 8. Implementation Rollout Plan

1. **Phase 1 (Mock Reference Core):** Land `src/styled_text/` data structures (`TextPosition`, `TextRange`, `Selection`, `StyledTextError`, `EditorCommand`) and `MockStyledTextDocument` in `crates/native-gui-mock/src/lib.rs`.
2. **Phase 2 (Conformance Suite):** Implement unit tests for ST-S1-001 through ST-S5-008 against the Mock backend in `tests/styled_text_core.rs`.
3. **Phase 3 (Native Win32 Scintilla & GTK4 GtkSourceView Bridge):** Wire `StyledTextBackend` methods to Scintilla FFI and GtkSourceView 5 respectively once provider dependencies land.
