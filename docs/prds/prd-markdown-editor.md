# PRD: MarkPad — a live-rendered Markdown word processor

## 1. Product overview

### 1.1 Document title and version

- PRD: native-gui MarkPad (live Markdown editor)
- Version: 1.0
- Date: 2026-10-03
- Epic design for backlog rows `B-792` (epic) and `MD-001`–`MD-008` (`B-793`–`B-803`); see the internal backlog.

User story IDs continue the canonical scheme in [prd-core.md](prd-core.md) and the sibling PRDs; the highest id in use is `GH-072`, so this epic starts at `GH-073`.

### 1.2 Product summary

MarkPad is a **WordPad-style word processor whose file format is plain Markdown**. The user types into a single document surface that is *rendered while it is edited*: headings are large, bold text is bold, links are coloured, code is monospaced, and the Markdown syntax that produced the formatting fades into the background instead of disappearing behind a separate preview pane. Saving writes the exact `.md` text the user sees, byte for byte — there is no hidden rich model.

The application is built on genuine native text controls — `GtkTextView` on Linux, RichEdit 4.1 on Windows, `NSTextView` on macOS — with native menus, a native toolbar using ArtProvider icons, and the library theme system for light/dark appearance. No webview, no custom-drawn text engine.

It ships as a paired native and headless example (`gui_markpad` + `mock_markpad` in this PRD; shipped in `apps/native-gui-examples/examples/` as `gui_markdown_editor` + `mock_markdown_editor`) over a backend-agnostic core in `apps/native-gui-examples/examples/common/` (`markdown_core.rs` for document semantics, and `markdown_editor.rs` for the app core), following the same split as the notepad, paint, and file-manager apps.

### 1.3 Why this epic now

- **It forces the library's most-requested missing control.** native-gui has `TextArea` (plain text) but no styled-text widget; the `StyledText` advanced family is only a stub. A `RichText` widget with offset-stable style runs is the smallest native primitive that unlocks editors, log viewers, chat transcripts, and syntax highlighting.
- **It exercises drag-and-drop for real.** `UiEvent::FilesDropped` exists, but browsers drag URLs and text, not files. A Markdown editor is the canonical consumer for URL/text drop and clipboard image paste.
- **It is the productivity counterpart to Paint.** Paint edits pixels; MarkPad edits documents. Together with the notepad pair it gives the "real desktop apps in Rust" story a polished, screenshot-ready flagship.
- **Most of it is implementable headlessly first.** Parsing, styling, formatting commands, drop translation, and undo are pure functions over a string and can land with full test coverage before any native widget row completes.

## 2. Goals

### 2.1 Business goals

- Ship a credible daily-driver Markdown editor that looks at home on GNOME and Windows 11.
- Land a reusable `RichText` widget with Mock + GTK + Win32 parity (Cocoa following) as a library capability, not an example hack.
- Produce flagship gallery screenshots (light and dark) for the README and book.

### 2.2 User goals

- Write formatted documents without learning Markdown, while still producing clean, portable `.md` files.
- Drag an image from the file manager or a link from a browser straight into the document.
- Use familiar word-processor affordances: toolbar buttons, Format menu, keyboard shortcuts, undo/redo, unsaved-changes prompt.
- Switch between light and dark themes, or follow the system.

### 2.3 Non-goals

- WYSIWYG fidelity for HTML embedded in Markdown, footnotes, math, or Mermaid in v1.
- A hidden rich-text document model or `.rtf`/`.docx` export (export may be filed later).
- A custom text layout engine or webview-based renderer.
- Collaborative editing, cloud sync, or plugins.
- Spell checking beyond what the native control provides for free.

## 3. User personas

### 3.1 Key user types

- **Writers** who want formatting without syntax.
- **Developers** who keep READMEs, notes, and docs in Markdown and want a fast native editor.
- **Library adopters** evaluating Native GUI who need a convincing rich-text example to copy from.

### 3.2 Basic persona details

- **Ana, technical writer:** drafts in Markdown for a docs site; wants headings and tables to look right while typing and screenshots to drop in as images.
- **Sam, developer:** opens `README.md` from a terminal, fixes a list and a link, saves, closes. Wants keyboard-first editing and zero format drift in diffs.

### 3.3 Role-based access

Single-user desktop app; no roles.

## 4. Functional requirements

