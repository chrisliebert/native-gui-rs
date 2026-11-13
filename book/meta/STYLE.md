# Style Guide

The book must read like one author wrote it, even though it is maintained by many
sessions. These rules are binding for every chapter and every maintenance update.

## Voice and audience

- **Second person, present tense.** "You create the window, then attach the label."
  Not "the developer creates" and not "we will have created".
- **Direct and concrete.** Prefer a working snippet over an abstract paragraph. The
  reader is a competent Rust developer; do not explain what a `struct` is, do explain
  why the shared model looks the way it does.
- **Honest.** Never describe a capability as working if it is partial, Mock-only, or
  unimplemented. Every such statement carries either an inline note or a pointer to
  `docs/backlog.md` IDs and the platform matrix.
- **No self-congratulation.** Do not announce the book's own honesty in prose
  ("honestly", "the honest choice", "the honesty machinery"). State the fact
  directly; reserve the word for the `> **Honesty.**` callout and its
  definitions.
- **Calm.** No hype adjectives ("amazing", "revolutionary"). The project's marketing
  material lives in `docs/business/launch-blog-post.md`; the book argues with facts.

## Terminology (canonical forms)

| Concept | Term | Notes |
|---|---|---|
| The whole library | **Native GUI** (crate `native-gui`) | Native Rust GUI; never "NGRS" in prose |
| The shared widget/event model | **the shared model** | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/ui.rs` |
| The `Backend` trait boundary | **the seam** | First mention: "the seam (the `Backend` trait)" |
| A platform implementation | **backend** or **lane** | "the Win32 lane" is idiomatic in this repo's docs |
| The headless test backend | **Mock** (`MockBackend`) | Always capitalized as a proper name |
| Native Windows backend | **Win32** | Windows API controls via `windows-rs` |
| Native Linux backend | **GTK4** | GTK 4 via `gtk4-rs` |
| macOS backend | **Cocoa** | AppKit via `objc2` / `objc2-app-kit` |
| Browser backend | **Web** (`WebBackend`) | WebAssembly on `wasm32-unknown-unknown`; semantic HTML5 controls via `wasm-bindgen` / `web-sys`; not a webview |
| Terminal backend (in development) | **terminal lane (TUI)** | Cell-grid backend in `crates/native-gui-tui`; 76/76 captures in the current manifest |
| A property of a backend that may be missing | **capability** | Missing capabilities surface as `GuiError::UnsupportedCapability` |
| Consistent behavior across lanes | **parity** | Consistent behavior across Mock, GTK4, Win32, and Cocoa |

## Code samples

- Rust fences use ```` ```rust ````. Shell fences use ```` ```bash ````.
- Samples follow the library's current API exactly. If a sample cannot run as shown
  (for example it is partial), end it with a `// ...` marker on its own line and say
  what was elided.
- **Provenance.** Every non-trivial sample names the source it mirrors (`crates/...` or
  `examples/...`) in the surrounding text, or is explicitly marked as a verified
  fragment. Unverifiable samples are rewritten to the verified fragment — never
  guessed. (Board finding BD-02.)
- Do not use `#`-hidden-line doctest syntax in the book; the book is not compiled by
  `cargo test`. Instead, mark incomplete snippets explicitly.
- Keep samples under ~40 lines. Longer programs point at the example file under
  `examples/` instead of inlining everything.
- Prefer the high-level bootstrap (`app::run`, `App`, `Routes`) for new code, and say
  so when showing the lower-level loop (`Ui::run_until_closed`) for teaching purposes.
- Every command is copy-pasteable on the platform stated in the surrounding text.

## Platform notes

Use this pattern for per-lane differences:

> **Platform note.** GTK4 repaints via CSS while Win32 paints with `WM_CTLCOLOR*`
> brushes, so background colors can differ in saturation between lanes.

Anything that only compiles on one OS must be gated in the sample's text: say
"on Windows" in the sentence, never leave it implied.

## Diagrams

