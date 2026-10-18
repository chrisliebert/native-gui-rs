# PRD: Book Screenshot Integration & Visual Grounding ("The Native Contract" Illustrated Edition)

## 1. Product Overview

### 1.1 Document Title and Version

- **PRD**: Visual Grounding and Screenshot Integration for *The Native Contract*
- **Version**: 1.0
- **Date**: 2026-09-15
- **Epic**: Book Visual Grounding (`B-416`–`B-426` in `docs/backlog.md`)
- **User Story Range**: `GH-062`–`GH-072` (continuing from `prd.md`, `docs/prds/prd-file-manager.md`, `docs/prds/prd-photo-gallery.md`, and `docs/prds/prd-paint-app.md`)

### 1.2 Product Summary

*The Native Contract* (`book/`) is the canonical technical book for `native-gui`, designed as a ~500-page first-edition reference that bridges architectural theory, API contracts, platform backends, real-world case studies, and engineering operations. While the manuscript provides rigorous prose, exact code samples, and Mermaid architectural diagrams, readers evaluating or learning a native graphical toolkit require direct visual evidence of what the text is describing.

This Epic delivers comprehensive, structured visual grounding across the entire book:
1. **Contextual Screenshots**: Integrating crisp, native captures of single controls, composite layouts, dialogs, and full-featured applications directly alongside the code and concepts that construct them.
2. **Cross-Platform Visual Parity Callouts**: Comparing Windows (Win32), macOS (Cocoa), Linux (GTK4), Web (WASM), and TUI (Cell Grid) captures to visually demonstrate platform-authentic look-and-feel differences and shared model parity.
3. **Automated Asset Verification**: Extending `scripts/check_book.py` and CI testing to parse and validate every image link in the book, ensuring zero dead links, zero orphan images, and strict compliance with `book/meta/STYLE.md` captioning rules.
4. **Dual-Target Asset Resolution**: Supporting seamless rendering across GitHub Markdown view, local mdBook HTML builds, ePub exports, and future printed PDF distributions.

### 1.3 Why This Epic Now

- **Visual Reinforcement for Complex UI Concepts**: Explaining container nesting, tab traversal, split panes, or tree multi-selection without screenshots places undue cognitive load on readers. Visuals provide immediate mental models.
- **Proof of "Real Native Controls" Claim**: The core value proposition of `native-gui` is that it renders genuine Win32 and GTK4 controls rather than webviews or simulated canvas pixels. Visual screenshots prove this claim on every page.
- **Rich Asset Base Already Exists**: The repository already maintains a robust suite of 150+ high-resolution screenshots in `docs/screenshots/` (applications, widgets, blog graphics, and visual QA manifests). Integrating these assets into the book leverages existing work with zero new capture overhead for primary desktop lanes.
- **Publication Readiness**: As *The Native Contract* approaches first-edition completion, visual illustrations transform it from a technical manual into a polished, professional volume.

---

## 2. Goals & Non-Goals

### 2.1 Business & Pedagogical Goals

- **Immediate Reader Comprehension**: Every major widget, layout pattern, dialog flow, and case study application must be accompanied by an annotated screenshot showing the exact rendered result.
- **Cross-Platform Fidelity Proof**: Illustrate platform-specific rendering differences (e.g., Win32 `WM_CTLCOLOR` styling vs GTK4 Adwaita CSS) with side-by-side figures.
- **Zero-Drift Asset Pipeline**: Integrate screenshot validation into `scripts/check_book.py` so any deleted or renamed screenshot breaks the build before merging.
- **Dual Compatibility**: Assets must render cleanly in mdBook HTML output (`mdbook build book`), GitHub web preview, and Markdown IDE extensions.

### 2.2 Non-Goals

- **No Synthetic Mock Ups for Shipped Controls**: Avoid artificial UI drawings when genuine captured screenshots of running examples exist.
- **No In-Book Video / Animated GIF Bloat**: Keep book assets strictly to optimized static PNG/SVG images to maintain fast page loads and printability.
- **No Fictional Backend Claims**: If Cocoa captures are in development, they must be labeled as *In Development* or *Planned* in accordance with `book/meta/STYLE.md` honesty guidelines.

---

## 3. Visual Style & Captioning Standards

All embedded screenshots in `book/` must adhere to the formatting standard defined in `book/meta/STYLE.md`:

### 3.1 Markdown Syntax & Relative Paths

Images must be linked using relative Markdown syntax from the containing chapter file to the screenshot asset:

```markdown
![Descriptive alt text for accessibility](../../docs/screenshots/windows/widgets/gui_widget_button.png)
*Figure 5.1: Native Win32 button control in default, focused, and disabled states (gui_widget_button).*
```