- **Document model (Priority: P0)**
  - The document is a UTF-8 Markdown string; it is the only source of truth.
  - Saving writes the buffer unchanged (no reflow, no normalisation, line endings preserved).
  - Supported CommonMark + GFM constructs: ATX/Setext headings, emphasis, strong, strikethrough, inline code, fenced/indented code blocks, block quotes, ordered/unordered/task lists, links, autolinks, images, thematic breaks, tables.
- **Live rendering (Priority: P0)**
  - The buffer text is never rewritten by rendering; styling is applied as style runs keyed by source byte ranges, so the caret and selection never jump while typing.
  - Markdown markers (`#`, `**`, `` ` ``, `>`, and `[text](url)`) render "dimmed" (reduced contrast, smaller scale); the content they mark renders with the target style.
  - Restyling is incremental-friendly (whole-document restyle must stay under 16 ms for a 100 KB document on the Mock benchmark; native rows measure their own budget).
- **Formatting commands (Priority: P0)**
  - Toggle bold, italic, strikethrough, inline code on the selection (or the word at the caret); toggling twice is the identity.
  - Set heading level 0–6 on the current line(s); toggle bullet, numbered, task list, and quote on the current line(s).
  - Insert link (wraps selection as link text), image, table skeleton, horizontal rule.
- **Drag and drop / paste (Priority: P0 for files, P1 for URLs/text/images)**
  - Dropping image files inserts `` `![name](relative/path.png)` `` at the drop offset (relative to the document directory when saved).
  - Dropping other files inserts `` `[name](path)` ``; dropping a URL inserts `<url>` or `` `[selection](url)` ``; dropping text inserts it verbatim.
  - Pasting an image from the clipboard saves it next to the document (`assets/paste-<timestamp>.png`) and inserts image Markdown.
- **App shell (Priority: P0)**
  - Menus: File (New, Open, Open Recent, Save, Save As, Close/Exit), Edit (Undo, Redo, Cut, Copy, Paste, Select All, Find), Format (Bold, Italic, Strikethrough, Code, Heading 1–3, Normal text), Insert (Link, Image, Table, Rule, Task), View (Light, Dark, Follow system, Show syntax toggle), Help (About, Markdown cheat sheet).
  - Toolbar with ArtProvider icons for file, history, inline formatting, headings, lists, insert, and theme toggle; checkable tools reflect formatting state at the caret.
  - Status bar: word count, character count, `Ln x, Col y`, dirty marker, file name.
  - Close guard prompts to save unsaved changes; title shows `name.md — MarkPad` with `•` when dirty.
- **Theming (Priority: P1)**
  - Uses `Theme::light()` / `Theme::dark()` and `ThemeMode`; style colours (links, code background, dimmed markers, quote bar) derive from `ThemeColors` so both modes are legible.

## 5. User experience

### 5.1 Layout

```
┌ name.md — MarkPad ─────────────────────────────────────────┐
│ File  Edit  Format  Insert  View  Help                     │
│ [New][Open][Save] | [↶][↷] | [B][I][S][<>] | [H▾] | [•][1.][☐][❝] | [🔗][🖼][▦][―] | [◐] │
├────────────────────────────────────────────────────────────┤
│                                                            │
│   # Heading            (large, bold, `#` dimmed)           │
│   Some **bold** and *italic* text with a [link](…).        │
│   > quoted paragraph   (indented, quote colour)            │
│   - [x] task item                                          │
│   ![diagram](assets/diagram.png)   (image below, MD-005)   │
│                                                            │
├────────────────────────────────────────────────────────────┤
│ 128 words · 742 chars          Ln 4, Col 12         • edited│
└────────────────────────────────────────────────────────────┘
```

The editor surface is a single `RichText` widget filling the window, with a comfortable readable measure (padding from `ThemeSpacing`).

### 5.2 Core flows

1. **Open → edit → save:** File ▸ Open (or drop a `.md` on the window) loads the document, the editor styles it, the user types, the dirty marker appears, Ctrl+S writes it.
2. **Format by toolbar:** select text, click **B** → `**…**` wraps the selection, the text renders bold, markers dim, selection is preserved around the content.
3. **Drop an image:** drag `diagram.png` from the file manager onto a paragraph → `` `![diagram](diagram.png)` `` is inserted at the drop point and (MD-005) the image renders inline.
4. **Drop a link:** drag a URL from a browser → `<https://…>` (or `` `[selection](https://…)` `` when text is selected).
5. **Theme switch:** View ▸ Dark → shell and document colours swap; the document text is untouched.

### 5.3 Live-preview editing specification

- **Offset stability invariant:** the widget text equals the Markdown source at all times. Rendering only produces `TextRun { range: Range<usize>, style: TextStyle }`. Any implementation that rewrites text to render it violates the contract.
- **Marker treatment:** marker ranges use `TextStyle::dimmed` (and optionally a smaller scale). When "Show syntax" is off, markers outside the caret's current block are additionally rendered at minimum scale (Typora-style concealment) — still present in the buffer, so copy/paste and caret motion remain exact.
- **Restyle cadence:** restyle after each `TextChanged`, coalesced to one restyle per event-loop turn.

### 5.4 Keyboard map

| Shortcut | Action |
|---|---|
| Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+Shift+S | New / Open / Save / Save As |
| Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) | Undo / Redo |
| `Ctrl+B` / `Ctrl+I` / `Ctrl+Shift+X` / `` `Ctrl+` `` | Bold / Italic / Strikethrough / Code |
| Ctrl+1…Ctrl+3 / Ctrl+0 | Heading 1–3 / Normal text |
| Ctrl+Shift+8 / Ctrl+Shift+7 / Ctrl+Shift+9 | Bulleted / Numbered / Task list |
| Ctrl+K | Insert link |
| Ctrl+F | Find |

