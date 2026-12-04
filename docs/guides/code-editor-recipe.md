# Code Editor and Syntax Highlighting Recipe

> Normative Specifications: ST-002 Decision: StyledText Document Core · ST-003 Decision: StyledText Presentation and Lexing · ST-004 Decision: StyledText Diagnostics and Structure  
> Reference Implementation: [`apps/native-gui-examples/examples/common/code_editor/buffer.rs`](../../apps/native-gui-examples/examples/common/code_editor/buffer.rs) · [`apps/native-gui-examples/examples/common/code_editor/mod.rs`](../../apps/native-gui-examples/examples/common/code_editor/mod.rs)  

Modern code editors—from lightweight script runners and config inspectors to full-fledged IDE text panes—demand architectural capabilities far beyond standard multi-line text boxes. An editor needs to deliver fast keystroke response on large files, preserve multi-step undo transactions, guarantee strict UTF-8 Unicode character boundary safety, render an interactive line numbering gutter, and colorize code syntax without stalling the UI thread.

This recipe provides an end-to-end blueprint for building a native code editor in Rust using `Native GUI` (`native-gui`). It explores the mathematical foundation of the **Piece Table** text buffer, details an **incremental syntax lexer** with line-level caching, demonstrates how to construct a synchronized **line numbering gutter and active line highlight**, and presents a **full runnable code editor application** with headless verification suites.

---

## 1. Architecture Overview: The Engineering of a Desktop Code Editor

### The Limitations of Naive Text Buffers

Traditional desktop GUI toolkits often provide multi-line text controls built on naive contiguous strings or vectors of lines. In code editing scenarios, these naive abstractions break down rapidly:

1. **The Contiguous Reallocation Bottleneck:** In a naive `String` buffer, inserting or deleting a single character in the middle of a 200,000-line source file requires reallocating and copying megabytes of text on every keystroke ($O(N)$ write cost), leading to dropped keystrokes and typing stutter.
2. **Synchronous Full-Document Restyling Stalls:** Re-tokenizing an entire source document from byte 0 to EOF on every keypress consumes hundreds of milliseconds on files exceeding a few thousand lines ($p95 \gg 500$ ms), triggering OS "Application Not Responding" watchdog alerts.
3. **Line Indexing Overhead:** Computing screen coordinates and line offsets by scanning newlines on every paint pass introduces $O(N)$ overhead into the rendering loop.

### The Triad of Modern Editor Engineering

To overcome these challenges, `native-gui` adopts a decoupled three-layer architecture:

```mermaid
flowchart TD
    subgraph DocumentLayer["1. Document Core (Piece Table Buffer)"]
        Orig[Immutable Original Buffer]
        Add[Append-Only Add Buffer]
        Pieces[Piece Descriptors Index]
        LineIdx[Piecewise Line Index]
        UndoStack[Transactional Delta Stack]
        Orig --- Pieces
        Add --- Pieces
        Pieces --> LineIdx
        Pieces --> UndoStack
    end

    subgraph LexerLayer["2. Incremental Syntax Engine"]
        Tokenizer[Stateful Language Tokenizer]
        LexCache[Line-by-Line Token Cache]
        DirtyTrack[Dirty Line Cascade Invalidator]
        Tokenizer --> LexCache
        DirtyTrack --> LexCache
    end

    subgraph PresentationLayer["3. Viewport & Presentation Engine"]
        Gutter[Line Numbering Gutter & Markers]
        CodeArea[Syntax-Colored Token Runs]
        CaretSel[Caret & Selection Geometries]
        ActiveLine[Active Line Highlight]
        DisplayList["Retained Display List (CanvasScene)"]
        Gutter --> DisplayList
        CodeArea --> DisplayList
        CaretSel --> DisplayList
        ActiveLine --> DisplayList
    end

    DocumentLayer -->|Text & Line Queries| LexerLayer
    DocumentLayer -->|Coordinates & Selections| PresentationLayer
    LexerLayer -->|Cached Styled Runs| PresentationLayer
```

### Buffer Data Structure Trade-Offs

The following matrix compares common text buffer architectures in desktop editors:

| Attribute | Naive `String` | Line Vector (`Vec<String>`) | Gap Buffer | Rope (B-Tree) | Piece Table (`PieceTableBuffer`) |
|---|---|---|---|---|---|
| **Memory Overhead** | Minimal (1 allocation) | High (per-line heap headers) | Low (buffer + gap space) | Medium (tree node overhead) | **Extremely Low** (Original + Add + piece descriptors) |
| **Middle Insert Cost** | $O(N)$ byte shift | $O(1)$ line, $O(L)$ char | $O(1)$ at gap, $O(N)$ shift | $O(\log N)$ tree split | **$O(P)$ piece split** ($P \ll N$) |
| **Undo/Redo Cost** | Full clone or diff ($O(N)$) | Complex line tracking | High memory log | Complex tree versioning | **$O(1)$ descriptor swap** (immutable text buffers) |
| **Line Queries** | $O(N)$ scan | $O(1)$ direct index | $O(N)$ scan | $O(\log N)$ subtree weights | **$O(P)$ piecewise sum** |
| **Original Buffer** | Cloned & mutated | Parsed into lines | Cloned into buffer | Cloned into leaves | **Zero-copy memory mapped or read-only slice** |

The Piece Table architecture chosen for `native-gui`'s code editor core provides an optimal balance: mutations do not move existing text in memory, undo/redo operations simply restore lightweight piece descriptors, and piecewise line indexing enables fast coordinate lookups without per-line heap allocations.

---

## 2. The Piece Table Buffer Core (`PieceTableBuffer`)

The foundational document model is implemented in [`apps/native-gui-examples/examples/common/code_editor/buffer.rs`](../../apps/native-gui-examples/examples/common/code_editor/buffer.rs) per the ST-002 Document Core Contract.

### The Invariant Model: Original and Add Buffers

A Piece Table represents a document using two string buffers and an ordered sequence of lightweight descriptors:

- **Original Buffer:** An immutable string initialized when loading a document. This buffer is never modified during the editing session.
- **Add Buffer:** An append-only string. When user input or paste operations insert text, the new characters are appended to the end of the Add buffer. Existing bytes are never shifted or overwritten.
- **Piece Descriptors:** A `Vec<Piece>` where each piece defines a contiguous span of text located in either the Original or Add buffer.