### 3.2 Caption Conventions

1. **Figure Numbering**: Formatted as `*Figure <Chapter>.<Sequence>: <Description> (<source_example_if_applicable>).*`
2. **Platform Callouts**: When depicting platform-specific controls, the caption or surrounding prose must state the platform explicitly (e.g., *Figure 19.1: Win32 native TreeView with hierarchical indent guides*).
3. **Comparative Figures**: When showing multi-platform comparisons, captions must clarify the displayed backends across the five platform lanes (e.g., *Figure 22.2: Native button rendering across five platforms: Windows Win32, macOS Cocoa, Linux GTK4, Web WASM, and TUI Cell Grid (gui_widget_button).*).

---

## 4. Chapter-by-Chapter Visual Grounding Map

The book consists of 50 Markdown files across 6 Parts and Appendices. The table below establishes the canonical screenshot assignment for each chapter:

| Part / Chapter | Topic / Anchor | Primary Screenshot Assets | Figure Concept / Description |
|---|---|---|---|
| **Front Matter** | Preface & Reading Paths | `docs/screenshots/blog/desktop-composition.png` | Overview of the full Native GUI application suite |
| **Ch 1: Why Native** | Native vs Webview footprint | `docs/screenshots/blog/native-window.png`, `docs/audits/the-webview-tax.md` | Clean native window frame vs bloated browser chrome |
| **Ch 2: Rust GUI Landscape** | Architecture Comparison | `docs/screenshots/blog/architecture-diagram.png` | Layered comparison of retained, immediate, and native models |
| **Ch 3: Hello, Window** | First App / Counter | `docs/screenshots/windows/widgets/gui_widget_window.png`, `gui_widget_button.png` | Minimal runnable window with interactive button & label |
| **Ch 4: Architecture** | One Model, Four Lanes | `docs/screenshots/blog/architecture-diagram.png` | Shared UI layer dispatching to Win32, GTK4, Cocoa, and Mock |
| **Ch 5: The Widget Model** | Core Primitive Vocabulary | `docs/screenshots/blog/widget-vocabulary.png`, `docs/screenshots/windows/widgets/gui_multi_widget.png` | Visual inventory of the 20+ core `WidgetKind` variants |
| **Ch 6: Notepad Walkthrough** | Complete Editor App | `docs/screenshots/windows/apps/gui_notepad.png` | Notepad application: menu bar, toolbar, text area, status bar |
| **Ch 7: App Bootstrap & Routing** | App Trait & Routes | `docs/screenshots/windows/widgets/gui_declarative_demo.png` | Declarative UI demo showing route dispatch and reactive updates |
| **Ch 8: State, Lifecycle & Layout** | Containers & Directions | `docs/screenshots/windows/widgets/gui_widget_container_directions.png`, `gui_widget_container_scroll.png`, `gui_widget_split_pane.png` | Horizontal/vertical box layout, scrollable panes, split panes |
| **Ch 9: Events and Input** | Keyboard, IME & Tab Order | `docs/screenshots/windows/widgets/gui_keyboard.png`, `gui_taborder.png`, `gui_event_dispatch.png` | Keyboard stream monitor, IME composition, tab traversal |
| **Ch 10: Menus & Shortcuts** | Native Menu Bars & Accelerators | `docs/screenshots/windows/widgets/gui_menu_example.png` | Hierarchical menus, checkable items, keyboard shortcut badges |
| **Ch 11: Dialogs & Modals** | Native Alerts & Pickers | `docs/screenshots/windows/widgets/gui_widget_alert_dialog.png`, `gui_widget_file_chooser_dialog.png` | OS-native message dialogs (Info/Warn/Error) and file pickers |
| **Ch 12: Themes, Styling & Art** | Theming & Stock Icons | `docs/screenshots/windows/widgets/gui_widget_theme.png`, `gui_widget_background_colors.png`, `gui_artprov.png` | Dynamic theme toggle, background colors, DPI-aware stock art |
| **Ch 13: Data Widgets** | Lists, Trees & Grids | `docs/screenshots/windows/widgets/gui_widget_data_grid.png`, `gui_widget_data_list.png`, `gui_widget_tree_view.png` | DataGrid tabular view, virtual DataList, hierarchical TreeView |
| **Ch 14: Canvas & Painting** | 2D Retained & Vulkan Surface | `docs/screenshots/windows/widgets/gui_widget_vulkan_canvas.png`, `gui_vulkan_paint.png` | Direct GPU rendering canvas embedded inside a native window |
| **Ch 15: Background Work & Async** | Workers & Process Monitor | `docs/screenshots/windows/widgets/gui_background_tasks.png`, `gui_process_monitor.png` | Non-blocking background worker progress bar, child process log |
| **Ch 16: Persistence & Settings** | Preferences & Wizard | `docs/screenshots/windows/apps/gui_preferences.png`, `gui_wizard.png` | Multi-tab settings dialog with validation, multi-step setup wizard |
| **Ch 17: Backend Contract** | The Backend Seam | `docs/screenshots/blog/architecture-diagram.png` | Trait boundary connecting shared `Ui` to platform implementations |
| **Ch 18: Mock Backend** | Headless Testing | Terminal test output / ASCII flow diagram | Headless assertion of widget counts, parentage, and event queues |
| **Ch 19: Win32 Backend** | Native Windows Controls | `docs/screenshots/windows/widgets/gui_widget_group_box.png`, `gui_widget_text_input.png`, `gui_widget_combo_box.png` | Classic Windows desktop styling with native system font and focus |
| **Ch 20: GTK4 Backend** | Native Linux Controls | `docs/screenshots/linux/widgets/gui_widget_group_box.png`, `gui_widget_text_input.png`, `gui_widget_combo_box.png` | Modern GNOME Adwaita styling with CSS theming and rounded widgets |
| **Ch 21: Cocoa Backend** | macOS AppKit Roadmap | macOS platform architecture diagram / mockup | AppKit target-action and delegate architecture |
| **Ch 22: Parity & Capabilities** | Cross-Platform Matrix | Side-by-side comparison (Win32 vs GTK4 `gui_widget_button`, `gui_widget_slider`) | Visual proof of identical API yielding authentic platform look |
| **Ch 23: Porting a Widget** | Lifecycle of a Port | Widget state machine / lifecycle diagram | Architecture diagram of porting a widget from Mock to Win32/GTK |
| **Ch 24: The Test Matrix** | L0-L4 Test Levels | CI workflow matrix report illustration | Platform/backend testing matrix overview |
| **Ch 25: Screenshots & Visual QA** | Screenshot Pipeline | `docs/screenshots/windows/apps/gui_controls_lab.png` | Interactive Controls Lab with widget inspector and live preview |
| **Ch 26: Performance & Benchmarks**| Memory & Startup Graphs | `benches/` performance bar chart diagram | Memory footprint (<15MB) and startup latency (<20ms) |
| **Ch 27: Pitfalls Field Guide** | Layout clipping & DPI errors | Visual clipping example vs corrected layout | Common layout traps (unbounded containers, DPI rounding gaps) |
| **Ch 28: Advanced Controls** | Controls Lab & Accessibility | `docs/screenshots/windows/apps/gui_controls_lab.png`, `gui_access.png`, `gui_spin_control.png` | Deep-dive controls: inspector, accessible tree readout, spin box |
| **Ch 29: File Manager** | Case Study 1 | `docs/screenshots/windows/apps/gui_file_manager.png` | Dual-pane file browser: places tree, path bar, file list, properties |
| **Ch 30: Paint App** | Case Study 2 | `docs/screenshots/windows/apps/gui_paint.png` | MS Paint-style editor: tool palette, swatches, canvas drawing |
| **Ch 31: Photo Gallery** | Case Study 3 | `docs/screenshots/windows/apps/gui_photo_gallery.png` | Lighttable photo browser: thumbnail grid, inspector, full viewer |
| **Ch 32: WYSIWYG Builder** | Case Study 4 | `docs/screenshots/windows/apps/gui_wysiwyg_editor.png` | Visual designer: palette, drag-and-drop canvas, property editor |
| **Ch 33: Migrating from Webviews**| Case Study 5 | Comparison diagram: webview architecture vs Native GUI | Memory and binary size reduction case study |
| **Ch 34: Working in the Repo** | Contributor Workflows | Contributor tooling flow diagram | PR checklist, automated checkers, and testing loop |
| **Ch 35: The Road Ahead** | 5-Year Roadmap | Five-year milestone roadmap diagram | Desktop milestones, canvas expansion, ecosystem growth |
| **Appendix A: Quick Reference** | Widget Reference Atlas | Thumbnail gallery of all 20+ core widgets (`docs/screenshots/windows/widgets/gui_widget_*.png`) | Visual index mapping each `WidgetKind` to its rendered control |
| **Appendix C: Platform Matrix** | Feature Matrix | Visual capability matrix grid | Platform capability visual reference |
| **Appendix F: Book Maintenance** | Hygiene Pipeline | Book checker pipeline diagram | `check_book.py` integrity validation pipeline |