### 5.5 States

- **Empty:** new untitled document with a dimmed placeholder hint.
- **Dirty:** `•` in title and status bar; close guard armed.
- **Error:** open/save failures surface through `AlertDialog` (and in-window status feedback) with the OS error text; the buffer is never lost.

### 5.6 Accessibility and visual polish

- The native text control supplies screen-reader access; style runs never replace text.
- Toolbar tools have tooltips and accelerators; every toolbar action is also in a menu.
- Colour contrast for dimmed markers stays ≥ 3:1 against the background in both themes.

## 6. User stories

### 6.1 GH-073 — Open, edit, and save Markdown without format drift (P0)

- **Description:** As a writer, I open an existing `.md`, edit it, and save it, and the file changes only where I typed.
- **Acceptance criteria:**
  - Loading then saving an untouched file is byte-identical (including CRLF files).
  - Dirty tracking and the close guard follow edits and saves.

### 6.2 GH-074 — See formatting while typing (P0)

- **Description:** As a writer, headings, emphasis, code, quotes, lists, and links render styled as I type, with syntax dimmed.
- **Acceptance criteria:**
  - Every supported construct yields style runs whose ranges match the source spans exactly (engine tests).
  - The caret never moves as a side effect of restyling (native widget tests).

### 6.3 GH-075 — Format with toolbar, menus, and shortcuts (P0)

- **Acceptance criteria:**
  - Toggle commands are involutions on the same selection.
  - Heading/list/quote commands operate on every line touched by the selection.
  - Toolbar checked state reflects the formatting at the caret.

### 6.4 GH-076 — Drop images, files, and links (P0 files / P1 URLs and text)

- **Acceptance criteria:**
  - Dropped image paths become image Markdown, relative to the document directory when one exists.
  - Dropped URLs become autolinks or wrap the selection.
  - Drop inserts at the drop offset and is a single undo step.

### 6.5 GH-077 — Paste screenshots (P1)

- **Acceptance criteria:** a clipboard image is written to `assets/` beside the document and inserted as image Markdown; unsaved documents prompt to save first.

### 6.6 GH-078 — Inline images (P2)

- **Acceptance criteria:** image Markdown whose target resolves to a local file renders the picture in-flow below the source span, scaled to the editor width; editing the path updates the image.

### 6.7 GH-079 — Themes (P1)

- **Acceptance criteria:** light, dark, and follow-system modes recolour shell and document styles; screenshots exist for both.

### 6.8 GH-080 — Headless proof (P0)

- **Acceptance criteria:** `mock_markpad` runs open → format → drop → undo → save → reopen on the Mock backend and prints a PASS/FAIL summary; it runs in CI.

## 7. Architecture

### 7.1 Module layout