```rust
use std::fmt;

/// The buffer source of a piece in the piece table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferKind {
    /// Read-only original text buffer loaded upon creation.
    Original,
    /// Append-only buffer for newly inserted text.
    Add,
}

/// Descriptor of a contiguous piece of text in either the Original or Add buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub buffer: BufferKind,
    pub start: usize,
    pub length: usize,
    pub line_breaks: usize,
}
```

```text
Original Buffer: "fn main() {\n    println!(\"Hello\");\n}\n"
Add Buffer:      " World!"

Document Pieces:
 Piece 0: Original [0..29)  -> "fn main() {\n    println!(\"Hello"
 Piece 1: Add      [0..7)   -> " World!"
 Piece 2: Original [29..34) -> "\");\n}\n"

Resulting Text: "fn main() {\n    println!(\"Hello World!\");\n}\n"
```

### Strict UTF-8 Character Boundary Validation

Desktop code editors routinely handle multi-byte Unicode characters, such as mathematical symbols (`∑`, `∫`), typographic punctuation (`—`, `…`), non-Latin scripts (Cyrillic, Arabic, CJK ideographs), and emoji (`🚀`, `🦀`). In UTF-8, characters span between 1 and 4 bytes:

- 1-byte ASCII: `0x00..=0x7F`
- 2-byte sequences: `0xC2..=0xDF` followed by 1 continuation byte (`0x80..=0xBF`)
- 3-byte sequences: `0xE0..=0xEF` followed by 2 continuation bytes
- 4-byte sequences: `0xF0..=0xF4` followed by 3 continuation bytes

Slicing text across a continuation byte results in invalid memory or immediate panics. `PieceTableBuffer` enforces character boundary validation across piece boundaries:

```rust
/// Typed errors returned by PieceTable operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferError {
    ReadOnly,
    InvalidUtf8Boundary(usize),
    OutOfBounds { start: usize, end: usize, length: usize },
    InvalidRange { start: usize, end: usize },
    UndoTransactionError(usize),
}
```

When inserting, deleting, or slicing text, `PieceTableBuffer` guarantees boundary integrity:

```rust
use native_gui_code_editor::buffer::{PieceTableBuffer, TextPosition, BufferError};

let mut buf = PieceTableBuffer::new("Hello 🦀 Rust!");

// "🦀" occupies 4 bytes at indices 6..10.
// Inserting at byte 6 (start of character) succeeds:
assert!(buf.insert(6, "Awesome ").is_ok());

// Attempting to insert inside the 4-byte crab sequence (byte 15) is rejected:
let err = buf.insert(15, "X");
assert_eq!(err, Err(BufferError::InvalidUtf8Boundary(15)));
```

### Piecewise Line Indexing

Traditional text buffers re-scan newlines from byte 0 on every line query. `PieceTableBuffer` eliminates this overhead by maintaining a **piecewise line index**: each `Piece` stores the count of `\n` characters contained within its span.

1. **Total Line Count:** Calculated in $O(P)$ time, where $P$ is the number of pieces (typically dozens to hundreds, not millions of characters):
   $$\text{Total Lines} = 1 + \sum_{p \in \text{pieces}} p.\text{line\_breaks}$$
2. **Line to Byte Offset (`line_to_byte`):** Walks piece descriptors accumulating line break counts until reaching the target line.
3. **Byte to Line Index (`byte_to_line`):** Walks piece descriptors accumulating lengths until reaching the target byte offset.
4. **Line Content Retrieval (`get_line_content`):** Returns the line text excluding trailing `\r` and `\n` line terminators.

```rust
let text = "fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";
let buf = PieceTableBuffer::new(text);

assert_eq!(buf.line_count(), 4);
assert_eq!(buf.line_to_byte(0), Ok(0));
assert_eq!(buf.line_to_byte(1), Ok(32)); // Start of "    a + b\n"
assert_eq!(buf.byte_to_line(35), Ok(1));
assert_eq!(buf.get_line_content(1), Ok("    a + b".to_string()));
```

### Coordinate Mappings: Line/Column to Byte Offsets

Editors must convert between 2D screen positions (`LineColumn`) and 1D buffer offsets (`TextPosition`):

```rust
/// Position representation in 0-based line and character column coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct LineColumn {
    pub line: usize,
    pub column: usize,
    pub byte_offset_in_line: usize,
}
```

- `buf.line_column_from_position(pos)`: Computes the 0-based logical line, character column (scalar values), and intra-line byte offset.
- `buf.position_from_line_column(line_col)`: Converts line and column coordinates into a validated byte offset.

```rust
let buf = PieceTableBuffer::new("let name = \"Ferris\";\nlet count = 42;\n");

let pos = TextPosition(25); // In second line: 'e' of "count"
let line_col = buf.line_column_from_position(pos).unwrap();
assert_eq!(line_col.line, 1);
assert_eq!(line_col.column, 4);

let round_trip = buf.position_from_line_column(line_col).unwrap();
assert_eq!(round_trip, pos);
```

### Caret and Selection Tracking

`PieceTableBuffer` maintains active selection state (`Selection`), containing an anchor and a caret:

- **Collapsed Selection:** Caret and anchor are identical (`anchor == caret`).
- **Forward Selection:** Caret is positioned after anchor (`caret > anchor`).
- **Backward Selection:** User dragged backward (`caret < anchor`).

```rust
let mut buf = PieceTableBuffer::new("Alpha Beta Gamma");

// Place caret at position 6 (start of "Beta")
buf.set_caret_position(TextPosition(6)).unwrap();
assert!(buf.selection().is_collapsed());

// Select "Beta" (bytes 6..10)
buf.set_selection(Selection {
    anchor: TextPosition(6),
    caret: TextPosition(10),
}).unwrap();
assert_eq!(buf.selected_text().unwrap(), "Beta");

// Replace selection with "Delta"
buf.replace_selection("Delta").unwrap();
assert_eq!(buf.get_text(), "Alpha Delta Gamma");
assert_eq!(buf.caret_position(), TextPosition(11));
```

### Transactional Undo/Redo and Save Points

Every editing action produces an atomic `Delta` recording the modified range, deleted text, inserted text, and previous selection state. These deltas allow precise reversible edits without duplicating text buffers.

```mermaid
sequenceDiagram
    participant User
    participant Editor
    participant PieceTable as PieceTableBuffer
    participant History as Undo Stack

    User->>Editor: Type "let x = 10;"
    Editor->>PieceTable: begin_undo_action()
    PieceTable-->>Editor: token: UndoTransactionToken(1)
    loop Sequential Keystrokes
        Editor->>PieceTable: insert(pos, char)
    end
    Editor->>PieceTable: end_undo_action(token)
    PieceTable->>History: Push Grouped HistoryEntry
    User->>Editor: Press Ctrl+Z
    Editor->>PieceTable: undo()
    PieceTable->>History: Pop HistoryEntry & Apply Reverse Deltas
    PieceTable-->>Editor: Document restored in 1 atomic step
```