---

## 5. User Stories

### 5.1 GH-062 — Book Visual Grounding Standards & Pipeline Architecture (P0)
**Description**: As a book maintainer, I want unambiguous guidelines for embedding images, specifying paths, formatting captions, and managing asset resolution so that all 35 chapters adhere to a unified editorial standard.  
**Acceptance Criteria**:
- `book/meta/STYLE.md` updated with explicit "Images and Figures" section defining path rules, alt-text requirements, figure numbering, and caption syntax.
- All image paths use relative markdown links resolving correctly from their chapter subdirectories.

### 5.2 GH-063 — Automated Book Image Reference Hygiene Checker (P0)
**Description**: As a CI system and developer, I want `scripts/check_book.py` to automatically detect broken image references, malformed figure captions, or missing image assets in `book/` so that no visual regression reaches main.  
**Acceptance Criteria**:
- `scripts/check_book.py` enhanced with `check_images()` regex scanner verifying that every `\![...](path)` target exists on disk.
- Self-test suite in `scripts/check_book.py` includes fixture tests for valid images, broken image paths, and missing captions.
- Running `python scripts/check_book.py` reports `0 issue(s)`.

### 5.3 GH-064 — Part I Foundations Visual Grounding (P1)
**Description**: As a reader learning native GUI concepts, I want Chapters 1–5 to show the minimal runnable window, architectural diagrams, and the core widget vocabulary so I can visualize the framework's foundation.  
**Acceptance Criteria**:
- Chapters 1, 2, 3, 4, and 5 embed screenshots of `gui_widget_window`, `gui_widget_button`, architecture diagrams, and the widget vocabulary sheet.
- All figures carry conforming captions with figure numbering and source attribution.