- Mermaid fences (```` ```mermaid ````) only. Keep to `flowchart`, `sequenceDiagram`,
  `stateDiagram-v2`, and `gantt`.
- Every diagram has a caption line beneath it in italics starting with *Figure*.
- Diagrams must match the crate layout; the layered architecture diagram in
  `README.md` is the canonical view — do not invent a competing one.

## Images and screenshots

- **Relative paths.** Link screenshot assets using relative Markdown syntax resolving
  to `docs/screenshots/` (e.g. `![Button on Windows](../../docs/screenshots/windows/widgets/gui_widget_button.png)`).
- **Descriptive alt text.** Always provide concise, screen-reader-friendly alt text.
- **Caption line.** Every screenshot must be immediately followed by an italicized caption
  line starting with `*Figure <Chapter>.<Sequence>: <Description> (<source_example_if_applicable>).*`
- **Visual containment and platform scope.** Multi-platform comparison figures use bordered tables with explicit column badges, clickable full-resolution thumbnail links, and technology subcaptions. Use the three-column desktop triad (`Windows · Win32`, `macOS · Cocoa`, `Linux · GTK4`) when the discussion is specifically about native desktop controls. Appendix G is the complete capture inventory: it includes every captured example-matrix image from `manifest.json` and every captured action-state image from `showcase.json`. Example and action-state comparisons use five columns (`Windows · Win32`, `macOS · Cocoa`, `Linux · GTK4`, `Web · WASM`, `TUI · Cell Grid`) and show pending or unsupported cells as text. Other chapters may use five-column tables when Web or TUI behavior is part of the comparison. Keep browser and cell-grid differences explicit; their inclusion documents those renderers and does not claim native desktop widget parity.
- **Honesty.** State the platforms (e.g., Windows Win32, macOS Cocoa, Linux GTK4) explicitly in the caption.
  Never present mockups as shipped implementations or overstate backend maturity.

## Data visualizations

- Use static SVG images for quantitative charts so GitHub and mdBook readers do
  not need a chart plugin. Keep explanatory diagrams in the Mermaid forms above.
- Link shared assets under `docs/visualizations/` instead of duplicating the same
  chart in the book. Include an SVG title/description, descriptive Markdown alt
  text, and the same chapter-numbered caption format as other images.
- Name the metric, units, host/date or snapshot date, and source table/dataset.
  Use zero-based linear axes for bars; label any other scale explicitly.
- Preserve exact source tables and link them near the chart. Show sample spread
  when available; never relabel ranges of medians as confidence intervals.
- Treat charts as static evidence snapshots: refresh values, geometry, captions,
  and dates together when sources change. CI configuration, measured performance,
  manual captures, and capability support are different claims.

## Structure inside a chapter

1. `# Chapter N — Title` (matching OUTLINE.md and SUMMARY.md).
2. One-paragraph problem statement: what the reader will be able to do.
3. **In this chapter:** a short bulleted list of what is covered.
4. Body sections (`##`, `###`), each with a concrete anchor example.
5. **Summary** section: 3–6 bullets of take-aways.
6. **Try it** section: 1–3 exercises and the exact command to verify. Exercises
   reference stable anchors — files, commands, walkthrough scenarios — never line
   numbers or transient UI details. (Board finding BD-11.)
7. *Sources:* line listing the repo files the chapter documents (kept in sync with
   `meta/SOURCES.md`).

Appendices use a lighter skeleton: title, body, `*Sources:*` line, and an optional
**See also** pointer. They are reference material, not teaching chapters, and are
exempt from the Summary/Try-it requirements.

## Page accounting

- 1 page ≈ 300 words (prose + code), counted with `wc -w` on the file.
- Update the chapter's `Current pp` in `meta/OUTLINE.md` whenever a maintenance pass
  changes length by more than half a page.

## Maintenance rules

- The code is the source of truth; when prose and code disagree, fix the prose and
  note it in `meta/polish-log.md`.
- Never delete a chapter heading; renames must update `SUMMARY.md`, `OUTLINE.md`, and
  every cross-reference in the same edit.
- Cross-references inside the book use relative Markdown links so they work on
  GitHub and in mdBook.
- Every maintenance update ends with a `polish-log.md` entry: date, files, reason,
  and the backlog ID or source that triggered it.
- The book is a proprietary commercial publication (All Rights Reserved) accompanying an
  open-source MIT library. Keep copyright and proprietary publication notices intact; do
  not state or imply that the book is open source or MIT-licensed.