#### Grouped Transactions

Composite actions—such as auto-indenting a block, running a code formatter, or executing "Replace All"—must revert in a single undo step. Grouped transactions guarantee this:

```rust
let mut buf = PieceTableBuffer::new("foo bar foo baz");

// Grouped Replace All
let token = buf.begin_undo_action().unwrap();
buf.replace(0, 3, "qux").unwrap();
buf.replace(8, 11, "qux").unwrap();
buf.end_undo_action(token).unwrap();

assert_eq!(buf.get_text(), "qux bar qux baz");

// A single undo reverts both replacements
assert!(buf.undo().unwrap().is_some());
assert_eq!(buf.get_text(), "foo bar foo baz");
```

#### Save Point State Tracking

The editor tracks whether a document contains unsaved changes using save points:

```rust
let mut buf = PieceTableBuffer::new("original content");
buf.set_save_point();
assert!(!buf.is_dirty());

buf.insert(16, " modified").unwrap();
assert!(buf.is_dirty());

// Undoing back to the save point automatically clears dirty state
buf.undo().unwrap();
assert!(!buf.is_dirty());
```

---

## 3. Incremental Syntax Lexing & Highlighting

### The Token Model

Syntax highlighting categorizes code fragments into semantic token kinds:

```rust
/// Semantic category of a syntax token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenType {
    Keyword,
    Type,
    Function,
    Comment,
    StringLiteral,
    NumericLiteral,
    Operator,
    Punctuation,
    Identifier,
    Whitespace,
}

/// A token span spanning a byte range within a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenType,
    pub start: usize,
    pub end: usize,
}
```

### Multi-Line Lexer State

Certain syntactic constructs span multiple lines, most notably C-style block comments (`/* ... */`) and multi-line raw string literals (`r#"..."#`). A robust line-based lexer must track state transitions across line breaks:

```rust
/// State of the lexer at the boundary between lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineState {
    #[default]
    Normal,
    InBlockComment { depth: usize },
    InMultilineString,
}
```

### Incremental Tokenizer Implementation

Below is a lightweight, dependency-free Rust tokenizer that processes a single line of text given an entry state:

```rust
pub struct RustLexer;

impl RustLexer {
    pub const KEYWORDS: &'static [&'static str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
        "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop",
        "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self",
        "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
        "where", "while",
    ];

    pub const TYPES: &'static [&'static str] = &[
        "bool", "char", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "isize",
        "u8", "u16", "u32", "u64", "u128", "usize", "str", "String", "Option",
        "Result", "Some", "None", "Ok", "Err", "Vec", "Box", "Rc", "Arc",
    ];

    fn scan_block_comment(
        bytes: &[u8],
        mut idx: usize,
        mut depth: usize,
    ) -> (LineState, usize) {
        let len = bytes.len();
        while idx < len {
            if idx + 1 < len && bytes[idx] == b'/' && bytes[idx + 1] == b'*' {
                depth += 1;
                idx += 2;
            } else if idx + 1 < len && bytes[idx] == b'*' && bytes[idx + 1] == b'/' {
                depth -= 1;
                idx += 2;
                if depth == 0 {
                    return (LineState::Normal, idx);
                }
            } else {
                idx += 1;
            }
        }
        (LineState::InBlockComment { depth }, idx)
    }

    /// Tokenizes a single line of source code, returning the exit state and token spans.
    pub fn tokenize_line(line: &str, start_state: LineState) -> (LineState, Vec<Token>) {
        let mut tokens = Vec::new();
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut idx = 0;
        let mut state = start_state;

        while idx < len {
            // 1. Handle active block comment state
            if let LineState::InBlockComment { depth } = state {
                let start = idx;
                (state, idx) = Self::scan_block_comment(bytes, idx, depth);
                tokens.push(Token { kind: TokenType::Comment, start, end: idx });
                continue;
            }

            // 2. Whitespace
            if bytes[idx].is_ascii_whitespace() {
                let start = idx;
                while idx < len && bytes[idx].is_ascii_whitespace() {
                    idx += 1;
                }
                tokens.push(Token { kind: TokenType::Whitespace, start, end: idx });
                continue;
            }

            // 3. Line Comments (//...)
            if idx + 1 < len && bytes[idx] == b'/' && bytes[idx + 1] == b'/' {
                tokens.push(Token { kind: TokenType::Comment, start: idx, end: len });
                idx = len;
                continue;
            }

            // 4. Block Comment Start (/*...)
            if idx + 1 < len && bytes[idx] == b'/' && bytes[idx + 1] == b'*' {
                let start = idx;
                (state, idx) = Self::scan_block_comment(bytes, idx + 2, 1);
                tokens.push(Token { kind: TokenType::Comment, start, end: idx });
                continue;
            }

            // 5. String Literals ("...")
            if bytes[idx] == b'"' {
                let start = idx;
                idx += 1;
                let mut escaped = false;
                while idx < len {
                    if escaped {
                        escaped = false;
                    } else if bytes[idx] == b'\\' {
                        escaped = true;
                    } else if bytes[idx] == b'"' {
                        idx += 1;
                        break;
                    }
                    idx += 1;
                }
                tokens.push(Token { kind: TokenType::StringLiteral, start, end: idx });
                continue;
            }

            // 6. Numbers (Decimal, Hex)
            if bytes[idx].is_ascii_digit() {
                let start = idx;
                if idx + 1 < len && bytes[idx] == b'0' && (bytes[idx + 1] == b'x' || bytes[idx + 1] == b'b') {
                    idx += 2;
                    while idx < len && (bytes[idx].is_ascii_hexdigit() || bytes[idx] == b'_') {
                        idx += 1;
                    }
                } else {
                    while idx < len && (bytes[idx].is_ascii_digit() || bytes[idx] == b'.' || bytes[idx] == b'_') {
                        idx += 1;
                    }
                }
                tokens.push(Token { kind: TokenType::NumericLiteral, start, end: idx });
                continue;
            }

            // 7. Identifiers, Keywords, Types, Functions
            if bytes[idx].is_ascii_alphabetic() || bytes[idx] == b'_' {
                let start = idx;
                while idx < len && (bytes[idx].is_ascii_alphanumeric() || bytes[idx] == b'_') {
                    idx += 1;
                }
                let ident = &line[start..idx];
                let kind = if Self::KEYWORDS.contains(&ident) {
                    TokenType::Keyword
                } else if Self::TYPES.contains(&ident) {
                    TokenType::Type
                } else if idx < len && bytes[idx] == b'(' {
                    TokenType::Function
                } else {
                    TokenType::Identifier
                };
                tokens.push(Token { kind, start, end: idx });
                continue;
            }

            // 8. Operators and Punctuation
            let start = idx;
            let ch = bytes[idx];
            idx += 1;
            let kind = match ch {
                b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' => {
                    if idx < len && (bytes[idx] == b'=' || bytes[idx] == b'>') {
                        idx += 1;
                    }
                    TokenType::Operator
                }
                b'(' | b')' | b'{' | b'}' | b'[' | b']' | b';' | b',' | b'.' | b':' => TokenType::Punctuation,
                _ => TokenType::Identifier,
            };
            tokens.push(Token { kind, start, end: idx });
        }

        (state, tokens)
    }
}
```