### 5.4 GH-065 — Part II Application Architecture & Layout Visual Grounding (P1)
**Description**: As an application developer, I want Chapters 6–11 to visually illustrate Notepad, declarative routing, container layout directions, event/keyboard streams, native menus, and modal dialogs.  
**Acceptance Criteria**:
- Chapters 6–11 embed screenshots of `gui_notepad`, `gui_declarative_demo`, `gui_widget_container_directions`, `gui_widget_container_scroll`, `gui_widget_split_pane`, `gui_keyboard`, `gui_taborder`, `gui_menu_example`, `gui_widget_alert_dialog`, and `gui_widget_file_chooser_dialog`.
- Figures clearly demonstrate state changes, focus order, and dialog types.

### 5.5 GH-066 — Part II Advanced Controls, Theming & Data Widgets Visual Grounding (P1)
**Description**: As a developer building data-heavy apps, I want Chapters 12–16 to show themes, stock art icons, DataGrid tables, TreeView hierarchies, Canvas drawing, background task progress, and Preferences tabs.  
**Acceptance Criteria**:
- Chapters 12–16 embed screenshots of `gui_widget_theme`, `gui_widget_background_colors`, `gui_artprov`, `gui_widget_data_grid`, `gui_widget_data_list`, `gui_widget_tree_view`, `gui_widget_vulkan_canvas`, `gui_background_tasks`, `gui_process_monitor`, and `gui_preferences`.

### 5.6 GH-067 — Part III Platform Backend Visual Comparisons & Parity (P1)
**Description**: As a systems architect, I want Chapters 17–23 to show authentic Win32 controls vs GTK4 controls side-by-side so I can evaluate cross-platform fidelity and behavioral parity.  
**Acceptance Criteria**:
- Chapters 19 and 20 showcase native Win32 and GTK4 controls.
- Chapter 22 includes side-by-side comparative figures demonstrating button, text input, checkbox, and container styling on Windows and Linux.
- Captures honestly represent current backend status without overstating Cocoa readiness.

### 5.7 GH-068 — Part IV Quality, Visual QA & Operations Visual Grounding (P1)
**Description**: As a QA lead, I want Chapters 24–28 to illustrate the visual QA pipeline, Controls Lab inspector, performance benchmark profiles, and common layout pitfalls.  
**Acceptance Criteria**:
- Chapters 25 and 28 embed screenshots of `gui_controls_lab`, `gui_access`, `gui_spin_control`, and the visual QA manifest workflow.
- Chapter 27 visually illustrates clipping traps and DPI coordinate handling.

### 5.8 GH-069 — Part V Application Case Studies Visual Integration (P1)
**Description**: As a product engineer, I want Chapters 29–33 to display full-window captures of the five showcase applications: File Manager, Paint App, Photo Gallery, WYSIWYG Builder, and Webview Migration demo.  
**Acceptance Criteria**:
- Chapter 29: `gui_file_manager` (dual-pane browser, tree view, breadcrumbs).
- Chapter 30: `gui_paint` (raster canvas, tool palette, color swatches).
- Chapter 31: `gui_photo_gallery` (thumbnail grid, photo inspector, viewer).
- Chapter 32: `gui_wysiwyg_editor` (visual designer palette, canvas, property inspector).
- Chapter 33: Webview vs Native comparative architecture and memory figures.

