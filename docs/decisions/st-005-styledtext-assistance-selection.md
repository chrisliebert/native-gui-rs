# ST-005 Decision: StyledText Assistance and Advanced Selection (S14–S16)

- **Backlog row:** B-082 (`ST-005`), Lane L9 (`adv-styledtext-b`) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Accepted Design Contract** — Ready for implementation under `styled-text`.
- **Date:** 2026-09-28
- **Author:** GitHub Copilot (cli-dispatch L9 adv-styledtext-b)
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§4 Capability Manifests: S14–S16; Bet 3).
  - `docs/quality/advanced-controls-test-plan.md` (§8 StyledText Cases: ST-S14-001..010, ST-S15-001..008, ST-S16-001..010).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: extension traits, capability records, no silent no-ops).
  - `docs/spikes/st-001-scintilla-lexilla-provider-spike.md` (ST-001: Scintilla 5.6.6 Win32/Cocoa vs. GTK4 GtkSourceView 5 provider strategy).
  - `docs/decisions/st-004-styledtext-diagnostics-structure.md` (ST-004 companion decision: margins, markers, indicators, folding).

---

## 1. Executive Summary

This document specifies the architecture, public API, and cross-backend behavioral contract for **StyledText Assistance and Advanced Selection**, encompassing manifest groups **S14 (Completion and User Lists)**, **S15 (Call Tips and Hotspots)**, and **S16 (Advanced Selection: Multicursor, Rectangular Selection, Virtual Space, and Multi-Paste)**.

### Key Decisions

1. **Structured Completion Model:** Autocompletion and arbitrary user lists are modeled through strongly typed `CompletionItem` records carrying display labels, insert text, kind glyphs, and optional documentation snippets—replacing raw space-separated string buffers.
2. **Non-Stealing Transient Windows:** Call tips and autocompletion popups are strictly non-activating transient popups. Focus, keyboard focus ring, and input method editor (IME) composition stay anchored to the editor view, preventing keystroke drops.
3. **Atomic Grouped Undo for Multicursor Edits:** Multiple carets and rectangular selections execute typing, backspace, and paste operations within a single atomic undo transaction. Pressing `Ctrl+Z` reverts all simultaneous caret actions in a single step.
4. **IME and Document Integrity Preservation:** During multi-caret editing, IME composition occurs exclusively at the **primary caret**. On composition commit, the committed string is replicated across all secondary carets.
5. **Portable Tier Boundary & Capability Gating:** Rectangular selection and multiple carets are required portable capabilities. However, **Virtual Space** (positioning carets beyond line-ending boundaries without padding document text) differs across native engines; it is capability-gated via `StyledTextCapabilities.virtual_space` with typed refusal on unmapped platforms.

---

## 2. Problem Statement & wxWidgets / Scintilla Traps

Historically, `wxStyledTextCtrl` exposed raw Scintilla autocompletion and multicursor APIs with severe pitfalls:
- Autocompletion used raw string separators (`AutoCompSetSeparator('?')`), which failed when completion candidates contained spaces or punctuation.
- Call tips had no rich parameter highlight API, forcing developers to calculate raw byte offsets that broke on multi-byte UTF-8 or combining sequences.
- Multiple selections frequently desynchronized undo stacks in third-party bindings, producing corrupted text when an edit was undone.
- Complex IME compositions (e.g. Japanese Kanji or Korean Hangul) crashed or entered infinite input loops when active across multiple carets.

`native-gui-rs` provides a modern, language-server-ready assistance API with bulletproof multi-selection mechanics.

---

## 3. Core Domain Model & Public API Contract

The types below reside in `src/styled_text/` (feature-gated behind `styled-text`) and re-exported via `native_gui_rs::styled_text::*`.

### 3.1 Group S14: Autocompletion & User Lists