### Incremental Line-by-Line Token Caching

To guarantee keystroke-to-paint latency $p95 \le 50$ ms, full re-lexing is forbidden. An incremental token cache stores the parsed tokens and exit state for each line:

```rust
use std::collections::VecDeque;

/// Cached tokenization entry for a single logical line.
#[derive(Debug, Clone)]
pub struct CachedLine {
    pub exit_state: LineState,
    pub tokens: Vec<Token>,
}

/// Incremental token cache with localized invalidation.
#[derive(Debug, Default)]
pub struct LexerCache {
    lines: Vec<CachedLine>,
}

impl LexerCache {
    pub fn new() -> Self {
        Self { lines: Vec::new() }
    }

    /// Synchronizes cache line count with buffer line count.
    pub fn resize(&mut self, line_count: usize) {
        self.lines.resize(
            line_count,
            CachedLine {
                exit_state: LineState::Normal,
                tokens: Vec::new(),
            },
        );
    }

    /// Invalidates and incrementally re-tokenizes lines starting at `from_line`.
    ///
    /// Stops re-tokenizing as soon as a line's exit state matches its previously cached state,
    /// localizing the performance cost of single-line edits.
    pub fn retokenize_from(&mut self, buf: &PieceTableBuffer, from_line: usize) {
        let total_lines = buf.line_count();
        let line_count_changed = total_lines != self.lines.len();
        self.resize(total_lines);

        let mut current_state = if from_line == 0 {
            LineState::Normal
        } else {
            self.lines[from_line - 1].exit_state
        };

        for line_idx in from_line..total_lines {
            let line_content = buf.get_line_content(line_idx).unwrap_or_default();
            let (next_state, tokens) = RustLexer::tokenize_line(&line_content, current_state);

            let state_changed = self.lines[line_idx].exit_state != next_state;
            self.lines[line_idx] = CachedLine {
                exit_state: next_state,
                tokens,
            };

            current_state = next_state;

            // Invalidation stops when line count didn't shift, exit state converged,
            // and we passed the modified line
            if !line_count_changed && !state_changed && line_idx > from_line {
                break;
            }
        }
    }

    /// Retrieves cached tokens for a line.
    pub fn get_tokens(&self, line: usize) -> Option<&[Token]> {
        self.lines.get(line).map(|c| c.tokens.as_slice())
    }
}
```

---

## 4. Line Numbering Gutter & Visual Presentation

The visual surface is rendered onto an `native-gui` [`WidgetKind::Canvas`](../../crates/native-gui-core/src/widgets.rs) using an atomic display list ([`CanvasScene`](../../crates/native-gui-core/src/widgets.rs)).

```text
┌────────┬────────────────────────────────────────────────────────────────────────┐
│ Gutter │ Code Editor Surface                                                    │
│  1  ●  │ fn compute_hash(data: &[u8]) -> u64 {                                  │
│  2     │     let mut hasher = DefaultHasher::new();                             │
│  3  ▶  │     hasher.write(data);                                                │  <-- Active Caret Line
│  4     │     hasher.finish()                                                    │
│  5     │ }                                                                      │
└────────┴────────────────────────────────────────────────────────────────────────┘
```

### Monospace Typography Grid Metrics

Code editors enforce a rigid monospace typography grid. Given a font size (e.g. 14.0 pt):
- **Character Cell Width ($W_{\text{char}}$):** Constant width for every monospace glyph (e.g., $8.4$ DIPs).
- **Line Height ($H_{\text{line}}$):** Vertical row pitch (e.g., $20.0$ DIPs).

Using these constants, mapping between $(X, Y)$ canvas coordinates and document `LineColumn` is exact:
$$\text{Line Index} = \left\lfloor \frac{Y + \text{Scroll}_Y}{H_{\text{line}}} \right\rfloor$$
$$\text{Character Column} = \left\lfloor \frac{X - W_{\text{gutter}} + \text{Scroll}_X}{W_{\text{char}}} \right\rfloor$$

### Gutter Sizing Dynamics

The width of the line numbering gutter automatically expands as document line count grows:

```rust
pub fn calculate_gutter_width(total_lines: usize, char_width: f32) -> f32 {
    let digits = if total_lines < 100 {
        3 // Minimum width for 2-3 digits plus margin
    } else {
        (total_lines as f32).log10().floor() as usize + 1
    };
    let padding_left = 12.0;
    let padding_right = 10.0;
    let marker_slot = 16.0; // Breakpoint / bookmark indicator slot
    (digits as f32 * char_width) + padding_left + padding_right + marker_slot
}
```

### Viewport Culling

Rendering 50,000 lines of code into a retained display list would waste CPU and memory. The editor renders only the visible slice:

```rust
pub struct ViewportSlice {
    pub first_line: usize,
    pub last_line: usize,
    pub y_offset: f32,
}

pub fn compute_viewport_slice(scroll_y: f32, viewport_height: f32, line_height: f32, total_lines: usize) -> ViewportSlice {
    let first_line = (scroll_y / line_height).floor() as usize;
    let visible_count = (viewport_height / line_height).ceil() as usize + 1;
    let last_line = (first_line + visible_count).min(total_lines.saturating_sub(1));
    let y_offset = -(scroll_y % line_height);

    ViewportSlice { first_line, last_line, y_offset }
}
```

### Syntax Color Theme Palette

The editor defines a WCAG-compliant color palette for tokens, selections, and gutters:

```rust
use native_gui::Color;

#[derive(Debug, Clone)]
pub struct EditorTheme {
    pub background: Color,
    pub gutter_background: Color,
    pub gutter_foreground: Color,
    pub gutter_divider: Color,
    pub active_line_background: Color,
    pub selection_background: Color,
    pub caret_color: Color,
    
    // Syntax Token Colors
    pub default_text: Color,
    pub keyword: Color,
    pub type_name: Color,
    pub function: Color,
    pub comment: Color,
    pub string_literal: Color,
    pub numeric_literal: Color,
    pub operator: Color,
    pub punctuation: Color,
}

impl EditorTheme {
    pub fn dark_theme() -> Self {
        Self {
            background: Color::rgb(30, 30, 30),
            gutter_background: Color::rgb(37, 37, 38),
            gutter_foreground: Color::rgb(133, 133, 133),
            gutter_divider: Color::rgb(51, 51, 51),
            active_line_background: Color::rgb(42, 45, 46),
            selection_background: Color::rgb(38, 79, 120),
            caret_color: Color::rgb(255, 255, 255),

            default_text: Color::rgb(212, 212, 212),
            keyword: Color::rgb(86, 156, 214),        // Soft blue
            type_name: Color::rgb(78, 201, 176),      // Teal
            function: Color::rgb(220, 220, 170),      // Pale yellow
            comment: Color::rgb(106, 153, 85),        // Muted green
            string_literal: Color::rgb(206, 145, 120),// Soft salmon
            numeric_literal: Color::rgb(181, 206, 168),// Sage green
            operator: Color::rgb(212, 212, 212),
            punctuation: Color::rgb(212, 212, 212),
        }
    }
}
```

---

## 5. Complete Runnable Code Editor Application

Below is a self-contained, runnable desktop code editor that integrates the piece table buffer, incremental syntax lexer, line numbering gutter, and interactive editing controls.