| Piece | Location | Row |
|---|---|---|
| Markdown engine (parse → runs, commands, drop translation, undo, stats) | `apps/native-gui-examples/examples/common/markdown_core.rs` | MD-002 |
| `RichText` widget kind, `TextRun`/`TextStyle`, `Ui::set_rich_text_runs` | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-mock/src/lib.rs` | MD-003a |
| GTK / Win32 / Cocoa implementations | `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa}/src/lib.rs` | MD-003b/c/d |
| URL/text drop events, clipboard image paste | `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs`, backends | MD-004 |
| Inline images | `Ui::set_rich_text_images`, backends | MD-005 |
| Formatting icon roles | `crates/native-gui-core/src/artprov.rs` | MD-008 |
| App shell + entry points | `apps/native-gui-examples/examples/common/markdown_editor.rs`, `apps/native-gui-examples/examples/gui_markdown_editor.rs`, `apps/native-gui-examples/examples/mock_markdown_editor.rs` | MD-006 |

The parser is `pulldown-cmark` (pure Rust, offset iterator) as an example-level dev-dependency; the library stays parser-free.

### 7.2 Shared types (sketch, finalised in MD-003a)

```rust
pub struct TextStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub monospace: bool,
    pub scale: f32,            // 1.0 = body size
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub dimmed: bool,          // marker treatment; backend picks theme-aware contrast
    pub indent: u16,           // paragraph indent level (quotes, lists)
    pub link: Option<String>,
}

pub struct TextRun {
    pub range: std::ops::Range<usize>, // byte offsets into the widget text
    pub style: TextStyle,
}

impl<B: Backend> Ui<B> {
    pub fn set_rich_text_runs(&mut self, id: WidgetId, runs: &[TextRun]) -> GuiResult<()>;
}
```

Runs may overlap; later runs layer over earlier ones field-by-field. Ranges must lie on UTF-8 boundaries; backends convert to their native units (GTK char offsets, RichEdit UTF-16 positions, `NSRange` UTF-16).

### 7.3 Native mapping

| Concern | GTK4 | Win32 | Cocoa |
|---|---|---|---|
| Control | `GtkTextView` + `GtkTextBuffer` | RichEdit 4.1 (`MSFTEDIT_CLASS`) | `NSTextView` |
| Run styling | `GtkTextTag` per distinct style, `apply_tag` over iters | `EM_EXSETSEL` + `EM_SETCHARFORMAT` (`CHARFORMAT2W`), `EM_SETPARAFORMAT` for indent | `NSTextStorage` attributes |
| Caret preservation | tags never touch text | save/restore `CHARRANGE`, `WM_SETREDRAW` off/on | attributes never touch text |
| Change events | `changed`, `mark-set` | `EN_CHANGE`, `EN_SELCHANGE` | `textDidChange`, `textViewDidChangeSelection` |
| Drops | `GtkDropTarget` (`GdkFileList`, `text/uri-list`, `G_TYPE_STRING`) | OLE `IDropTarget` (`CF_HDROP`, `UniformResourceLocatorW`, `CF_UNICODETEXT`) | `registerForDraggedTypes` |
| Inline images | `GtkTextChildAnchor` + `GtkPicture` | RTF `\pict` / OLE object | `NSTextAttachment` |

### 7.4 Undo

The engine owns undo/redo as snapshots of `(text, selection)` coalesced per typing burst; native control undo is disabled for `RichText` so menu, toolbar, and shortcut undo are identical on every backend and testable on Mock.

## 8. Test plan

| Level | Coverage |
|---|---|
| L1 unit | `markdown_core` runs, commands, drop translation, undo, stats, CRLF round-trip |
| L2 Mock | `RichText` spec/property rows, `functional_all_widget_kinds_create_attach_show`, `mock_markpad` walkthrough |
| L3 native smoke | `gui_markpad` headless GTK run (`scripts/run_widget_examples_headless.sh`), Win32 runtime on a Windows host |
| L4 visual | Light/dark gallery captures (MD-007) |

## 9. Milestones and sequencing

1. MD-001 (this PRD) → MD-002 engine (parallel with MD-003a and MD-008).
2. MD-003a Mock API → MD-003b GTK and MD-003c Win32 in parallel → MD-003d Cocoa.
3. MD-004 drop/paste in parallel with MD-003b/c.
4. MD-006 app once MD-002 + MD-003a land (native polish follows each backend row).
5. MD-005 inline images, then MD-007 closeout.

## 10. Risks

- **UTF-8 ↔ native offset conversion** is the main correctness risk; every backend row must test non-ASCII text (emoji, CJK) explicitly.
- **RichEdit restyle flicker/perf** on large documents — mitigate with `WM_SETREDRAW`, diffing runs, and restyling only changed blocks once measured.
- **Drop semantics differ per OS** (browsers offer URLs, file managers offer files, some apps offer both) — MD-004 defines a single priority order: files › URLs › text.