```rust
use crate::WidgetId;

/// Visual icon/glyph indicator for a completion candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Keyword,
    Function,
    Method,
    Variable,
    Field,
    Class,
    Interface,
    Module,
    Property,
    Snippet,
    File,
    Reference,
    Custom(u16),
}

/// A single autocompletion proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: Option<String>,
    pub kind: Option<CompletionKind>,
    pub detail: Option<String>,
    pub sort_text: Option<String>,
}

/// Configuration options for an autocompletion session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionOptions {
    pub min_prefix_length: usize,
    pub case_sensitive: bool,
    pub choose_single: bool,
    pub auto_hide: bool,
    pub drop_rest_of_word: bool,
    pub fill_up_characters: Vec<char>,
    pub stop_characters: Vec<char>,
}

impl Default for CompletionOptions {
    fn default() -> Self {
        Self {
            min_prefix_length: 1,
            case_sensitive: false,
            choose_single: false,
            auto_hide: true,
            drop_rest_of_word: false,
            fill_up_characters: Vec::new(),
            stop_characters: Vec::new(),
        }
    }
}

/// Event emitted when a completion item is selected or cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletionEvent {
    Selected {
        widget_id: WidgetId,
        item: CompletionItem,
        position: usize,
        fill_up_char: Option<char>,
    },
    Cancelled {
        widget_id: WidgetId,
    },
}
```

---

### 3.2 Group S15: Call Tips & Hotspots

#### Call Tips (`CallTipSpec`, `CallTipPosition`)

```rust
/// Specification for displaying a signature/parameter call tip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallTipSpec {
    pub text: String,
    pub position_byte: usize,
    pub highlighted_range: Option<(usize, usize)>, // UTF-8 byte span within `text`
    pub position: CallTipPosition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallTipPosition {
    AboveCaret,
    BelowCaret,
    Automatic,
}
```

#### Interactive Hotspots (`HotspotStyle`, `HotspotEvent`)

```rust
/// Styling attributes for clickable hotspot spans.
#[derive(Debug, Clone, PartialEq)]
pub struct HotspotStyle {
    pub foreground_color: Option<crate::Color>,
    pub underline: bool,
    pub single_click_activate: bool,
}

/// Event emitted when an active hotspot span is clicked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotspotClickEvent {
    pub widget_id: WidgetId,
    pub byte_position: usize,
    pub is_double_click: bool,
    pub modifiers: crate::events::Modifiers,
}
```

---

### 3.3 Group S16: Advanced Selection & Multicursor

#### Selection Ranges & Carets

```rust
/// Represents an individual caret and selection in a multi-caret document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CaretSelection {
    /// Byte offset of the active caret (cursor position).
    pub caret_byte: usize,
    /// Byte offset of the selection anchor. If `anchor_byte == caret_byte`, selection is empty.
    pub anchor_byte: usize,
    /// Virtual space columns past the line end for the caret.
    pub caret_virtual_col: usize,
    /// Virtual space columns past the line end for the anchor.
    pub anchor_virtual_col: usize,
}

impl CaretSelection {
    pub fn new(caret: usize, anchor: usize) -> Self {
        Self {
            caret_byte: caret,
            anchor_byte: anchor,
            caret_virtual_col: 0,
            anchor_virtual_col: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.caret_byte == self.anchor_byte && self.caret_virtual_col == self.anchor_virtual_col
    }

    pub fn start(&self) -> usize { self.caret_byte.min(self.anchor_byte) }
    pub fn end(&self) -> usize { self.caret_byte.max(self.anchor_byte) }
}

/// Multi-paste distribution strategy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiPasteMode {
    /// If clipboard has 1 line, paste to all carets. If clipboard lines == caret count,
    /// paste line N to caret N. Otherwise paste entire text to each caret.
    Adaptive,
    /// Always paste entire clipboard content into every active caret.
    ReplicateAll,
}
```

---

## 4. Backend Seam & Extension Trait Contract

The `StyledTextBackend` trait expands with assistance and selection methods:

```rust
pub trait StyledTextBackend: crate::ui::Backend {
    // S14: Completion & User Lists
    fn show_completion(
        &mut self,
        widget: WidgetId,
        length_entered: usize,
        items: &[CompletionItem],
        options: &CompletionOptions,
    ) -> crate::error::GuiResult<()>;
    fn cancel_completion(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn is_completion_active(&self, widget: WidgetId) -> crate::error::GuiResult<bool>;
    fn selected_completion_index(&self, widget: WidgetId) -> crate::error::GuiResult<Option<usize>>;

    // S15: Call Tips & Hotspots
    fn show_call_tip(&mut self, widget: WidgetId, spec: &CallTipSpec) -> crate::error::GuiResult<()>;
    fn cancel_call_tip(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn is_call_tip_active(&self, widget: WidgetId) -> crate::error::GuiResult<bool>;
    fn set_call_tip_highlight(&mut self, widget: WidgetId, start_byte: usize, end_byte: usize) -> crate::error::GuiResult<()>;
    fn define_hotspot_range(&mut self, widget: WidgetId, start_byte: usize, length_bytes: usize, style: &HotspotStyle) -> crate::error::GuiResult<()>;
    fn clear_hotspots(&mut self, widget: WidgetId, start_byte: usize, length_bytes: usize) -> crate::error::GuiResult<()>;

    // S16: Advanced Selection & Multicursor
    fn selections(&self, widget: WidgetId) -> crate::error::GuiResult<Vec<CaretSelection>>;
    fn set_selections(&mut self, widget: WidgetId, selections: &[CaretSelection], primary_index: usize) -> crate::error::GuiResult<()>;
    fn add_selection(&mut self, widget: WidgetId, selection: CaretSelection) -> crate::error::GuiResult<()>;
    fn clear_secondary_selections(&mut self, widget: WidgetId) -> crate::error::GuiResult<()>;
    fn set_rectangular_selection(
        &mut self,
        widget: WidgetId,
        top_line: usize,
        bottom_line: usize,
        left_col: usize,
        right_col: usize,
    ) -> crate::error::GuiResult<()>;
    fn set_multi_paste_mode(&mut self, widget: WidgetId, mode: MultiPasteMode) -> crate::error::GuiResult<()>;
    fn multi_paste_mode(&self, widget: WidgetId) -> crate::error::GuiResult<MultiPasteMode>;
}
```

---

## 5. Platform Mapping & Capability Matrix

| Feature Area | Scintilla 5.6 (Win32 & Cocoa) | GtkSourceView 5 (GTK4) | Mock Reference Backend |
|---|---|---|---|
| **Autocompletion** | `SCI_AUTOCSHOW`, `SCI_AUTOCCANCEL`, `SCI_AUTOCACTIVE`, `SCI_AUTOCSETFILLUPS` | `GtkSourceCompletion`, `GtkSourceCompletionWords`, `GtkSourceCompletionProvider` | `MockStyledText::completion: Option<CompletionSession>` with full filter & selection event simulation. |
| **Call Tips** | `SCI_CALLTIPSHOW`, `SCI_CALLTIPCANCEL`, `SCI_CALLTIPSETHLT` | `GtkPopover` anchored to text iter with formatted markup | `MockStyledText::call_tip: Option<CallTipSpec>` with highlight span tracking. |
| **Hotspots** | Style flag `SCI_STYLESETHOTSPOT`, notifications `SCN_HOTSPOTCLICK`, `SCN_HOTSPOTDOUBLECLICK` | `GtkTextTag` with mouse cursor and button press event handlers | `MockStyledText::hotspots: Vec<HotspotSpan>` emitting `HotspotClickEvent`. |
| **Multiple Carets** | `SCI_SETMULTIPLESELECTION`, `SCI_ADDSELECTION`, `SCI_CLEARSELECTIONS` | Custom multi-selection buffer overlay or native multiple cursors (Gtk 4.10+) | `MockStyledText::selections: Vec<CaretSelection>`. Full multi-typing simulation. |
| **Rectangular Selection** | `SCI_SETRECTANGULARSELECTIONMODIFIER`, `SCI_SETSELECTIONMODE` | Line-by-line range decomposition | Stored as rectangular selection decomposing to line carets. |
| **Virtual Space** | `SCI_SETVIRTUALSPACEOPTIONS` (`SCVS_RECTANGULARSELECTION \| SCVS_USERACCESSIBLE`) | Not natively supported in GtkSourceView 5; clamped to line length | Implemented in Mock; reported via `virtual_space` capability flag. |

### Capability Discovery Flags (`StyledTextCapabilities`)

```rust
pub struct StyledTextCapabilities {
    pub autocompletion: bool,
    pub call_tips: bool,
    pub hotspots: bool,
    pub multiple_carets: bool,
    pub rectangular_selection: bool,
    pub virtual_space: bool,
}
```

---

## 6. Critical Invariants: Multicursor Undo, Multi-Paste, and IME

### 6.1 Atomic Grouped Undo
When multiple carets are active:
1. Typing a character (e.g. `'x'`) begins a grouped undo transaction: `begin_undo_action()`.
2. Edits are applied in reverse document order (highest byte offset to lowest byte offset) so preceding offsets remain valid.
3. The transaction closes: `end_undo_action()`.
4. Triggering `undo()` rolls back all insertions simultaneously and restores the exact caret selection positions.