```rust
use native_gui::widgets::{
    CanvasPrimitive, CanvasRect, CanvasScene, ContainerDirection, WidgetKind,
};
use native_gui::{Color, Ui, UiEvent, WidgetId};
use native_gui_code_editor::buffer::{PieceTableBuffer, TextPosition, Selection, LineColumn};
use std::time::Instant;

// Assume RustLexer, LexerCache, TokenType, and EditorTheme from previous sections are in scope.

pub struct CodeEditorState {
    pub buffer: PieceTableBuffer,
    pub lexer_cache: LexerCache,
    pub theme: EditorTheme,
    pub font_size: f32,
    pub char_width: f32,
    pub line_height: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub file_path: Option<String>,
    pub caret_blink_visible: bool,
    pub last_blink_time: Instant,
}

impl CodeEditorState {
    pub fn new(initial_code: &str) -> Self {
        let mut buffer = PieceTableBuffer::new(initial_code);
        buffer.set_save_point();

        let mut lexer_cache = LexerCache::new();
        lexer_cache.retokenize_from(&buffer, 0);

        Self {
            buffer,
            lexer_cache,
            theme: EditorTheme::dark_theme(),
            font_size: 14.0,
            char_width: 8.4,
            line_height: 20.0,
            scroll_x: 0.0,
            scroll_y: 0.0,
            viewport_width: 800.0,
            viewport_height: 600.0,
            file_path: None,
            caret_blink_visible: true,
            last_blink_time: Instant::now(),
        }
    }

    /// Handles keyboard input events.
    pub fn handle_key_down(&mut self, key: &str, ctrl: bool, shift: bool) -> bool {
        let mut modified = false;

        match (ctrl, shift, key) {
            // Undo: Ctrl+Z
            (true, false, "z" | "Z" | "U+005A") => {
                if self.buffer.can_undo() {
                    let _ = self.buffer.undo();
                    self.lexer_cache.retokenize_from(&self.buffer, 0);
                    modified = true;
                }
            }
            // Redo: Ctrl+Y or Ctrl+Shift+Z
            (true, _, "y" | "Y" | "U+0059") | (true, true, "z" | "Z" | "U+005A") => {
                if self.buffer.can_redo() {
                    let _ = self.buffer.redo();
                    self.lexer_cache.retokenize_from(&self.buffer, 0);
                    modified = true;
                }
            }
            // Navigation: Left Arrow
            (_, _, "Left" | "U+0025") => {
                let pos = self.buffer.caret_position().0;
                if pos > 0 {
                    let mut prev = pos - 1;
                    while prev > 0 && !self.buffer.is_char_boundary(prev) {
                        prev -= 1;
                    }
                    let _ = self.buffer.set_caret_position(TextPosition(prev));
                    modified = true;
                }
            }
            // Navigation: Right Arrow
            (_, _, "Right" | "U+0027") => {
                let pos = self.buffer.caret_position().0;
                let len = self.buffer.len();
                if pos < len {
                    let mut next = pos + 1;
                    while next < len && !self.buffer.is_char_boundary(next) {
                        next += 1;
                    }
                    let _ = self.buffer.set_caret_position(TextPosition(next));
                    modified = true;
                }
            }
            // Navigation: Up Arrow
            (_, _, "Up" | "U+0026") => {
                let pos = self.buffer.caret_position();
                if let Ok(line_col) = self.buffer.line_column_from_position(pos) {
                    if line_col.line > 0 {
                        let target = LineColumn {
                            line: line_col.line - 1,
                            column: line_col.column,
                            byte_offset_in_line: 0,
                        };
                        if let Ok(target_pos) = self.buffer.position_from_line_column(target) {
                            let _ = self.buffer.set_caret_position(target_pos);
                            modified = true;
                        }
                    }
                }
            }
            // Navigation: Down Arrow
            (_, _, "Down" | "U+0028") => {
                let pos = self.buffer.caret_position();
                if let Ok(line_col) = self.buffer.line_column_from_position(pos) {
                    if line_col.line + 1 < self.buffer.line_count() {
                        let target = LineColumn {
                            line: line_col.line + 1,
                            column: line_col.column,
                            byte_offset_in_line: 0,
                        };
                        if let Ok(target_pos) = self.buffer.position_from_line_column(target) {
                            let _ = self.buffer.set_caret_position(target_pos);
                            modified = true;
                        }
                    }
                }
            }
            // Backspace: Delete character or selection
            (_, _, "BackSpace" | "Backspace" | "U+0008") => {
                if !self.buffer.selection().is_collapsed() {
                    let range = self.buffer.selection().range();
                    let _ = self.buffer.delete(range.start.0, range.end.0);
                    let line = self.buffer.byte_to_line(range.start.0).unwrap_or(0);
                    self.lexer_cache.retokenize_from(&self.buffer, line);
                    modified = true;
                } else {
                    let caret = self.buffer.caret_position().0;
                    if caret > 0 {
                        let mut prev = caret - 1;
                        while prev > 0 && !self.buffer.is_char_boundary(prev) {
                            prev -= 1;
                        }
                        let _ = self.buffer.delete(prev, caret);
                        let line = self.buffer.byte_to_line(prev).unwrap_or(0);
                        self.lexer_cache.retokenize_from(&self.buffer, line);
                        modified = true;
                    }
                }
            }
            // Enter: Auto-indentation
            (_, _, "Return" | "KP_Enter" | "U+000D") => {
                let caret = self.buffer.caret_position().0;
                let cur_line = self.buffer.byte_to_line(caret).unwrap_or(0);
                let line_text = self.buffer.get_line_content(cur_line).unwrap_or_default();

                // Preserve leading spaces/tabs
                let indent_len = line_text.chars().take_while(|c| c.is_whitespace()).count();
                let indent = &line_text[..indent_len];

                let mut insert_str = String::with_capacity(1 + indent.len());
                insert_str.push('\n');
                insert_str.push_str(indent);

                let token = self.buffer.begin_undo_action().unwrap();
                if !self.buffer.selection().is_collapsed() {
                    let range = self.buffer.selection().range();
                    let _ = self.buffer.delete(range.start.0, range.end.0);
                }
                let _ = self.buffer.insert(self.buffer.caret_position().0, &insert_str);
                let _ = self.buffer.end_undo_action(token);

                self.lexer_cache.retokenize_from(&self.buffer, cur_line);
                modified = true;
            }
            // Tab: Insert 4 spaces
            (_, _, "Tab" | "U+0009") => {
                let caret = self.buffer.caret_position().0;
                let _ = self.buffer.insert(caret, "    ");
                let line = self.buffer.byte_to_line(caret).unwrap_or(0);
                self.lexer_cache.retokenize_from(&self.buffer, line);
                modified = true;
            }
            _ => {}
        }

        if modified {
            self.ensure_caret_visible();
            self.caret_blink_visible = true;
            self.last_blink_time = Instant::now();
        }

        modified
    }

    /// Scrolls viewport if needed to keep caret on-screen.
    pub fn ensure_caret_visible(&mut self) {
        let caret = self.buffer.caret_position();
        if let Ok(line_col) = self.buffer.line_column_from_position(caret) {
            let caret_y = line_col.line as f32 * self.line_height;
            if caret_y < self.scroll_y {
                self.scroll_y = caret_y;
            } else if caret_y + self.line_height > self.scroll_y + self.viewport_height {
                self.scroll_y = caret_y + self.line_height - self.viewport_height;
            }

            let gutter_width = calculate_gutter_width(self.buffer.line_count(), self.char_width);
            let caret_x = gutter_width + (line_col.column as f32 * self.char_width);
            if caret_x < self.scroll_x + gutter_width {
                self.scroll_x = (caret_x - gutter_width).max(0.0);
            } else if caret_x > self.scroll_x + self.viewport_width {
                self.scroll_x = caret_x - self.viewport_width + 40.0;
            }
        }
    }

    /// Renders the complete editor frame into a retained CanvasScene display list.
    pub fn render_scene(&self) -> CanvasScene {
        let total_lines = self.buffer.line_count();
        let gutter_width = calculate_gutter_width(total_lines, self.char_width);
        let mut scene = CanvasScene::new(self.viewport_width, self.viewport_height);

        // 1. Editor Canvas Background Fill
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 0,
                y: 0,
                width: self.viewport_width as i32,
                height: self.viewport_height as i32,
            },
            fill: Some(self.theme.background),
            stroke: None,
            stroke_width: 0,
        });

        // Compute visible line range
        let first_line = (self.scroll_y / self.line_height).floor() as usize;
        let visible_count = (self.viewport_height / self.line_height).ceil() as usize + 1;
        let last_line = (first_line + visible_count).min(total_lines.saturating_sub(1));

        let caret_line = self.buffer
            .line_column_from_position(self.buffer.caret_position())
            .map(|lc| lc.line)
            .unwrap_or(0);

        // 2. Active Caret Line Highlight
        if caret_line >= first_line && caret_line <= last_line {
            let active_y = (caret_line as f32 * self.line_height) - self.scroll_y;
            scene.primitives.push(CanvasPrimitive::Rect {
                rect: CanvasRect {
                    x: gutter_width as i32,
                    y: active_y as i32,
                    width: (self.viewport_width - gutter_width) as i32,
                    height: self.line_height as i32,
                },
                fill: Some(self.theme.active_line_background),
                stroke: None,
                stroke_width: 0,
            });
        }

        // 3. Selection Rectangles
        let selection = self.buffer.selection();
        if !selection.is_collapsed() {
            let sel_range = selection.range();
            let start_lc = self.buffer.line_column_from_position(sel_range.start).unwrap();
            let end_lc = self.buffer.line_column_from_position(sel_range.end).unwrap();

            for line in start_lc.line..=end_lc.line {
                if line < first_line || line > last_line {
                    continue;
                }
                let line_y = (line as f32 * self.line_height) - self.scroll_y;
                let start_col = if line == start_lc.line { start_lc.column } else { 0 };
                let end_col = if line == end_lc.line {
                    end_lc.column
                } else {
                    let len = self.buffer.get_line_content(line).unwrap_or_default().chars().count();
                    len + 1
                };

                let sel_x = gutter_width + (start_col as f32 * self.char_width) - self.scroll_x;
                let sel_w = (end_col.saturating_sub(start_col) as f32) * self.char_width;

                scene.primitives.push(CanvasPrimitive::Rect {
                    rect: CanvasRect {
                        x: sel_x.max(gutter_width) as i32,
                        y: line_y as i32,
                        width: sel_w as i32,
                        height: self.line_height as i32,
                    },
                    fill: Some(self.theme.selection_background),
                    stroke: None,
                    stroke_width: 0,
                });
            }
        }

        // 4. Code Syntax Token Text Runs
        for line_idx in first_line..=last_line {
            let line_y = (line_idx as f32 * self.line_height) - self.scroll_y;
            let line_text = self.buffer.get_line_content(line_idx).unwrap_or_default();

            if let Some(tokens) = self.lexer_cache.get_tokens(line_idx) {
                for token in tokens {
                    if token.kind == TokenType::Whitespace || token.start >= line_text.len() {
                        continue;
                    }
                    let end = token.end.min(line_text.len());
                    let token_str = &line_text[token.start..end];

                    let char_col = line_text[..token.start].chars().count();
                    let token_x = gutter_width + (char_col as f32 * self.char_width) - self.scroll_x;

                    let color = match token.kind {
                        TokenType::Keyword => self.theme.keyword,
                        TokenType::Type => self.theme.type_name,
                        TokenType::Function => self.theme.function,
                        TokenType::Comment => self.theme.comment,
                        TokenType::StringLiteral => self.theme.string_literal,
                        TokenType::NumericLiteral => self.theme.numeric_literal,
                        TokenType::Operator => self.theme.operator,
                        TokenType::Punctuation => self.theme.punctuation,
                        _ => self.theme.default_text,
                    };

                    scene.primitives.push(CanvasPrimitive::Text {
                        pos: (token_x as i32, line_y as i32),
                        text: token_str.to_owned(),
                        color,
                        size: self.font_size as u8,
                    });
                }
            } else {
                let text_x = gutter_width - self.scroll_x;
                scene.primitives.push(CanvasPrimitive::Text {
                    pos: (text_x as i32, line_y as i32),
                    text: line_text,
                    color: self.theme.default_text,
                    size: self.font_size as u8,
                });
            }
        }

        // 5. Caret Indicator
        if self.caret_blink_visible {
            if let Ok(line_col) = self.buffer.line_column_from_position(self.buffer.caret_position()) {
                if line_col.line >= first_line && line_col.line <= last_line {
                    let caret_x = gutter_width + (line_col.column as f32 * self.char_width) - self.scroll_x;
                    let caret_y = (line_col.line as f32 * self.line_height) - self.scroll_y;
                    scene.primitives.push(CanvasPrimitive::Rect {
                        rect: CanvasRect {
                            x: caret_x as i32,
                            y: (caret_y + 1.0) as i32,
                            width: 2,
                            height: (self.line_height - 2.0) as i32,
                        },
                        fill: Some(self.theme.caret_color),
                        stroke: None,
                        stroke_width: 0,
                    });
                }
            }
        }

        // 6. Line Number Gutter Background Fill
        scene.primitives.push(CanvasPrimitive::Rect {
            rect: CanvasRect {
                x: 0,
                y: 0,
                width: gutter_width as i32,
                height: self.viewport_height as i32,
            },
            fill: Some(self.theme.gutter_background),
            stroke: None,
            stroke_width: 0,
        });

        // 7. Gutter Vertical Divider Line
        scene.primitives.push(CanvasPrimitive::Line {
            from: (gutter_width as i32, 0),
            to: (gutter_width as i32, self.viewport_height as i32),
            color: self.theme.gutter_divider,
            width: 1,
        });

        // 8. Line Number Text Rendering
        let digits = if total_lines < 100 { 3 } else { (total_lines as f32).log10().floor() as usize + 1 };
        for line_idx in first_line..=last_line {
            let line_y = (line_idx as f32 * self.line_height) - self.scroll_y;
            let line_num_str = format!("{:>width$}", line_idx + 1, width = digits);
            let color = if line_idx == caret_line {
                self.theme.caret_color
            } else {
                self.theme.gutter_foreground
            };
            scene.primitives.push(CanvasPrimitive::Text {
                pos: (10, line_y as i32),
                text: line_num_str,
                color,
                size: self.font_size as u8,
            });
        }

        scene
    }
}
```