### 5.9 GH-070 — Part VI & Appendices Visual Quick Reference Atlas (P2)
**Description**: As a developer seeking a quick visual lookup, I want Appendix A to provide a comprehensive thumbnail visual atlas of all 20+ `WidgetKind` controls.  
**Acceptance Criteria**:
- Appendix A contains a complete visual table linking every widget kind to its rendered native control screenshot.
- Chapter 34 and 35 include contributor workflow and 5-year roadmap diagrams.

### 5.10 GH-071 — Cross-Platform Comparative Figures & Platform Notes (P2)
**Description**: As a cross-platform developer, I want chapters explaining layout, colors, and fonts to include comparative callouts showing how identical code produces distinct native platform affordances.  
**Acceptance Criteria**:
- Chapters 8, 12, 19, 20, and 22 feature comparative figures highlighting Win32 vs GTK4 native affordances (e.g. system font rendering, dark title bars, focus rings).

### 5.11 GH-072 — Asset Optimization & mdBook / PDF Pipeline Verification (P2)
**Description**: As a release engineer, I want all integrated screenshot assets optimized for fast loading and verified with mdBook build pipelines.  
**Acceptance Criteria**:
- All linked images are compressed PNGs under 300 KB each.
- `mdbook build book` (when mdbook is installed) executes cleanly without missing asset warnings.

---

## 6. Implementation Phases & Backlog Mapping

The Epic is broken into 11 distinct backlog work items (`B-416`–`B-426` in `docs/backlog.md`):

| Backlog ID | Priority | Phase / Scope | Target User Stories | Key Deliverables |
|---|---|---|---|---|
| **B-416** | P1 | **Epic: Book Screenshot Integration** | `GH-062`–`GH-072` | Master Epic design & tracking in `docs/prds/prd-book-screenshot-integration.md` |
| **B-417** | P1 | **Tooling: Image Link & Caption Validator** | `GH-062`, `GH-063` | Update `scripts/check_book.py` with image path validation & self-test suite |
| **B-418** | P1 | **Style Guide & Editorial Standards** | `GH-062` | Update `book/meta/STYLE.md` with image/figure conventions & caption grammar |
| **B-419** | P1 | **Part I Foundations Integration** | `GH-064` | Embed screenshots & figures in Ch 1–5 (`ch-01` to `ch-05`) |
| **B-420** | P1 | **Part II Core Application Integration** | `GH-065` | Embed screenshots & figures in Ch 6–11 (Notepad, Layout, Events, Menus, Dialogs) |
| **B-421** | P1 | **Part II Advanced App Features Integration** | `GH-066` | Embed screenshots & figures in Ch 12–16 (Themes, Data Widgets, Canvas, Workers, Settings) |
| **B-422** | P1 | **Part III Backends & Parity Integration** | `GH-067`, `GH-071` | Embed Win32/GTK4/Cocoa captures & comparative figures in Ch 17–23 |
| **B-423** | P1 | **Part IV Quality & Operations Integration** | `GH-068` | Embed Controls Lab, accessibility inspector & QA captures in Ch 24–28 |
| **B-424** | P1 | **Part V Case Studies Integration** | `GH-069` | Embed full application captures in Ch 29–33 (File Manager, Paint, Photos, WYSIWYG) |
| **B-425** | P2 | **Part VI & Appendix Visual Atlas** | `GH-070` | Embed contributor diagrams in Ch 34–35 and visual widget atlas in Appendix A |
| **B-426** | P2 | **Ledger Audit & Polish Log Refresh** | `GH-072` | Resync `meta/OUTLINE.md` word/page counts, run `check_book.py`, log in `meta/polish-log.md` |

---

## 7. Quality & Verification Gates

1. **Hygiene Script**: `python scripts/check_book.py` must report `0 issue(s)` and pass `--self-test`.
2. **Backlog Integrity**: `python scripts/check_backlog.py` must report `0 issue(s)` and `0 warning(s)`.
3. **No Broken Links**: Every image reference `\![...](path)` must resolve to a valid file on disk relative to the markdown document.
4. **Editorial Consistency**: Every figure must have an italicized caption line (`*Figure X.Y: ...*`) immediately following the image.
5. **Page Ledger Accounting**: Update `book/meta/OUTLINE.md` to reflect adjusted page counts (1 page ≈ 300 words).