### 6.2 Adaptive Multi-Paste Mechanics
When pasting text with $L$ newline-separated lines across $C$ active carets:
- **Case 1 ($L == 1$):** The single line is pasted at every active caret.
- **Case 2 ($L == C$):** Line $i$ is pasted at caret $i$ ($0 \le i < C$).
- **Case 3 ($L \ne 1 \land L \ne C$):**
  - If `MultiPasteMode::Adaptive`, the entire multi-line text is pasted at each caret.
  - If `MultiPasteMode::ReplicateAll`, the entire clipboard is duplicated across all carets.

### 6.3 Input Method Editor (IME) Correctness
- IME pre-edit composition (composition strings, candidate choices) is visually rendered exclusively at the **primary caret** (`selections[primary_index]`).
- Secondary carets display no pre-edit underline to avoid visual fragmentation.
- When `WM_IME_CHAR` / `GtkIMContext::commit` fires, the finalized string is inserted across all carets via the grouped multi-caret typing pipeline.

---

## 7. Conformance Test Suite (ST-S14..S16)

The conformance suite defines 28 deterministic acceptance tests implemented in `tests/styled_text_assistance_flow.rs`:

### ST-S14: Completion & User Lists (001–010)
- `ST-S14-001`: Launch autocompletion popup; assert active state and candidate count.
- `ST-S14-002`: Prefix filtering: assert candidates narrow as characters are typed.
- `ST-S14-003`: Commit completion via `Enter`/`Tab`; verify replacement at caret and `CompletionSelected` event.
- `ST-S14-004`: Cancel completion via `Escape` or mouse click outside; verify editor retains keyboard focus.
- `ST-S14-005`: `choose_single` policy: typing trigger immediately completes if candidate list length is 1.
- `ST-S14-006`: Fill-up character triggering (e.g. typing `(` commits candidate and appends `(`).
- `ST-S14-007`: Stop characters abort completion popup without mutating text.
- `ST-S14-008`: Custom user lists with arbitrary user data IDs and custom selection events.
- `ST-S14-009`: Icon glyph metadata rendering for completion candidates.
- `ST-S14-010`: Screen reader accessibility: active completion item announcements.

### ST-S15: Call Tips & Hotspots (001–008)
- `ST-S15-001`: Display multi-line signature call tip at caret position.
- `ST-S15-002`: Highlight parameter span in call tip; verify boundary calculation on UTF-8 text.
- `ST-S15-003`: Automatic positioning: flip call tip above caret when near screen bottom.
- `ST-S15-004`: Dismissal on typing closing parenthesis or backspacing past open parenthesis.
- `ST-S15-005`: Define interactive hotspot range with custom underline and hover cursor.
- `ST-S15-006`: Hotspot click and double-click event dispatch with document offset and modifiers.
- `ST-S15-007`: Keyboard activation of hotspot via `Enter` when caret is within span.
- `ST-S15-008`: Call tip and completion popup simultaneous activation without collision.

### ST-S16: Advanced Selection & Multicursor (001–010)
- `ST-S16-001`: Add secondary selections; query active caret count and ranges.
- `ST-S16-002`: Multi-caret typing: verify simultaneous character insertion across all carets.
- `ST-S16-003`: Multi-caret deletion (Backspace, Delete) across different lines.
- `ST-S16-004`: Rectangular column selection creation and manipulation.
- `ST-S16-005`: Virtual space caret placement past end-of-line (capability-checked).
- `ST-S16-006`: Multi-paste 1-to-N: single clipboard item inserted at all carets.
- `ST-S16-007`: Multi-paste N-to-N: line $i$ distributed to caret $i$.
- `ST-S16-008`: Grouped undo: single `Ctrl+Z` reverts multi-caret insertion atomically.
- `ST-S16-009`: IME composition safety: composition at primary caret; replication on commit.
- `ST-S16-010`: Accessibility: primary caret location continuously exposed to screen readers.

---

## 8. Verification & Conclusion

This decision contract delivers the authoritative specification for B-082. Implementing groups S14–S16 equips `native-gui-rs` with premier developer assistance and editing power, matching top-tier editors while upholding Rust safety invariants.