### Main Application Wiring

The main entry point creates an `native_gui::Ui` instance, attaches the canvas, registers a layout root, and wires the status line:

```rust,no_run
use native_gui::prelude::*;

struct EditorApp {
    state: CodeEditorState,
    canvas: WidgetId,
    status_bar: WidgetId,
}

impl<B: Backend> App<B> for EditorApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("native-gui Code Editor"))?;
        ui.set_size(window, 900, 650)?;

        let root_box = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root_box, ContainerDirection::Vertical)?;
        ui.attach(window, root_box)?;

        self.canvas = ui.create(WidgetKind::Canvas, None)?;
        ui.set_size(self.canvas, 900, 610)?;
        ui.set_flex_grow(self.canvas, 1.0)?;
        ui.attach(root_box, self.canvas)?;

        self.status_bar = ui.create(WidgetKind::Label, Some("Ln 1, Col 1 | UTF-8 | Rust"))?;
        ui.attach(root_box, self.status_bar)?;

        let scene = self.state.render_scene();
        ui.set_canvas_scene(self.canvas, &scene)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        match event {
            UiEvent::KeyDown { key, ctrl, shift, .. } => {
                if self.state.handle_key_down(&key, ctrl, shift) {
                    let scene = self.state.render_scene();
                    ui.set_canvas_scene(self.canvas, &scene)?;

                    let pos = self.state.buffer.caret_position();
                    let lc = self.state.buffer.line_column_from_position(pos).unwrap();
                    let dirty_flag = if self.state.buffer.is_dirty() { " *" } else { "" };
                    let status = format!(
                        "Ln {}, Col {} | {} lines | {} bytes{} | UTF-8 | Rust",
                        lc.line + 1,
                        lc.column + 1,
                        self.state.buffer.line_count(),
                        self.state.buffer.len(),
                        dirty_flag,
                    );
                    let _ = ui.set_text(self.status_bar, &status);
                }
            }
            UiEvent::WindowResized { width, height, .. } => {
                self.state.viewport_width = width as f32;
                self.state.viewport_height = height.saturating_sub(40) as f32;
                let scene = self.state.render_scene();
                ui.set_canvas_scene(self.canvas, &scene)?;
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    let initial_source = r#"// Welcome to the Native GUI Native Code Editor!
fn fibonacci(n: u64) -> u64 {
    match n {
        0 => 0,
        1 => 1,
        _ => fibonacci(n - 1) + fibonacci(n - 2),
    }
}

fn main() {
    println!("Fibonacci(10) = {}", fibonacci(10));
}
"#;

    let app = EditorApp {
        state: CodeEditorState::new(initial_source),
        canvas: WidgetId(0),
        status_bar: WidgetId(0),
    };
    app::run("native-gui Code Editor", app)
}
```

---

## 6. Headless Verification & Conformance Testing

To guarantee software reliability across CI environments without requiring a native display server or physical graphics hardware, `native-gui` tests code editor state logic headlessly using `MockBackend`.

### Conformance Test Suite (L1–L2)

Below is an automated test suite verifying buffer edits, undo/redo transactions, multi-line indentation, and syntax cache invalidation:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use native_gui_code_editor::buffer::{PieceTableBuffer, TextPosition, Selection, BufferError};

    #[test]
    fn test_piece_table_insertion_and_line_queries() {
        let mut buf = PieceTableBuffer::new("line one\nline two\nline three");
        assert_eq!(buf.line_count(), 3);

        // Insert new line between line one and line two
        buf.insert(9, "line one point five\n").unwrap();
        assert_eq!(buf.line_count(), 4);
        assert_eq!(buf.get_line_content(1).unwrap(), "line one point five");
        assert_eq!(buf.get_line_content(2).unwrap(), "line two");
    }

    #[test]
    fn test_utf8_multibyte_boundary_safety() {
        let mut buf = PieceTableBuffer::new("alpha 🚀 omega");
        let rocket_start = 6;
        let rocket_end = 10; // 4-byte UTF-8 sequence

        // Valid boundary insertions
        assert!(buf.insert(rocket_start, "[").is_ok());
        assert!(buf.insert(rocket_end + 1, "]").is_ok());

        // Invalid boundary insertion rejected
        let inner_pos = 8;
        assert_eq!(
            buf.insert(inner_pos, "X"),
            Err(BufferError::InvalidUtf8Boundary(inner_pos))
        );
    }

    #[test]
    fn test_incremental_lexer_cache_convergence() {
        let source = "/* block start\nmiddle line\nend of block */\nlet x = 42;";
        let mut buf = PieceTableBuffer::new(source);
        let mut cache = LexerCache::new();
        cache.retokenize_from(&buf, 0);

        // Lines 0..2 are comments; line 3 is code
        let tokens_line3 = cache.get_tokens(3).unwrap();
        assert_eq!(tokens_line3[0].kind, TokenType::Keyword); // "let"

        // Insert newline inside block comment
        buf.insert(15, "extra comment line\n").unwrap();
        cache.retokenize_from(&buf, 1);

        // Verify downstream code line still recognized as Keyword
        let new_tokens_line4 = cache.get_tokens(4).unwrap();
        assert_eq!(new_tokens_line4[0].kind, TokenType::Keyword);
    }

    #[test]
    fn test_undo_transaction_and_save_point_restoration() {
        let mut buf = PieceTableBuffer::new("initial text");
        buf.set_save_point();
        assert!(!buf.is_dirty());

        let token = buf.begin_undo_action().unwrap();
        buf.insert(12, " step 1").unwrap();
        buf.insert(19, " step 2").unwrap();
        buf.end_undo_action(token).unwrap();

        assert_eq!(buf.get_text(), "initial text step 1 step 2");
        assert!(buf.is_dirty());

        // Single undo reverts entire transaction
        assert!(buf.undo().unwrap().is_some());
        assert_eq!(buf.get_text(), "initial text");
        assert!(!buf.is_dirty()); // Returned to durable save point!
    }

    #[test]
    fn test_search_and_replace_all() {
        let mut buf = PieceTableBuffer::new("let a = 1; let b = 1; let c = 1;");
        let count = buf.replace_all("1", "42", true).unwrap();

        assert_eq!(count, 3);
        assert_eq!(buf.get_text(), "let a = 42; let b = 42; let c = 42;");

        // Single undo reverts all three replacements
        assert!(buf.undo().unwrap().is_some());
        assert_eq!(buf.get_text(), "let a = 1; let b = 1; let c = 1;");
    }
}
```

### Defragmentation & Compaction Strategy

In long-running editing sessions with tens of thousands of individual character keystrokes, the `Vec<Piece>` descriptor array can fragment into thousands of small pieces. While memory consumption remains modest (each `Piece` descriptor is only 32 bytes), walking a 10,000-piece array on line queries introduces latency.

A standard defragmentation strategy evaluates fragmentation depth and compacts descriptors during idle periods:

```rust
impl PieceTableBuffer {
    /// Evaluates fragmentation and compacts the buffer if piece count exceeds threshold.
    pub fn maybe_defragment(&mut self, threshold: usize) {
        if self.piece_count() > threshold && !self.is_dirty() {
            let full_text = self.get_text();
            let new_buf = PieceTableBuffer::new(&full_text);
            self.original = new_buf.original;
            self.add = String::new();
            self.pieces = new_buf.pieces;
        }
    }
}
```

---

## 7. Advanced Capabilities & Roadmap Extensions

Once the foundational triad (Piece Table buffer, incremental lexer, and visual gutter) is operational, the editor can be extended with advanced IDE capabilities:

### 1. Language Server Protocol (LSP) Diagnostics

Language servers emit line and column diagnostic spans with severities (`Error`, `Warning`, `Information`, `Hint`). Per the ST-004 Diagnostics Specification:
- **Gutter Indicators:** Render warning triangles or red error glyphs at `(gutter_margin_x, line_y)`.
- **Inline Squiggles:** Render wavy sinusoidal or zigzag underline primitives beneath diagnostic token ranges.

### 2. Structural Code Folding

Blocks delimited by braces `{ ... }`, parentheses `( ... )`, or indentation levels can be collapsed:
- **Folding Margin:** A clickable gutter column rendering `▼` (expanded) and `▶` (collapsed) disclosure chevrons.
- **Hidden Line Mask:** A bitset marking collapsed lines so viewport layout skips them during line geometry computation.

### 3. High-Contrast & Accessible Themes

In accessibility modes (Windows High Contrast, GTK High Contrast):
- Background colors default to the system window background (black or white).
- Foreground syntax colors automatically map to high-contrast system palette tokens (`WindowText`, `HighlightText`), ensuring a minimum WCAG AAA $7:1$ contrast ratio.
- Caret navigation updates accessible screen reader cursors (`IAccessible2` / `NSAccessibility`).

---

## Summary Checklist for Code Editor Implementers

When embedding or customizing an editor control in `native-gui`:

- [x] **Use `PieceTableBuffer`:** Never use raw contiguous strings for mutable code editing.
- [x] **Enforce UTF-8 Character Boundaries:** Always check `is_char_boundary` before calculating byte slices or caret navigation offsets.
- [x] **Cache Line Tokens:** Restrict re-tokenization to edited lines; never run full-document synchronous lexer passes during keystroke handlers.
- [x] **Cull Viewport Rendering:** Render only the visible line slice $[V_{\text{first}}, V_{\text{last}}]$ into the canvas display list.
- [x] **Group Multi-Step Edits:** Wrap formatting, replace all, and auto-indent actions in `begin_undo_action` / `end_undo_action` blocks.
- [x] **Sync Line Gutter Width:** Compute gutter width dynamically using $\lfloor \log_{10}(\text{lines}) \rfloor + 1$ to prevent line number clipping.
