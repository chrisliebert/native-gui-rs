# Polish Log

## Maintenance updates

### Comparison figures: one frame rule, same-state lanes, honest captions (2026-11-14 UTC)

Trigger: Chris Liebert's review of the 2026-11-13 PDF. The comparison figures had mismatched sizes, borders and caption baselines (Figs 3.1, 3.2, 15.2), a Win32 Checkbox label painted black on the dark theme (Fig 12.1), Win32 and Cocoa layouts collapsed into one row (Fig 12.2), an inconsistent GPU cube (Fig 14.3), and lanes showing different app states (Fig 15.3). Earlier passes only checked sources, the manifest and the atlas; nobody looked at the printed pages.

- **Presentation rule (`scripts/build_book_pdf.py`, `normalize_comparison_figures`):** every screenshot row gets one frame box: same width, same aspect ratio (clamped to 0.75–2.0), a neutral 1 px border, and no shadow or grey letterbox. Captures are measured in logical px (macOS 144 dpi = 2x, Windows 120 dpi = 1.25x). The same trim rule applies to every lane: drop the alpha margin, flatten onto white, and for chrome-less lanes also drop flat right/bottom padding, but never below the largest framed window in the row. All lanes in a row share one visible scale. A capture that would fill less than half of its frame is enlarged, by at most 1.5x; frames are at least 360 logical px wide; a figure with a single capture prints it at most at natural size (1 logical px = 1 CSS px). Lanes with no image (Withheld, Pending capture, Unsupported) get the same frame with their note inside. Build-time derivatives are crops cached in `book/.figure-cache/`; source PNGs are untouched.
- **Same-state rule (`docs/screenshots/comparison-holds.json`, `scripts/screenshot_holds.py`):** 73 lane captures (43 examples) that show a different app state or a visible defect (overlap, clipping, missing or collapsed controls) are withheld from chapter figures, Appendix A and the Appendix G atlas, each with a reason and a backlog row (B-1480–B-1488). `check_book.py` check 8 fails if a held capture is shown again.
- **Captions:** rewrote Figures 5.3, 6.1, 8.3, 8.4, 9.1, 9.3, 11.2, 12.1, 12.2, 12.3, 13.1, 14.3, 15.2, 15.3, 16.2, 25.2, 28.2, 29.1, 30.1, 31.1 and 32.1 as short, plain statements of what is shown and what is withheld, without explaining mismatches away. Atlas captions name only the lanes that have a capture and drop the old notes that explained differences.
- **Code fixes (need recapture):** core default Container/GroupBox direction is now vertical (B-1482); Win32 dark theme now honours the text colour on checkbox, radio and group box captions (B-1481); the Metal GPU Paint cube uses the shared reference pose and projection (B-1480).
- **Diagrams:** 14 cached Mermaid SVGs were HTML-serialised (`<br>`), so Chrome printed them as broken-image icons (for example Figure 28.1). The build now treats malformed SVGs as stale, points `mmdc` at the system Chrome, and keeps mermaid's XML text in the batch renderer.
- **Guards:** `check_book_pdf_layout.py` check 4 (frames per row equal within 1 pt, images inside their frames, frames inside the text column, no unframed table images); `build_book_pdf_test.py` frame-rule and guard fixtures; `check_book.py --self-test` held-capture fixtures. The rule to render and inspect every comparison page before calling a build good is in `AGENTS.md` and `.agents/skills/book-update/SKILL.md`.
- **Files touched:** `scripts/build_book_pdf.py`, `scripts/build_book_pdf_test.py`, `scripts/check_book.py`, `scripts/check_book_pdf_layout.py`, `scripts/screenshot_holds.py`, `scripts/update_book_screenshot_atlas.py`, `docs/screenshots/comparison-holds.json`, `docs/backlog.md`, `book/media/diagrams/*.svg` (14), 18 chapter/appendix files, `AGENTS.md`, `.agents/skills/book-update/SKILL.md`, `.gitignore`.
- **Verification:** every page with a comparison row was rendered and inspected. Measurements and checks are in the PR description.

### About the Author Front Matter & wxWidgets Heritage Addition (2026-11-13 UTC)

Trigger: Monograph synchronization (`/book-update`) for biographical and architectural origin documentation requested for *The Native Contract*:
- **Front Matter Preface (`book/front/01-preface.md`):**
  - Added dedicated `## About the Author` section documenting author Chris Liebert's background (systems architect and software engineer based in Portland, Oregon with 15+ years experience, passion for high-performance software, Rust, operating systems, UI craftsmanship, and technical documentation).
  - Documented Native GUI's foundational heritage and primary inspiration from wxWidgets (genuine native OS controls under a unified contract without embedded browsers or custom-rendered canvas approximations).
  - Detailed personal background, community involvement, hands-on craftsmanship, and personal interests.
  - Updated closing preface signature to author Chris Liebert.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):**
  - Re-measured page and word count for `front/01-preface.md`: 1,468 words ≈ 4.9 pp (target 5.0 pp; total manuscript: 61 files, 165,632 words, 552.1 pp).
- **Files touched:**
  - `book/front/01-preface.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages` (165,632 words ≈ 552.1 pp), `python scripts/check_all.py`.

### Full Chapter Review: Source Truth, Plain Language & Compiled Samples (2026-11-12)

Trigger: a chapter-by-chapter review of the whole manuscript against library source on
`origin/main` 5a95ffe3, with two goals: every claim matches the code, and every chapter
reads warmly enough that a motivated 14-year-old can follow it. Parts I–II, the front
matter, and the appendices got the deepest pass; Parts III–VI got surgical fixes only.
No anecdotes were added; every `<!-- ANECDOTE: … -->` placeholder is untouched.

- **Plain language (front matter, Part I–II intros, Chapters 1–16, 37):** rewrote dry
  or jargon-heavy epigraphs and passages, explained terms on first use, replaced
  invented-sounding headings ("Continuous Input Virtualization Algebra", "Operational
  Invariant") with plain ones, and removed LaTeX notation from Chapter 14.
- **Factual corrections against source:**
  - Chapter 8 / Appendix H: the todo board syncs through `Bindings` (DX-005), not
    per-column dirty flags; `ImageFit` is `Contain`/`Cover`/`Fill`/`None`; no `@2x`
    loader; scale comes from `ui.displays()` / `DisplayChanged`; `artprov` supersamples 4×.
  - Chapter 9: `UiEvent` has 63 variants (catalog now points to the rest by area);
    native focus is implemented on Win32/GTK/Cocoa/TUI/Mock and refused on Web;
    `PointerMove` carries no button; `run_until_closed_with` skeleton corrected.
  - Chapter 10: Cocoa maps Ctrl/Cmd/Meta to ⌘; Cocoa toolbar (NPC-008c) and context
    menus (COCOA-005) are implemented; Try-it 1 now names `set_text_selection`.
  - Chapters 11/20, Appendix A: Color/Font dialogs are native on Win32, GTK and Cocoa
    (B-1450); only Cocoa sends live `ColorChanged`/`FontChanged`; Cocoa confirm uses
    `NSAlert runModal`.
  - Chapter 12: English ordinals use exact 1/2/3 only; isolates use RLI for RTL and LRI
    otherwise; no NFC step; backends do not mirror layout for RTL yet; Windows text is
    GDI/Uniscribe (no DirectWrite/Direct2D); binary size cites 0.66 MiB evidence;
    `FontDescriptor.family` is one name.
  - Chapter 13: native mapping table for all three desktop lanes; CSV shell does not
    save back to disk yet even though the core persistence (B-704–B-708) exists.
  - Chapter 14: Win32 canvas is GDI, Cocoa Core Graphics; `MetalCanvas` listed;
    canvas focus (B-224) implemented.
  - Chapter 15: `start_task` returns a `TaskToken`; commands include collection
    updates and `TaskEvent::Aborted`; lossless helpers; Cocoa wakes via `CFRunLoopWakeUp`.
  - Chapter 16: per-lane `data_dir`; todo board path `native-gui/todo-board`; no fsync
    in the todo board (HTTP inspector uses `sync_all`); new "Remembering the window"
    section with an honesty note (no window-position getter on `Ui`).
  - Chapters 18, 24, 37, 38, 39: samples hidden inside `#[test]` used APIs that do not
    exist (`create_widget`, `on_click`, hard-coded widget ids); rewritten as compiled
    `main` programs or reframed as hypothetical.
  - Chapter 22: Web lane maps 31 kinds to real HTML controls (MultiSelect is
    `<select multiple>`). Chapter 29 points rename overwrite to B-1451; Chapter 31 notes
    the tile-count bug (B-1473); Chapter 40 is honest that TUI does not filter control
    characters and Web does not check `isTrusted`.
- **Paths:** 170 backticked `examples/...` paths normalized to
  `apps/native-gui-examples/examples/...`; test-path shorthands expanded; the
  ways-of-work reference now points at `docs/prds/competitive-task-benchmarks/epic.md`.
- **Rebased onto `c95fac24`:** that commit added the Web multi-select capture, so the
  atlas was regenerated (`scripts/update_book_screenshot_atlas.py`) and the Web count
  moved from 74/76 to 75/76 (374 primary captures, 413 atlas images) in the preface and
  Chapters 22, 24, 25, 35, 41, the Part III intro, and Appendix C.
- **Spot-checked, unchanged:** Chapters 27, 28, 33, 34, 36 and Appendices E, F, G, I.
- **Outline ledger:** re-measured 61 files, 168,604 words, 562.0 pp.
- **Verification:** `python3 scripts/check_book.py` (0 issues),
  `python3 scripts/check_book.py --pages`, `python3 scripts/check_book_samples.py
  --compile` (199 fences, 33 standalone, all compile), `git diff --check`.

### Linux GTK & TUI Recaptures, OAF LOV Architecture & Baseline Re-blessing (2026-11-09 UTC)

Trigger: Monograph synchronization (`/book-update`) for Linux GTK multi-select open recapture (`B-1398`), Linux SQLite Explorer 1100×760 and hidden recent bar (`B-1399`), Linux File Manager fixed `/tmp/sample-home` fixture (`B-1405`), Linux SQLite ER Diagram canvas capture (`B-1393`), full 76-capture TUI lane refresh (`B-1410`), and Oracle OA Framework LOV keyboard architecture in `MultiSelectDropdown`:
- **Chapter 25 Screenshots and Visual QA (`book/part-4-quality/ch-25-screenshots-visual-qa.md`):**
  - Updated screenshot totals to 412 captured images (373 primary example-matrix captures and 39 action-state captures). Documented that both Windows Win32 and Linux GTK4 have live canvas-drawn ER view captures (`er-diagram.png`), with TUI at 100% (76/76) captured coverage.
- **Appendix G Complete Screenshot Atlas (`book/appendices/ap-g-screenshot-atlas.md`):**
  - Embedded live Linux GTK4 ER Diagram screenshot in Figure G.83 alongside Windows Win32.
  - Embedded live TUI screenshots for MetalCanvas (Fig G.61), TextInput (Fig G.71), and VulkanCanvas (Fig G.75).
- **Composite MultiSelectDropdown LOV Pattern (`multi_select_dropdown_core.rs`):**
  - Re-architected composite drop-down component following Oracle OA Framework (OAF) LOV patterns: primary `TextInput` directly in form tab order for heads-down typing, companion browse button (`▼`), native completion item integration (`set_text_completion_items`), delimiter tokenization (`,` and `;`), and `TextSubmitted`/`SuggestionSelected` commit handling.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):**
  - Re-measured page and word counts: 61 content files, 159,864 words, 532.9 pp (`python scripts/check_book.py --pages`).
- **Files touched:**
  - `book/part-4-quality/ch-25-screenshots-visual-qa.md`
  - `book/appendices/ap-g-screenshot-atlas.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
  - `apps/native-gui-examples/examples/common/multi_select_dropdown_core.rs`
  - `apps/native-gui-examples/examples/mock_multi_select_dropdown.rs`
- **Verification:** `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages` (159,864 words ≈ 532.9 pp), `python scripts/update_book_screenshot_atlas.py --check` (current), `python scripts/check_all.py` (27/27 passed).

### Win32 Dark Theming, TUI Viewport Clamping & SQLite ER Canvas Capture Synchronization (2026-11-09 UTC)

Trigger: Monograph synchronization (`/book-update`) for Win32 dark theme scrollbar trough fixes and dynamic combo box items (`B-1389`), TUI 80×24 discrete cell-grid layout quantization and tab header natural height calculation (`B-1408`), Windows SQLite Explorer ER diagram canvas capture (`B-1393`), and complete screenshot atlas / count reconciliation:
- **Chapter 19 Win32 Backend (`book/part-3-backends/ch-19-win32-backend.md`):**
  - Documented `SysListView32` dark theme non-client scrollbar styling: dynamically loading `SetWindowTheme` from `uxtheme.dll` to apply `DarkMode_Explorer` and pairing with `WM_CTLCOLORSCROLLBAR` brush routing (`B-1389`), eliminating bright white 21px scrollbar trough artifacts without breaking minimal environment portability.
  - Documented dynamic combo box item replacement via `set_combo_box_items` utilizing `CB_RESETCONTENT`, `CB_ADDSTRING`, and `CB_SETCURSEL` in the Edge Behaviors table.
- **Chapter 41 Beyond the Desktop: WebAssembly and the Terminal (`book/part-3-backends/ch-41-wasm-and-tui.md`):**
  - Documented TUI viewport layout constraints: root windows clamp dimensions to the discrete 80×24 cell grid (640×384 px), and multi-page `Tabs` containers measure natural height from the tab bar header rather than the sum of hidden page contents (`B-1408`).
- **Chapter 25 Screenshots and Visual QA (`book/part-4-quality/ch-25-screenshots-visual-qa.md`):**
  - Updated embedded screenshot counts to 408 total images (370 primary example-matrix captures and 38 action-state captures), documenting the live canvas-drawn ER view captured on Windows (`er-diagram.png`).
- **Appendix G Complete Screenshot Atlas (`book/appendices/ap-g-screenshot-atlas.md`):**
  - Embedded the newly captured Windows Win32 SQLite Explorer ER Diagram screenshot (`Figure G.83`) generated from the shared manifest via `scripts/update_book_screenshot_atlas.py`.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):**
  - Re-measured page and word counts: Chapter 19 (2,940 words, 9.8 pp), Chapter 25 (4,715 words, 15.7 pp), Chapter 41 (3,723 words, 12.4 pp), and total manuscript (61 files, 159,832 words, 532.8 pp).
- **Files touched:**
  - `book/part-3-backends/ch-19-win32-backend.md`
  - `book/part-3-backends/ch-41-wasm-and-tui.md`
  - `book/part-4-quality/ch-25-screenshots-visual-qa.md`
  - `book/appendices/ap-g-screenshot-atlas.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages` (159,832 words ≈ 532.8 pp), `python scripts/update_book_screenshot_atlas.py --check` (current), `python scripts/check_all.py` (27/27 passed).

### Visual QA Heuristics, GTK File Drops & System Tray Synchronization (2026-11-09 UTC)

Trigger: Monograph synchronization (`/book-update`) for automated visual glitch heuristics (`B-1388`), GTK desktop file manager drag-and-drop targets (`B-1383`), StatusNotifierItem system tray integration (`B-1387`), and book sample count reconciliation:
- **Chapter 25 Screenshots and Visual QA (`book/part-4-quality/ch-25-screenshots-visual-qa.md`):**
  - Added new section `### Automated visual glitch heuristics` documenting the programmatic defect linter `scripts/audit_visual_glitches.py` (check 27 in `scripts/check_all.py`), describing the 3 non-semantic perceptual rules: dark-theme white trough contrast inversion (`DARK_THEME_WHITE_TROUGH`), degenerate squashed window bounds (`DEGENERATE_WINDOW_BOUNDS`), and unpainted dead-zone layout gutters (`DEAD_ZONE_LAYOUT_GUTTER`), validated by a 5/5 synthetic fixture suite (`--self-test`).
- **Chapter 20 GTK4 Backend (`book/part-3-backends/ch-20-gtk-backend.md`):**
  - Updated signal and controller mapping table to document `gtk::DropTarget` file drop registration (`B-1383`) accepting `GdkFileList`, `gio::File`, and string URI lists with `DragAction::COPY | DragAction::MOVE` for drag events from external Linux file managers (Nautilus, Thunar, Dolphin).
  - Documented `StatusNotifierItem` (`org.kde.StatusNotifierItem`) and `com.canonical.dbusmenu` session D-Bus registration (`B-1387`) for GTK system tray icons, with stock 24×24 ARGB pixmap fallback and click window-reopen event dispatch.
- **Appendix F Book Maintenance (`book/appendices/ap-f-book-maintenance.md`):**
  - Updated sample count audit to 34 standalone crate-backed samples and 165 fragments (199 total) verified by `scripts/check_book_samples.py`.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):**
  - Re-measured page and word counts: Chapter 20 (3,952 words, 13.2 pp), Chapter 25 (4,689 words, 15.6 pp), Part III (100.4 pp), Part IV (82.6 pp), and total manuscript (61 files, 159,476 words, 531.6 pp).
- **Files touched:**
  - `book/part-4-quality/ch-25-screenshots-visual-qa.md`
  - `book/part-3-backends/ch-20-gtk-backend.md`
  - `book/appendices/ap-f-book-maintenance.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py --pages` (0 issues, 159,476 words ≈ 531.6 pages), `python scripts/check_book_samples.py` (199 samples: 34 standalone, 165 fragments), `python scripts/check_all.py` (27/27 checks passed), `git diff --check` (clean).

### Benchmark Visualizations Integration (2026-11-09 UTC)

Trigger: Monograph synchronization (`/book-update`) to visualize empirical benchmark results data and integrate high-resolution vector charts into *The Native Contract*:
- **Quantitative Benchmark Vector Assets (`docs/visualizations/`):**
  - Created `docs/visualizations/competitive-benchmark-matrix.svg`: High-resolution vector chart unifying the 3 core architectural physical dimensions across Native GUI (0.67 MiB exe, 16.34 MiB working set / 2.44 MiB private commit, 443.5 ms cold time-to-window), Tauri 2 (6.70 MiB exe, 29.18 MiB shell WS, 686.9 ms TTW), egui 0.32 glow (3.67 MiB exe, 65.08 MiB WS, 1,738.6 ms TTW), and iced 0.13 wgpu (8.88 MiB exe, 129.00 MiB WS, 2,011.2 ms TTW) based on `docs/benchmarks/comparison.json`.
  - Integrated `docs/visualizations/process-memory-breakdown.svg`: Bare-window post-show working set and private commit distinguishing exclusive private commit (2.44 MiB) from shared OS DLLs, with Tauri exclusions and Electron 4-process tree floor (315.36 MiB).
  - Integrated `docs/visualizations/benchmark-budget-headroom.svg`: Headless Criterion performance on 10,000-node trees versus PRD Section 8.3 CI budgets (1,078× to 40,984× margin headroom).
- **Chapter 26 Performance and Benchmarks (`book/part-4-quality/ch-26-performance.md`):**
  - Embedded `Figure 26.5: Bare-window post-show working set and private commit` (`docs/visualizations/process-memory-breakdown.svg`).
  - Renumbered time-to-window chart to `Figure 26.6: Bare-window time-to-window samples and medians` (`docs/visualizations/startup-samples.svg`).
  - Added new subsection `### The comparative benchmark matrix` with `Figure 26.7: Multi-dimensional benchmark matrix` (`docs/visualizations/competitive-benchmark-matrix.svg`) and detailed architectural analysis of why native controls win over webview runtimes and custom GPU rasterizers.
  - Embedded `Figure 26.8: Measured headless Criterion execution versus PRD Section 8.3 CI budgets` (`docs/visualizations/benchmark-budget-headroom.svg`).
  - Updated `*Sources:*` to include the three new vector assets and `comparison-webview.json`.
- **Chapter 33 Migrating from Webviews (`book/part-5-case-studies/ch-33-migrating-from-webviews.md`):**
  - Replaced crude Mermaid Gantt chart workaround in `Figure 33.2` with high-resolution vector visual `docs/visualizations/process-memory-breakdown.svg` referencing empirical measurements from `comparison.json` and `comparison-webview.json`.
  - Updated `*Sources:*` to cite `docs/visualizations/process-memory-breakdown.svg`.
- **Outline ledger and sources reconciliation (`book/meta/OUTLINE.md`, `book/meta/SOURCES.md`):**
  - Updated Chapter 26 to 12.2 pp (3,668 words) and Chapter 33 to 6.4 pp (1,916 words) in `book/meta/OUTLINE.md`.
  - Synced documentation sources in `book/meta/SOURCES.md`.
- **Files touched:**
  - `docs/visualizations/competitive-benchmark-matrix.svg`
  - `book/part-4-quality/ch-26-performance.md`
  - `book/part-5-case-studies/ch-33-migrating-from-webviews.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/SOURCES.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py --pages` (0 issues, 159,152 words ≈ 530.5 pages), `python scripts/check_backlog.py` (0 issues), `git diff --check` (clean).

### Wave 127 Book inventory, caption honesty, and table layout (2026-11-07 UTC)

- **[B-1344, B-1358, B-1345, B-1359, B-1362]:** Book inventory claims reconciled with 76-example catalog; caption honesty rewritten across Figures 1.2, 1.3, 10.1, 11.2, 13.3, 14.3, 15.2, 15.3, 16.2, 16.3, 21.2, 25.2; raster determinism qualified as document-buffer math; Cocoa Table 21.2 print layout restructured to 3 columns.
- **Files touched:**
  - ook/part-1-foundations/ch-01-why-native.md
  - ook/part-2-building-applications/ch-10-menus-and-shortcuts.md
  - ook/part-2-building-applications/ch-11-dialogs-and-modals.md
  - ook/part-2-building-applications/ch-13-data-widgets.md
  - ook/part-2-building-applications/ch-14-canvas-and-painting.md
  - ook/part-2-building-applications/ch-15-background-work.md
  - ook/part-2-building-applications/ch-16-persistence-settings.md
  - ook/part-3-backends/ch-21-cocoa-backend.md
  - ook/part-4-quality/ch-25-screenshots-visual-qa.md
  - ook/part-5-case-studies/ch-30-paint-app.md
  - ook/meta/polish-log.md

### Narrative chapter illustrations for Chapters 39, 40, and 41 (2026-11-07 UTC)

Trigger: User request to replace placeholder images in `book/media/` for Chapters 39, 40, and 41 with full-fidelity narrative illustrations matching the other 38 chapters:
- **Chapter 39 ("The Broken Seal", `book/media/ch39-1792464395628-479ee707.jpg`):** Replaced 33 KB placeholder banner with full 1376x768 300 DPI cinematic digital oil painting depicting the hooded seeker touching the cracked violet arcane floor medallion in the vaulted crypt, with the magistrate in powdered wig watching from the shadowed alcove, overturned chalice with spilled wine, iron key, and scattered judgment manuscripts under the celestial rose window.
- **Chapter 40 ("The Fortress of Secrets", `book/media/ch40-1792464426731-0fa0f3a4.jpg`):** Replaced 33 KB placeholder banner with full 1376x768 300 DPI cinematic digital oil painting of the intelligence operative in the attic garret clutching the classified dossier to her chest while writing in her cipher journal, beside the yarn-pinned European tactical map, banker's green desk lamp, ticking brass pocket watch, and open dormer window overlooking evening city rooftops.
- **Chapter 41 ("The Roots of the World Tree", `book/media/ch41-1792464477455-2d6ed7ce.jpg`):** Replaced 33 KB placeholder banner with full 1376x768 300 DPI cinematic digital oil painting of cloaked scholars and delegates gathered around the circular oak council table examining an illuminated codex of the cosmic World Tree, with the glowing emerald Yggdrasil visible through the gothic arched stone window under a crescent moon.
- **Files touched:**
  - `book/media/ch39-1792464395628-479ee707.jpg`
  - `book/media/ch40-1792464426731-0fa0f3a4.jpg`
  - `book/media/ch41-1792464477455-2d6ed7ce.jpg`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py --pages` (0 issues), `python scripts/check_all.py` (26/26 passed), visual inspection via multimodal tool.

### GPU screenshot determinism and Cocoa canvas coordinate normalization (B-1334, B-1331, 2026-10-31 UTC)

Trigger: Monograph synchronization (`/book-update`) following GPU paint frame stabilization (`B-1334`), Cocoa `CanvasSurface` coordinate space parity (`B-1331`), and doctoral review board defense (`docs/defense/phd-defense-examination-2026-10-31.md`):
- **Cocoa canvas coordinate space normalization (`B-1331`):** In Chapter 14 (`book/part-2-building-applications/ch-14-canvas-and-painting.md`), added platform note explaining AppKit `NSView` lower-left Cartesian coordinate inversion and Native GUI's seam normalization via `NativeGuiCanvasView` overriding `isFlipped -> YES` and drawing raster surfaces with `respectFlipped: YES`, guaranteeing top-left $(0, 0)$ origin across Win32, GTK4, and Cocoa without manual coordinate transforms in application code.
- **Deterministic GPU canvas frame stabilization (`B-1334`):** In Chapter 14 (`book/part-2-building-applications/ch-14-canvas-and-painting.md`) Section "The GPU boundary" and Chapter 25 (`book/part-4-quality/ch-25-screenshots-visual-qa.md`) Section "Cross-platform capture", documented `NATIVE_GUI_SCREENSHOT_MODE` frame stabilization in `gui_gpu_paint`, which freezes the rotating cube at a canonical orientation ($\theta = 0.7\text{ rad}$) and stops continuous swap-chain frame pumping to eliminate timing jitter and ensure reproducible DCT-based perceptual hash baselines across platforms.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):** Updated Chapter 14 to 7.5 pp and Chapter 25 to 13.8 pp (total monograph: 57 files, 152,195 words ≈ 507.3 pages).
- **Files touched:**
  - `book/part-2-building-applications/ch-14-canvas-and-painting.md`
  - `book/part-4-quality/ch-25-screenshots-visual-qa.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py --pages` (0 issues), `python scripts/check_book_samples.py` (198 samples passed), `python scripts/check_all.py` (26/26 passed), `git diff --check` (clean).

### Function-style file dialog event catalog synchronization (UiEvent::FileDialogResponse, 2026-10-25 UTC)

Trigger: Monograph synchronization (`/book-update`) following addition of function-style file dialogs (`Ui::show_file_dialog`):
- **Event catalog synchronization (`UiEvent::FileDialogResponse`):** In Appendix B (`book/appendices/ap-b-event-catalog.md`), added catalog body entry and summary table entry for `UiEvent::FileDialogResponse { token, paths }`, detailing asynchronous response delivery from function-style file dialogs with empty paths indicating user cancellation.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):** Updated Appendix B to 12.2 pp (total monograph: 57 files, 151,927 words ≈ 506.4 pages).
- **Files touched:**
  - `book/appendices/ap-b-event-catalog.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py --pages` (0 issues), `python scripts/check_book_samples.py` (198 samples passed), `python scripts/check_all.py` (26/26 passed).

### Win32 continuous split-pane divider tracking and multiline static label measurement (B-1318, B-1308, 2026-10-24 UTC)

Trigger: Monograph synchronization (`/book-update`) following Wave 94 Win32 backend parity and layout refinements:
- **Win32 continuous split-pane divider tracking (`UiEvent::SplitPaneMoved`, B-1318):** In Chapter 19 (`book/part-3-backends/ch-19-win32-backend.md`) Section "Auto-layout", Chapter 31 (`book/part-5-case-studies/ch-31-photo-gallery.md`), and Appendix B (`book/appendices/ap-b-event-catalog.md`), documented Win32 split-pane container layout extent calculation and `UiEvent::SplitPaneMoved { widget_id, position, extent }` emission on divider repositioning and container resizing, achieving complete cross-platform parity with GTK4 (`GtkPaned`), macOS Cocoa (`NSSplitView`), and Mock backends.
- **Win32 multiline static label measurement (`B-1308`):** In Chapter 19 (`book/part-3-backends/ch-19-win32-backend.md`), documented `SS_ENDELLIPSIS` omission when explicit newlines are present and independent line bounding box measurement, preventing single-line truncation of multiline static labels.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):** Updated Chapter 19 to 9.6 pp (total monograph: 57 files, 151,788 words ≈ 506.0 pages).
- **Files touched:**
  - `book/appendices/ap-b-event-catalog.md`
  - `book/part-3-backends/ch-19-win32-backend.md`
  - `book/part-5-case-studies/ch-31-photo-gallery.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py --pages` (0 issues), `python scripts/check_book_samples.py` (197 samples passed), `python scripts/check_all.py` (26/26 passed).

### macOS AppKit incremental row-delta parity, split-pane divider tracking, and Retina coordinate normalization (B-1305, B-1318, B-1314, B-1320, 2026-10-24 UTC)

Trigger: Monograph synchronization (`/book-update`) following macOS Cocoa backend parity enhancements and doctoral review board defense (`docs/defense/phd-defense-examination-2026-10-24e.md`):
- **Cocoa `Backend::apply_row_delta` implementation (B-1305):** In Chapter 21 (`book/part-3-backends/ch-21-cocoa-backend.md`), documented `NativeGuiTableBridge` support for incremental tabular row mutations (`DataGrid`, `DataList`, `ListView`), using localized index set splicing and `reloadDataForRowIndexes:columnIndexes:` or `insertRowsAtIndexes:withAnimation:` / `removeRowsAtIndexes:withAnimation:` to guarantee $O(k_{\text{delete}} + m)$ complexity without full table reconstruction.
- **Continuous split-pane divider tracking (`UiEvent::SplitPaneMoved`, B-1318):** In Chapter 21 Section 7.2 and Appendix B (`book/appendices/ap-b-event-catalog.md`), documented `NSSplitViewDelegate` `splitViewDidResizeSubviews:` implementing continuous divider tracking and `UiEvent::SplitPaneMoved { widget_id, position, extent }` emission on macOS Cocoa and Mock backends in addition to GTK4, with decoupled event queue staging preventing reentrant layout oscillations.
- **Retina 2x geometry blessings and baseline synchronization (B-1314, B-1320):** Documented high-DPI Retina coordinate normalization (logical points to 2x physical pixels) for window-scoped captures (`gui_calculator`, `gui_keyboard`, `gui_photo_gallery`), with 109/109 pHash fingerprints verified in `docs/screenshots/baselines/macos.json`.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):** Reconciled Chapter 21 page count to 21.3 pp (total monograph: 57 files, 151,724 words ≈ 505.7 pages).
- **Files touched:**
  - `book/part-3-backends/ch-21-cocoa-backend.md`
  - `book/appendices/ap-b-event-catalog.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/check_book.py --pages` (0 issues), `python scripts/check_all.py` (26/26 passed), `cargo test -p native-gui-cocoa` (62 passed), `cargo test --features cocoa` (172 passed), `python scripts/update_screenshot_gallery.py --verify` (valid).

### Photo gallery split-pane resizing and compact thumbnail rows (2026-10-24 UTC)

Trigger: gallery review of the Linux GTK4 capture found large vertical gaps
between thumbnail rows and a narrow, non-responsive inspector. Chapter 31 now
documents the draggable 72/28 gallery/inspector split, GTK4 `SplitPaneMoved`
events, the grid refit after dragging, and flexible tile widths. The tile rows
keep their height without stretching into the unused grid viewport.

- **Verification:** `cargo build --features gtk-backend --example gui_photo_gallery`;
  `scripts/capture_linux_screenshots.sh --example gui_photo_gallery --output-dir
  /tmp/native-gui-gallery-final --delay 3`; a synthetic pointer drag moved the
  divider from x=849 to x=760 and reflowed the grid from four columns to three;
  `python scripts/check_book.py`.

### Linux GTK4 incremental row-delta parity, canvas cross-axis container allocation, and compact widget gallery verification (B-1277, B-1273, B-1291, B-1294, 2026-10-24 UTC)

Trigger: Composite dev-cycle closeout (`/dev-cycle 10`, Iteration 1) and adversarial defense proceeding (`docs/defense/phd-defense-examination-2026-10-24.md`):
- **GTK4 `Backend::apply_row_delta` native implementation (B-1277):** In `crates/native-gui-gtk/src/lib.rs`, implemented `apply_row_delta` for `DataGrid`, `DataList`, and `ListView`, executing $O(|\Delta|)$ insertions, updates, removals, moves, and reorderings in-place on underlying `GtkListBox` rows and `SimpleDataGridModel` without full table recreation; verified with `tests::gtk_backend_apply_row_delta_contract` unit test under Xvfb.
- **GTK4 canvas container cross-axis allocation and white background fill (B-1273):** In `crates/native-gui-gtk/src/lib.rs`, included `WidgetKind::Canvas` and `WidgetKind::VulkanCanvas` in `box_child_fills_cross_axis` so canvas surfaces expand to fill container cross-axes, and filled the background in `paint_demo_cube` with solid white (`#FFFFFF`) to eliminate transparent window background gutters; re-captured `docs/screenshots/linux/widgets/gui_widget_vulkan_canvas.png` (960x640, 100% white client canvas).
- **Linux GTK4 widget gallery compact bounds verification (B-1291):** Verified that stored Linux GTK4 widget captures in `docs/screenshots/linux/widgets/` adhere to compact window-scoped dimensions (e.g. `gui_widget_combo_box: 360x140`, `gui_widget_alert_dialog: 420x200`) without degenerate unconstrained gutters; regenerated gallery and manifest.
- **Linux GTK4 declarative demo window geometry (B-1294):** Re-captured `docs/screenshots/linux/widgets/gui_declarative_demo.png` with full 600x300 window bounds, ensuring unclipped multi-line text and clean action pill rendering under Xvfb.
- **Verification:** `xvfb-run -a cargo test -p native-gui-gtk --lib gtk_backend_apply_row_delta_contract` (passed), `cargo test -p native-gui-examples` (171 passed), `python scripts/check_safety_comments.py --all` (clean across Cocoa, GTK, Win32), `python scripts/update_screenshot_gallery.py --verify` (valid), `bash scripts/verify_screenshot_manifest.sh` (35 features OK), `python scripts/check_book.py` (0 issues), `python scripts/check_backlog.py` (0 issues), `git diff --check` (clean).

### Security audit synchronization, skill catalog completeness, and outline ledger reconciliation (2026-10-23 UTC)

Trigger: Monograph maintenance pass (`/book-update`): sync with core security audit (`memories/repo/security-audit-2026-10-23.md`), resolve screenshot atlas generation drift, update skills catalog in Chapter 34, document 34-sample crate-backed compile gate in Appendix F, and reconcile all per-chapter page metrics in `OUTLINE.md`.

- **Screenshot atlas consistency (Appendix G, `book/appendices/ap-g-screenshot-atlas.md`):** Synchronized the atlas preamble with `scripts/update_book_screenshot_atlas.py`, resolving generation check drift so `update_book_screenshot_atlas.py --check` passes cleanly.
- **Security audit synchronization (Chapter 40, `book/part-4-quality/ch-40-security-considerations.md`):** Updated Chapter 40 and `book/meta/SOURCES.md` to reference the 2026-10-23 core hygiene and SAFETY audit (`memories/repo/security-audit-2026-10-23.md`), documenting 100% adjacent `// SAFETY:` coverage across all native backends and test harnesses, zero-network and zero-secret core boundaries, and pure-safe core architecture.
- **Skill inventory completeness (Chapter 34, `book/part-6-contributing-and-future/ch-34-working-in-the-repo.md`):** Added `security-audit-core` and `go-live` to Chapter 34's skills table and sources mapping, bringing the book's repository skill inventory into 100% parity with `.agents/skills/` and `.github/skills/`.
- **Rust sample compile gate evolution (Appendix F, `book/appendices/ap-f-book-maintenance.md`):** Updated the sample audit documentation to reflect the presence of 34 verified crate-backed standalone samples compiled by `scripts/check_book_samples.py` and its inclusion in `scripts/check_all.py` as an automated workspace hygiene gate.
- **Outline ledger reconciliation (`book/meta/OUTLINE.md`):** Updated all individual chapter table rows across Parts I through VI to reflect their exact measured page counts from `scripts/check_book.py --pages`, aligning chapter rows with section sums; refreshed the total ledger to 57 content files, 151,437 words ≈ 504.8 pages (Part IV: 79.6 pp, Part VI: 18.8 pp, Appendices: 63.2 pp).
- **Files touched:**
  - `book/appendices/ap-g-screenshot-atlas.md`
  - `book/appendices/ap-f-book-maintenance.md`
  - `book/part-4-quality/ch-40-security-considerations.md`
  - `book/part-6-contributing-and-future/ch-34-working-in-the-repo.md`
  - `book/meta/SOURCES.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
- **Verification:** `python scripts/update_book_screenshot_atlas.py --check` (current, exit 0); `python scripts/update_screenshot_gallery.py --verify` (passed); `python scripts/check_book.py` (0 issues); `python scripts/check_book.py --pages` (57 files, 151,437 words, 504.8 pp); `python scripts/check_book_samples.py --compile` (196 samples: 34 standalone crate-backed compiled cleanly, 162 fragments); `python scripts/check_all.py` (26/26 checks passed); `cargo check --examples` (clean); `cargo test --lib` (clean).

### Complete screenshot atlas and five-lane platform comparison (2026-10-23 UTC)

Trigger: gallery-review request to include every captured image in *The Native Contract* and compare platform differences.

- **Appendix G:** Added a catalog-driven five-column atlas for all 74 examples and all 36 action showcase states. Its linked thumbnails include all 403 captured PNGs: 365 primary-matrix captures and 38 action-state captures across Windows Win32, macOS Cocoa, Linux GTK4, Web WASM, and TUI Cell Grid; pending and unsupported cells remain explicit. `scripts/update_book_screenshot_atlas.py --check` detects catalog drift and verifies captured paths.
- **Chapter 25:** Documented how to compare the five rendering substrates and separate native control, font, chrome, and theme differences from layout glitches. Recorded the stale GTK `gui_widget_tabs` capture tracked by B-1291 and the Win32 `gui_spin_control` overlap as Windows-host-pending finding B-1304.
- **Scope and inventory:** Updated `book/meta/STYLE.md` to preserve focused desktop figures while making Appendix G exhaustive; refreshed the Win32 count to 73/74 in Chapters 22, 24, and 25; added Appendix G to the summary, source map, and outline.
- **Ledger:** 57 content files at 151,387 words (504.6 pages); Chapter 25 is 13.7 pages and Appendix G is 33.1 pages.
- **Verification:** `python scripts/update_screenshot_gallery.py --verify` passed; `python scripts/update_book_screenshot_atlas.py --check` reported current; `python scripts/check_book.py` reported 0 issues; `python scripts/check_book.py --pages` reported 57 files / 151,387 words / 504.6 pages; `bash scripts/verify_screenshot_manifest.sh` validated 35 features; `python scripts/check_backlog.py` reported 0 issues. Contact-sheet review swept all 365 primary captures and 38 action captures. A fresh Linux recapture could not run because `xdotool` is not installed; the stored GTK concern remains under B-1291.

### Win32 in-window menu client area theft compensation and event dispatch flex boundedness (B-1302, B-1303, 2026-10-23 UTC)

Trigger: Composite dev-cycle closeout (B-1302, B-1303) and adversarial defense proceeding (`docs/defense/phd-defense-examination-2026-10-23d.md`):
- **Win32 in-window menu frame inset compensation (B-1303):** In `crates/native-gui-win32/src/lib.rs`, hardened `attach_menu_to_window` to query `GetClientRect`, calculate non-client frame metrics via `AdjustWindowRectEx` with `has_menu = true`, and dynamically resize outer bounds via `SetWindowPos`, guaranteeing zero client area theft when menus attach to pre-sized windows. Re-applied post-attachment window sizing across `spreadsheet_app.rs`, `job_runner.rs`, `markdown_editor.rs`, `gui_calendar_planner.rs`, and `sqlite_explorer.rs`.
- **Declarative vertical flex boundedness in `gui_event_dispatch` (B-1302):** Sized window height from 280 to 340 in `apps/native-gui-examples/examples/gui_event_dispatch.rs`; added regression test `test_event_dispatch_action_row_layout` in `apps/native-gui-examples/tests/dialog_layout_regression.rs` asserting $\operatorname{Box}(\text{Button}).y_2 \le 340 - 18 = 322$.
- **Verification:** `cargo test -p native-gui-examples --test dialog_layout_regression` (23 passed), `cargo test -p native-gui-win32` (108 passed), `python scripts/check_safety_comments.py --all` (clean across Cocoa, GTK, and Win32), `python scripts/update_screenshot_gallery.py --verify` (valid), `python scripts/check_book.py` (0 issues), `python scripts/check_backlog.py` (0 issues), `git diff --check` (clean).

### Headless runner bounded execution and cross-target example isolation (B-1297, B-1298, 2026-10-23 UTC)

Trigger: Composite dev-cycle closeout (B-1297, B-1298) and adversarial defense (docs/defense/phd-defense-examination-2026-10-23c.md):
- **Bounded headless runner execution (B-1297):** In `scripts/run_windows_widget_examples.ps1`, enforced a mandatory 3000ms default autoclose budget fallback (`$env:NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS = '3000'` when null or empty) ensuring all 52 widget examples execute and terminate deterministically in unconfigured shells without blocking on `Wait-Process`.
- **Target-conditional compilation isolation:** Enforced `#[cfg(all(target_os = "windows", feature = "win32"))]` guards on Win32-specific example binaries (`apps/native-gui-examples/examples/test_window_size.rs`), ensuring off-Mac Darwin cross-compilation lanes (`cargo check --target aarch64-apple-darwin --examples --features cocoa`) remain completely clean.
- **Backlog and monograph typographical hygiene (B-1298):** Corrected Wave 75 lane scope truncations in `docs/backlog.md` and verified clean backlog hygiene.
- **Verification:** `powershell -File scripts/run_windows_widget_examples.ps1` (52/52 clean completions in pristine subshell), `cargo check --target aarch64-apple-darwin --examples --features cocoa` (clean, exit 0), `python scripts/check_book.py` (0 issues), `python scripts/check_backlog.py` (0 issues), `git diff --check` (clean).

### Enhance book with rich architectural and quantitative visualizations (2026-10-23 UTC)

Trigger: Visual enrichment and pedagogical upgrade across foundations and performance chapters.

- **Rust GUI Paradigm Spectrum (Chapter 2, `book/part-1-foundations/ch-02-rust-gui-landscape.md`):** Added Figure 2.1 (Mermaid flowchart) illustrating the four competing architectural paradigms in the Rust GUI ecosystem: Webview shells (Tauri, Electron), Immediate-mode GPU painters (egui), Retained custom scene graphs (iced, Slint), and genuine Native Control wrappers (Native GUI); renumbered Figure 2.1 to Figure 2.2 preserving strict monotonic figure sequence.
- **Native Control Bootstrap & Runloop Lifecycle (Chapter 3, `book/part-1-foundations/ch-03-hello-window.md`):** Added Figure 3.3 (Mermaid sequence diagram) detailing the full runtime lifecycle from `app::run` initialization through backend platform selection, widget instantiation, layout calculation, showing, native message pump dispatch, and graceful exit teardown.
- **Quantitative Benchmark Visualizations (`docs/visualizations/`):**
  - Created `docs/visualizations/process-memory-breakdown.svg`: High-resolution vector chart comparing single-process whole-process working set, private commit, and multi-process tree totals across Native GUI (16.34 MiB WS / 2.44 MiB private), Tauri, egui, iced, and Electron (105.12 MiB main / 315.36 MiB process tree floor).
  - Created `docs/visualizations/benchmark-budget-headroom.svg`: High-resolution vector chart visualizing PRD Section 8.3 CI budgets versus measured nanosecond execution on 10,000-node trees, demonstrating 1,078x to 40,984x headroom.
- **Ledger Updates (`book/meta/OUTLINE.md`, `book/meta/polish-log.md`):** Refreshed chapter page counts in `OUTLINE.md` (Chapter 2: 6.1 pp, Chapter 3: 7.1 pp; total book 140,886 words ≈ 469.6 pp).
- **Files touched:**
  - `docs/visualizations/process-memory-breakdown.svg`
  - `docs/visualizations/benchmark-budget-headroom.svg`
  - `book/part-1-foundations/ch-02-rust-gui-landscape.md`
  - `book/part-1-foundations/ch-03-hello-window.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages`, `xml.etree.ElementTree` SVG XML validation.

### Synchronize book with Wave 74 visual contract, formal bisimulation suites, and PDF build pipeline (2026-10-23 UTC)

Trigger: B-1278 (row-delta differential and property bisimulation test suite), B-1279 (benchmark runner multi-process tree resource attribution on Windows/Linux), B-1288 (macOS `gui_gpu_paint` directory path reconciliation), and publication PDF build pipeline (`scripts/build_book_pdf.py`).

- **Data Widgets & Keyed Row Deltas (Chapter 13, `book/part-2-building-applications/ch-13-data-widgets.md`):** Documented the formal differential and property bisimulation verification suite (`crates/native-gui-core/tests/row_delta_bisimulation.rs`) under B-1278, proving strict observational bisimulation between incremental delta splicing and full vector replacement across 10,000 pseudo-random mutations.
- **Test Matrix & Formal Invariants (Chapter 24, `book/part-4-quality/ch-24-test-matrix.md`):** Formalized Invariant 5 (Observational Bisimulation of Incremental Row Deltas), updated the L2 evidence ladder to include property bisimulation testing, and updated the formal invariants summary and sources.
- **Performance Benchmarks & Process Tree Accounting (Chapter 26, `book/part-4-quality/ch-26-performance.md`):** Added Section 4.1 detailing multi-process resource attribution under B-1279, documenting Windows Toolhelp32 snapshotting and Linux procfs/cgroups v2 child process tree aggregation in `scripts/benchmarks/runner/runner.py` with test fixtures in `crates/native-gui/tests/benchmarks/runner/test_runner.py`.
- **Canvas & GPU Painting Path Parity (Chapter 14, `book/part-2-building-applications/ch-14-canvas-and-painting.md`):** Reconciled Figure 14.3 macOS Metal screenshot link to `docs/screenshots/macos/demos/gui_gpu_paint.png` matching Windows and Linux substrate layouts (B-1288).
- **Book Maintenance & PDF Compilation (Appendix F, `book/appendices/ap-f-book-maintenance.md`):** Documented `scripts/build_book_pdf.py` in the moving parts table, added the "Publication PDF compilation" guide covering DevTools Protocol headless PDF generation, paged media CSS geometry, and break containment rules.
- **Source Ledger & Metric Updates (`book/meta/SOURCES.md`, `book/meta/OUTLINE.md`):** Updated chapter mappings for Chapters 13, 24, 26, and Appendix F; refreshed word and page metrics in `OUTLINE.md` (total book: 140,578 words ≈ 468.6 pages across 56 files).
- **Files touched:**
  - `book/part-2-building-applications/ch-13-data-widgets.md`
  - `book/part-2-building-applications/ch-14-canvas-and-painting.md`
  - `book/part-4-quality/ch-24-test-matrix.md`
  - `book/part-4-quality/ch-26-performance.md`
  - `book/appendices/ap-f-book-maintenance.md`
  - `book/meta/SOURCES.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages`, `python scripts/check_mojibake.py` (0 issues), `python scripts/check_all.py` (26/26 passed).

### Eliminate orphan heading and intra-heading slicing across book PDF layout (2026-10-22 UTC)

Trigger: User reported layout glitch showing sliced `## Bindings: zero-churn idle frames` orphan header immediately following Figure 7.2 comparison table at page boundary in generated book PDF.

- **Headings Fragmentation Protection (`scripts/build_book_pdf.py`):** Added comprehensive `break-inside: avoid;` and `page-break-inside: avoid;` to all headings (`h1`..`h6`) to prevent Chromium from slicing heading letterforms across page bottom boundaries.
- **Orphan Heading Prevention (`scripts/build_book_pdf.py`):** Added forward/backward break constraints (`h1 + *, h2 + *, h3 + *, h4 + *, h5 + *, h6 + * { break-before: avoid; break-after: avoid; }`) and set `orphans: 3; widows: 3;` on paragraphs, requiring sufficient vertical space for both heading and substantive section body before initiating a section on a page, forcing orphan headings to break cleanly to the top of the next page.
- **Caption & Table Break Containment (`book/theme/custom.css`, `scripts/build_book_pdf.py`):** Enforced `break-before: avoid;` on figure caption elements (`table + p`, `p > em:first-child`) and calibrated `table td img` max-height to 200px (down from 240px) to prevent multi-platform comparison tables from consuming disproportionate page height and forcing subsequent section starts into awkward margin slivers.
- **Browser Session Isolation (`scripts/build_book_pdf.py`):** Configured temporary isolated `--user-data-dir` during headless Chromium/Edge PDF export to avoid collisions with active browser processes.
- **Files touched:**
  - `scripts/build_book_pdf.py`
  - `book/theme/custom.css`
  - `book/meta/polish-log.md`

Verification: `python scripts/check_mojibake.py` (0 issues), `python scripts/build_book_pdf.py --keep-html`, pypdf inspection confirming Figure 7.2 terminates cleanly with its caption at Page 54, and `## Bindings: zero-churn idle frames` starts cleanly at the top of Page 55 without clipping or orphan fragmentation.

### Refactor Chapter 21 Cocoa widget presentation to section-aligned tables (B-1283, 2026-10-21 UTC)

Trigger: B-1283 (BOOK-014); eliminate structural presentation asymmetry in Chapter 21 (Cocoa backend) by decomposing the combined 3-column control table into individual section-aligned 1-column tables matching Chapters 19 (Win32) and 20 (GTK4).

- **Chapter 21 Cocoa (`book/part-3-backends/ch-21-cocoa-backend.md`):** Refactored Figure 21.2 from a lumped 3-column table (`NSBox Frame | NSTextField Input | NSPopUpButton Dropdown`) into three separate section-aligned 1-column tables (`| macOS · Cocoa |`) with dedicated figure captions:
  - Figure 21.2: GroupBox (`gui_widget_group_box.png`) at the end of Section 2 (AppKit Control Mapping), matching Chapter 20 Figure 20.2.
  - Figure 21.3: TextInput (`gui_widget_text_input.png`) at the end of Section 3 (Event-Bridge Architecture and Bridged Queue Staging), showing native focus ring and text entry event flow.
  - Figure 21.4: ComboBox (`gui_widget_combo_box.png`) at the end of Section 7 (Modern AppKit Convergence and Control Realization), illustrating native pop-up disclosure affordances.
  - Preserved monotonic figure sequence (Figure 21.1 through Figure 21.4) without skips or duplicates.
- **Book Ledger (`book/meta/OUTLINE.md`):** Updated Chapter 21 page metrics to 20.6 pp (6,173 words).
- **Files touched:**
  - `book/part-3-backends/ch-21-cocoa-backend.md`
  - `book/meta/OUTLINE.md`
  - `book/meta/polish-log.md`
  - `docs/backlog.md`

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages`, `python scripts/check_mojibake.py` (0 issues), `git diff --check` (clean).


### Refocus book visuals on native desktop GUI triad (2026-10-21 UTC)

Trigger: Focus book visuals on native desktop GUI (Win32, Cocoa, GTK4); eliminate all five-platform combined screenshot grids; scope WASM and TUI screenshots exclusively to a brief mention in Chapter 41.

- **Curated Desktop Focus (`book/meta/STYLE.md`):** Updated visual presentation standards to mandate 3-column container tables for the native desktop triad (Windows Win32, macOS Cocoa, Linux GTK4); prohibited combining all five platforms together in comparison figures so non-desktop placeholders never dilute the focus on native desktop capabilities.
- **Appendix A Visual Atlas (`book/appendices/ap-a-widget-quick-reference.md`):** Refactored all six category tables (Layout, Text and Choice, Input, Data, Feedback and Dialogs, Drawing) across 32 widget kinds from 6-column matrices to crisp 4-column tables (Kind, Win32, Cocoa, GTK4); updated introductory prose to direct readers to `docs/screenshot-gallery.md` for full 5-lane coverage including experimental Web and TUI captures.
- **Foundational Chapters:** Replaced 5-platform screenshot grids in Chapter 3 (Figures 3.1 and 3.2: `gui_widget_window` and `gui_widget_button`) and Chapter 5 (Figure 5.3: `gui_multi_widget`) with 3-column desktop triad figures.
- **Application Building Chapters:** Replaced 5-platform screenshot grids in Chapter 10 (Figures 10.1 and 10.3: `gui_menu_example` and `gui_widget_toolbar`) with 3-column desktop triad figures.
- **Backend Parity & Quality Chapters:** Replaced 5-platform screenshot grids in Chapter 22 (Figures 22.2 and 22.3: `gui_widget_button` and `gui_widget_slider`), Chapter 25 (Figure 25.2: `gui_controls_lab`), and Chapter 28 (Figures 28.2 and 28.3: `gui_access` and `gui_spin_control`) with 3-column desktop triad figures.
- **Non-Desktop Scoping (Chapter 41):** Refactored Figure 41.1 from a 5-platform combined grid into a dedicated 2-column showcase comparing Web WASM DOM and TUI character-cell grid rendering, providing visual evidence for their existence without grouping them with native desktop controls.
- **Ledger Metrics (`book/meta/OUTLINE.md`):** Updated page counts for Chapters 3, 5, 10, 22, 25, 28, 41, and Appendix A; total book ledger updated to 134,763 words ≈ 449.2 pages across 56 files.

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages`, `python scripts/check_mojibake.py` (0 issues).



### Formal bisimulation verification and benchmark process tree attribution (2026-10-18 UTC)

Trigger: Composite dev-cycle Iteration 1 closeout (B-1278, B-1279):
- **Formal bisimulation verification (`B-1278`):** Added comprehensive differential and property bisimulation test suite (`crates/native-gui-core/tests/row_delta_bisimulation.rs`) verifying that incremental row-delta calculus (`diff_row_ops` + `apply_row_ops`) is strictly identical in output, ordering, and state to full collection replacement across 10,000 pseudo-random mutations and edge cases.
- **Benchmark process tree attribution (`B-1279`):** Upgraded `scripts/benchmarks/runner/runner.py` with multi-process resource attribution for complex runtimes (Tauri, Chromium/WebKit helpers), implementing Windows Toolhelp32 child process tree traversal and portable monotonic clock fallbacks. Added `ProcessTreeAttributionTests` in `crates/native-gui/tests/benchmarks/runner/test_runner.py`.

Verification: `cargo test -p native-gui-core --test row_delta_bisimulation` (8 passed), `python -m unittest discover -s crates/native-gui/tests/benchmarks/runner` (30 passed), `python scripts/check_all.py` (26/26 passed).


### Resynchronize stale status claims to archived truth (B-1265 / BOOK-008, 2026-10-18 UTC)

Trigger: B-1265 (BOOK-008); per-chapter PhD review findings CH10-F1, CH12-F2/F5, CH16-F1, CH20-F1/F2, CH21-F1/F2/F3/F5/F6, CH28-F1, CH35-F1/F2/F3/F4; updating present-tense claims across Chapters 10, 12, 16, 20, 21, 28, and 35 to the archived and implemented truth.

- **Chapter 10 (Menus):** Replaced stale blanket refusal claim with per-lane status matrix for dynamic menus (Win32 native API modifications, GTK4 `gio::Menu` model manipulation, Cocoa `NSMenu`/`NSMenuItem` insertions and deletions, Mock test recordings, Web/TUI typed refusals; CH10-F1).
- **Chapter 12 (Themes):** Expanded theme honesty box with verified Win32/GTK4/Cocoa/Mock implementation primitives and `ThemeCapabilities::all()`; updated high-contrast detection to shipped `ui.system_high_contrast()` and `ThemeCapabilities::high_contrast_detection` across Win32, GTK, and Cocoa (CH12-F2, CH12-F5).
- **Chapter 16 (Persistence):** Rewrote stale "later work" claims for CSV editor and batch renamer in past tense: B-706 crash-resistant Save/Save As, B-707/B-708 large-file stress validation and data-integrity suites, B-739 portable guarded atomic rename, and B-714 batch renamer (CH16-F1).
- **Chapter 20 (GTK4):** Added `RichText` (`gtk::TextView` with buffer tags) and `MetalCanvas` refusal rows to GTK mapping table; recorded B-722 Calendar runtime verification and B-205 AT-SPI tree artifact as shipped; clarified ColorDialog/FontDialog closed design contracts (B-095/B-097) in prose and summary (CH20-F1, CH20-F2).
- **Chapter 21 (Cocoa):** Updated Objective-C class registration count to eleven runtime classes built with `ClassDecl` over `objc2::runtime::ClassBuilder`; mapped `RichText` natively to `NSTextView` with rich-text delegate and attributed formatting runs (B-798); clarified 73/74 captures (only `gui_widget_vulkan_canvas` unsupported; `gui_gpu_paint` captured via `MetalCanvas`); split DataGrid frozen panes into supported frozen rows and refused frozen columns; resolved canvas IME citation to untracked future work (CH21-F1, CH21-F2, CH21-F3, CH21-F5, CH21-F6).
- **Chapter 28 (Advanced Controls):** Clarified PropertyGrid PG-003..PG-005 rows (B-074..B-076): normative design contracts are closed and archived, while physical backend implementation is future work (CH28-F1).
- **Chapter 35 (Road Ahead):** Reconciled CAP-026 status in body and summary (capability discovery and policy APIs shipped; native placeholder/2D renderers planned); corrected Web mapping count to 30 semantic + 3 placeholders (`FontDialog`, `VulkanCanvas`, `MetalCanvas`); moved Web and TUI 74/74 visual captures to shipped tier; corrected Win32 wake constant to `WM_TASK_WAKE` (CH35-F1, CH35-F2, CH35-F3, CH35-F4).
- **Book Ledger:** Updated `book/meta/OUTLINE.md` page metrics: Chapter 21 at 20.4 pp and Chapter 35 at 8.5 pp; total book at 135,171 words ≈ 450.6 pages across 56 files.

Changes:
- `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`
- `book/part-2-building-applications/ch-12-themes-styling-artprov.md`
- `book/part-2-building-applications/ch-16-persistence-settings.md`
- `book/part-3-backends/ch-20-gtk-backend.md`
- `book/part-3-backends/ch-21-cocoa-backend.md`
- `book/part-4-quality/ch-28-advanced-controls.md`
- `book/part-6-contributing-and-future/ch-35-road-ahead.md`
- `book/meta/OUTLINE.md`
- `book/meta/polish-log.md`

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_mojibake.py` (0 issues), `python scripts/check_all.py` (26/26 passed).

### Four-pass graphics, visual parity, and theme aesthetic polish (2026-10-18 UTC)

Trigger: Comprehensive publication-grade visual and architectural graphics polish across *The Native Contract* (`book/`), executing 4 coordinated polish passes to elevate all figures, screenshots, architecture diagrams, charts, and styling to commercial publication quality.

- **Pass 1 — Five-Platform Visual Parity & Screenshot Containment:**
  - Upgraded 29 multi-platform comparison tables across 16 chapters (`ch-06`, `ch-07`, `ch-08`, `ch-09`, `ch-10`, `ch-11`, `ch-12`, `ch-13`, `ch-14`, `ch-15`, `ch-16`, `ch-28`, `ch-29`, `ch-30`, `ch-31`, `ch-32`) to full 5-platform visual parity (`Windows · Win32`, `macOS · Cocoa`, `Linux · GTK4`, `Web · WASM`, `TUI · Cell Grid`).
  - Added technology subcaptions, clickable links to full-size PNGs, and explicit platform references in captions.
  - Contained single-platform screenshots in platform cards with pill badges in `ch-19-win32-backend.md` (Figures 19.1, 19.3, 19.4), `ch-20-gtk-backend.md` (Figures 20.2, 20.3, 20.4), and `ch-21-cocoa-backend.md` (Figure 21.2 converted to a 3-column AppKit controls card).
  - Added Figure 41.1 (5-platform visual comparison for Web/TUI alongside desktop) to `ch-41-wasm-and-tui.md`.

- **Pass 2 — Mermaid Architecture Modernization & ASCII Conversion:**
  - Converted raw ASCII text diagrams into publication-grade Mermaid architectural diagrams:
    - `ch-12-themes-styling-artprov.md`: Converted ASCII box diagram (Figure 12.4) into a Mermaid `flowchart TD` showing the text shaping boundary across DirectWrite, Pango+HarfBuzz, and CoreText.
    - `ch-30-paint-app.md`: Removed redundant ASCII block and upgraded Mermaid diagram into Figure 30.2 (Paint Application Architecture).
    - `ch-08-state-lifecycle-layout.md`: Converted raw ASCII multi-monitor drag diagram into Figure 8.5 Mermaid `sequenceDiagram` (Multi-Monitor Drag & Dynamic Scale Transition Pipeline). Replaced vector vs raster ASCII tree with a structured comparison table.
    - `ch-10-menus-and-shortcuts.md`: Added Figure 10.2 Mermaid `flowchart TD` (The Accelerator Dispatch Contract) and renumbered toolbar to Figure 10.3.
    - `ch-31-photo-gallery.md`: Converted ASCII pipeline into Figure 31.2 Mermaid `flowchart TD` (Asynchronous Photo Gallery Pipeline).
    - `ch-28-advanced-controls.md`: Added Figure 28.1 Mermaid `flowchart TD` (Advanced Controls Architecture) and renumbered subsequent screenshot figures monotonically to Figures 28.2 and 28.3.
    - `ch-41-wasm-and-tui.md`: Added Figure 41.2 Mermaid `flowchart TD` (Beyond the desktop: WebAssembly DOM & terminal cell-grid pipeline).
  - Strictly maintained monotonic figure numbering `1..K` per chapter without gaps or duplicates.

- **Pass 3 — Quantitative Visualizations & Inspection Links:**
  - Audited SVGs in `docs/visualizations/` (`ci-test-levels.svg`, `layout-time.svg`, `release-executable-size.svg`, `startup-samples.svg`, `widget-graph-memory.svg`).
  - Updated Figure 33.1 in `ch-33-migrating-from-webviews.md` and Figure 1.1 in `ch-01-why-native.md` to include all backends.
  - Wrapped standalone figures in clickable full-resolution inspection links across `ch-01` (Figures 1.2, 1.3), `ch-02` (Figure 2.1), `ch-04` (Figure 4.3), `ch-05` (Figure 5.1), `ch-17` (Figure 17.2), `ch-24` (Figure 24.2), and `ch-26` (Figures 26.2, 26.3, 26.4, 26.5).

- **Pass 4 — Theme-Responsive CSS & High-DPI Aesthetics:**
  - Overhauled `book/theme/custom.css` with publication-grade responsive styling across all mdBook themes (`light`, `rust`, `coal`, `navy`, `ayu`):
    - Platform comparison tables use `table-layout: fixed`, rounded borders, subtle drop shadows, and hover lifts.
    - Text tables use `table-layout: auto` with left-aligned headers and padded cells to prevent column squashing.
    - Quantitative SVGs (`img[src*=".svg"]`) styled with theme-aware background cards, padding, borders, and centered display.
    - Mermaid diagrams (`.mermaid`, `pre.mermaid`) wrapped in theme-responsive cards with centered flex layout and drop shadows.
    - High-DPI platform cards (`.platform-card`) and color-coded platform pill badges (`.platform-pill.{win32,cocoa,gtk,wasm,tui}`).
    - Typography refinement for technology subcaptions and centered figure captions.
  - Re-measured book with `scripts/check_book.py --pages`: **135,043 words ≈ 450.1 pages** across 56 content files.
  - Updated `book/meta/OUTLINE.md` per-chapter page counts and section totals.

Changes:
- `book/theme/custom.css`
- `book/meta/OUTLINE.md`
- `book/meta/polish-log.md`
- 25 chapter files across `book/part-*/`

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages` (56 files, 135,043 words, 450.1 pp), `python scripts/check_all.py` (26/26 passed).

### Five-platform visual containment and table layout polish (2026-10-18 UTC)

Trigger: Visual containment and cross-platform labeling polish across *The Native Contract*; replacing unconstrained stacked images with visually contained 5-column comparison table containers and custom mdBook CSS.

- **Visual Comparison Containers:** Converted all 35 multi-platform comparison figures across 20 book chapters (`ch-03`, `ch-05`, `ch-06`, `ch-07`, `ch-08`, `ch-09`, `ch-10`, `ch-11`, `ch-12`, `ch-13`, `ch-14`, `ch-15`, `ch-16`, `ch-22`, `ch-25`, `ch-28`, `ch-29`, `ch-30`, `ch-31`, `ch-32`) from loose vertical image stacks into bordered 5-column table containers with explicit platform header badges (`Windows · Win32`, `macOS · Cocoa`, `Linux · GTK4`, `Web · WASM`, `TUI · Cell Grid`), clickable full-resolution thumbnail links, and technology subcaptions (`Win32 Native`, `Cocoa AppKit`, `GTK4 Adwaita`, `HTML5 DOM`, `Terminal Grid`).
- **Appendix A Visual Atlas:** Wrapped all 155 table screenshot cells with direct clickable links to the underlying captures, preventing layout blowout while enabling instant full-size inspection.
- **mdBook Theme & CSS:** Created `book/theme/custom.css` and registered `additional-css` in `book/book.toml`: styles comparison tables with rounded borders, subtle drop shadows, responsive image constraints (`max-width: 100%`, `max-height: 240px`), muted subcaption typography, and centered figure captions.
- **Book Ledger:** Re-measured `book/meta/OUTLINE.md` using `scripts/check_book.py --pages`: **134,645 words ≈ 448.8 pages** across 56 content files.

Changes:
- `book/book.toml`
- `book/theme/custom.css`
- `book/meta/OUTLINE.md`
- `book/appendices/ap-a-widget-quick-reference.md`
- 20 chapter files in `book/part-*/`

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_mojibake.py` (OK), `python scripts/check_corruption.py` (OK), `python scripts/check_skill_parity.py` (OK).

### Pass 102 — Crate-backed standalone sample expansion (2026-10-18 UTC)

Trigger: B-1271 (BOOK-014); expanding crate-backed standalone sample coverage across *The Native Contract* from 2 to 31 verified programs compiled via `check_book_samples.py --compile`.

- **Crate-Backed Standalone Listings:** Tagged 29 additional high-value, illustrative code listings across Chapters 1-41 with `<!-- sample: standalone crate=native-gui -->` (Chapters 3, 5, 6, 7, 8, 10, 12, 13, 18, 21, 24, 28, 30, 32, 37, 38, 39).
- **Compilation Invariance:** All 31 standalone listings compile cleanly with zero errors inside throwaway Cargo projects depending on `native-gui` and verify in 1.2s.
- **Windows Path Separator Support:** Enhanced `scripts/check_book_samples.py` regex `r"(?:src[/\\]bin[/\\])?(sample_\d+)\.rs:..."` to match short compiler diagnostics across Windows and Unix path conventions.

Verification: `python scripts/check_book_samples.py --compile` (31 standalone crate-backed programs verified with zero failures), `python scripts/check_all.py` (26/26 passed), `python scripts/check_book.py` (0 issues).

### Five-platform visual parity synchronization (2026-10-18 UTC)

Trigger: Web (WASM) and TUI backend visual evidence landing; resynchronizing all comparison figures, tables, and references across *The Native Contract* and reference documentation to 5-platform visual parity (Windows Win32, macOS Cocoa, Linux GTK4, Web WASM, and TUI Cell Grid).

- **STYLE.md:** Updated Section 4 to mandate five-platform visual parity across Windows (Win32), macOS (Cocoa), Linux (GTK4), Web (WASM), and TUI (Cell Grid), documenting GPU degradation handling for Web/TUI.
- **Chapter Visual Figures:** Replaced all 35 screenshot comparison blocks across 20 book chapters (`ch-03`, `ch-05`, `ch-06`, `ch-07`, `ch-08`, `ch-09`, `ch-10`, `ch-11`, `ch-12`, `ch-13`, `ch-14`, `ch-15`, `ch-16`, `ch-22`, `ch-25`, `ch-28`, `ch-29`, `ch-30`, `ch-31`, `ch-32`) to feature all five platform lanes with verified relative paths (`docs/screenshots/{windows,macos,linux,web,tui}/`), strictly preserving monotonic figure numbering.
- **Appendix A (Visual Atlas):** Converted all 6 visual category tables (`Layout`, `Text and choice`, `Input`, `Data`, `Feedback and dialogs`, `Drawing`) to 5-column layout with Web (WASM) and TUI (Cell Grid) links alongside Windows, macOS, and Linux.
- **Widget Reference (`docs/reference/widget-reference.md`):** Updated callout banner, intro text, button preview, and all 28 widget preview tables to 5-column layout (`| Windows · Win32 | Linux · GTK4 | macOS · Cocoa | Web · WASM | TUI · Cell Grid |`) with `width="180"` previews.
- **Testing Matrix & PRD:** Updated `docs/README.md`, `docs/quality/testing-matrix.md`, and `docs/prds/prd-book-screenshot-integration.md` to reference all five lanes (desktop, web, and terminal) in visual regression and screenshot gallery contexts.
- **Book Ledger:** Updated `book/meta/OUTLINE.md` page and word count tracking to 133,250 words / 444.2 pp.

Changes:
- `book/meta/STYLE.md`
- `book/meta/OUTLINE.md`
- `book/appendices/ap-a-widget-quick-reference.md`
- `book/part-1-foundations/ch-03-hello-window.md`
- `book/part-1-foundations/ch-05-widget-model.md`
- `book/part-2-building-applications/ch-06-notepad-walkthrough.md`
- `book/part-2-building-applications/ch-07-app-bootstrap-and-routing.md`
- `book/part-2-building-applications/ch-08-state-lifecycle-layout.md`
- `book/part-2-building-applications/ch-09-events-and-input.md`
- `book/part-2-building-applications/ch-10-menus-and-shortcuts.md`
- `book/part-2-building-applications/ch-11-dialogs-and-modals.md`
- `book/part-2-building-applications/ch-12-themes-styling-artprov.md`
- `book/part-2-building-applications/ch-13-data-widgets.md`
- `book/part-2-building-applications/ch-14-canvas-and-painting.md`
- `book/part-2-building-applications/ch-15-background-work.md`
- `book/part-2-building-applications/ch-16-persistence-settings.md`
- `book/part-3-backends/ch-22-parity-and-capabilities.md`
- `book/part-4-quality/ch-25-screenshots-visual-qa.md`
- `book/part-4-quality/ch-28-advanced-controls.md`
- `book/part-5-case-studies/ch-29-file-manager.md`
- `book/part-5-case-studies/ch-30-paint-app.md`
- `book/part-5-case-studies/ch-31-photo-gallery.md`
- `book/part-5-case-studies/ch-32-wysiwyg-builder.md`
- `docs/reference/widget-reference.md`
- `docs/README.md`
- `docs/quality/testing-matrix.md`
- `docs/prds/prd-book-screenshot-integration.md`

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book_samples.py --compile` (passed), `python scripts/check_mojibake.py` (OK), `python scripts/check_corruption.py` (OK), `python scripts/check_skill_parity.py` (OK), `python scripts/check_claims.py` (OK), `python scripts/check_backlog.py` (OK).

### PhD dissertation defense book remediation (2026-10-18 UTC)

Trigger: B-1258, B-1267, B-1268, B-1269 (findings from doctoral dissertation defense 2026-10-17 / 2026-10-18b).

- **Chapter 12 (Themes, Styling, Stock Art):** Reconciled `ThemeCapabilities` to three fields (`system_detection`, `change_events`, `high_contrast_detection`) reflecting shipped Win32/GTK4/Cocoa high-contrast (B-832) and native theming (B-230); documented transactional setter invariant (BUG-007); corrected `art.native_stock_icons` -> `art.native_icons` (`ArtCapabilities`) and `FontDescriptor.size_pt`; updated worked i18n snippet to executable sample tagged `<!-- sample: standalone crate=native-gui -->`.
- **Chapter 17 (Backend Contract):** Reconciled method count to 152 items (150 declared methods, 1 inherited `TextMeasurer` method, 1 associated `type NativeHandle`); updated `set_data_grid_rows` to `rows: Arc<Vec<Vec<String>>>` with ownership/cloning rationale and BUG-004 setter acceptance invariant; updated `add_submenu` to include `slot_id: MenuItemId` with stable ordering explanation.
- **Chapter 23 (Porting a Widget End to End):** Added Cocoa porting step (Step 7) detailing `NSOutlineView`, `set_tree_model`, and AppKit hierarchy mapping; eliminated "no `mock_*` binary" contradiction and documented the 35/35 `gui_widget_*` and `mock_widget_*` twin pairs enforced by `scripts/check_example_coverage.py`; reconciled workflow to 11 steps and 11 artifacts across Mermaid diagram, headings, and summary; clarified that the canary test iterates `ALL_KINDS` while compile-time completeness is enforced by exhaustive pattern matches (`AccessibleRole::for_kind`); cited `CONTRIBUTING.md:164` and `AGENTS.md` for doc-first roadmap rule; updated `add-widget` skills.
- **Chapter 29 (File Manager):** Reconciled user stories to fifteen (`GH-020`..`GH-034`) and twin scenarios to 21 with updated quoted output (`mock_file_manager PASS — 21 scenarios, 10 widgets, 3 visible entries, status: 3 items (4.2 KB)`); updated core unit test count to 29; reframed user stories and twin scenarios as a structured traceability matrix.
- **Chapter 30 (Paint App):** Rewrote Section 2 around the raster buffer preview path (`apply_surface`) used by `gui_drawing_board.rs`, noting that `CanvasScene` is a retained vector capability used by the WYSIWYG builder; replaced listings with real `begin_stroke`, `stroke_active`, `stroke_to`, `end_stroke`, and `apply_surface` calls; replaced Listing 30.2 with a compilable standalone test using `PaintDocument`, `PaintTool`, `Rgba`, marked with `<!-- sample: standalone crate=native-gui prelude=apps/native-gui-examples/examples/common/drawing_board_core.rs -->`; reframed Decision 4 (1:1 coordinate mapping) and Decision 5 (`PaintTool`); corrected war stories (B-457 Win32 fallback-cube repaint bug, removed unverified B-625, documented B-001/B-008 rename and B-558 scaled layout test run); reconciled scenario counts to 22.
- **Chapter 31 (Photo Gallery):** Updated architecture to reflect FIFO worker pool (`ThumbnailPool`), disk caching, and `ui.set_image_source`; documented cooperative folder generation tokens for dropping stale thumbnail decodes; clarified single-selection v1 (`Option<PhotoId>`) with deferred multi-selection batching; corrected `set_rows` -> `set_rows_keyed`; reconciled headless twin scenarios to 16 and removed unimplemented 2,000-item fixture and priority queue claims.
- **Harness & Scripts:** Extended `scripts/check_book_samples.py` with `PRELUDE_DEPENDENCIES` for `drawing_board_core.rs` (enabling `image` codecs); verified standalone crate-backed sample compilation.

Changes:
- `book/part-2-building-applications/ch-12-themes-styling-artprov.md`
- `book/part-3-backends/ch-17-backend-contract.md`
- `book/part-3-backends/ch-23-porting-a-widget.md`
- `book/part-5-case-studies/ch-29-file-manager.md`
- `book/part-5-case-studies/ch-30-paint-app.md`
- `book/part-5-case-studies/ch-31-photo-gallery.md`
- `.agents/skills/add-widget/SKILL.md` and `.github/skills/add-widget/SKILL.md`
- `scripts/check_book_samples.py`
- `book/meta/OUTLINE.md`: Re-measured with `python scripts/check_book.py --pages`: 130,896 words / 436.3 pp.

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book_samples.py --compile` (2/2 passing), `python scripts/check_skill_parity.py` (0 issues), `python scripts/check_agent_customization.py` (0 issues), `python scripts/check_mojibake.py` (OK), `cargo test -p native-gui-core --lib` (437 passed).

### Widget-family projection formalization (2026-10-18 UTC)

Trigger: B-1229, adding the formal definition of the eight `widgets-*` features
and the closed-world soundness argument for the feature-gated `WidgetKind`
projection.

- Chapter 4 now defines $W$ (the 33 `WidgetKind` variants), the eight family
  member sets $W_f$, the always-on core $W_0$, and
  $\pi_F(W) = W_0 \cup \bigcup_{f \in F} W_f$.
- The soundness argument covers constructor closure, backend coverage,
  property-table closure, and `#[non_exhaustive]` semver safety. It records the
  current implementation boundary: only `widgets-media` gates `Image`; the
  remaining seven families are defined but not yet populated (B-1023), and
  GTK4/Win32/Web answer `GuiError::UnsupportedWidget` for a kind outside a
  backend's arm set while Cocoa/Mock/TUI do not yet.
- No binary-size number is claimed; `tools/size-probe` is named as the
  measurement instrument and B-1023 as the row that records the result.

Changes:
- `book/part-1-foundations/ch-04-architecture.md`: Added the projection
  definitions, family table, four-part soundness argument, summary bullet, and
  sources.
- `book/appendices/ap-c-feature-platform-matrix.md`: Expanded the `widgets-*`
  row with the member sets, implementation status, and semver note.
- `book/meta/SOURCES.md`: Added the Chapter 4/Appendix C source rows for the
  feature table, `WidgetKind`/`ALL_KINDS`, backend refusal arms, and
  `tools/size-probe`.
- `book/meta/OUTLINE.md`: Re-measured with `python scripts/check_book.py
  --pages`: 129,501 words / 431.7 pp; Chapter 4 10.4 pp, Part I 41.9 pp,
  appendices 27.2 pp.

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py
--pages` (56 files, 129,501 words, 431.7 pp), `python scripts/check_mojibake.py` (OK,
328 files), `python scripts/check_all.py` (25/25 checks passed), `git diff --check`
(clean).

### Web and TUI capture evidence resynchronization (2026-10-18 UTC)

Trigger: B-1228, closing the gap between the provisional Web/TUI prose and the
committed 74/74 capture sets.

- Web: 74/74 gallery captures (36 widget-category entries, 20 demos, 18
  applications) at the fixed 1280 x 800 viewport; `docs/screenshots/baselines/web.json`
  compares all frames at a 6-bit pHash tolerance.
- TUI: 74/74 captures (36 + 20 + 18) at 640 x 384 through
  `crates/native-gui-tui/src/bin/tui_capture.rs` and
  `scripts/capture_tui_screenshots.sh`; the runner mounts `native-gui-showcase`
  builders in-process or spawns the real example and validates the settled cell-grid
  PNG; `docs/screenshots/baselines/tui.json` uses a zero-bit threshold.
- B-1181 is closed. GPU, tray, and OS-dialog cells remain labeled degradation frames
  under `docs/design/tui-and-wasm-screenshot-contract.md`; capture coverage is not
  parity evidence.
- `native-gui-showcase` is the shared builder crate for the 18 application, 20 demo,
  and 36 widget gallery scenes used by the Web and TUI lanes (B-1212, B-1223…B-1226).

Changes:
- `book/part-3-backends/ch-41-wasm-and-tui.md`: Replaced the partial/in-development
  capture claims with the committed 74/74 Web and TUI evidence; documented the
  `tui_capture` runner, `native-gui-showcase`, visual-regression thresholds, the
  B-1181 close, and the degradation-frame caveat; updated the setter paragraph,
  summary, Try-it exercise, and sources.
- `book/front/01-preface.md`: Part III now describes the terminal lane's committed
  74-frame capture set.
- `book/appendices/ap-c-feature-platform-matrix.md`: Web and TUI lane rows now record
  the capture counts, viewports, baselines, runner/script, and degradation caveat.
- `book/meta/SOURCES.md`: Added the showcase crate, `tui_capture`, TUI capture script,
  visual-regression script, manifest, and Web/TUI baselines to the Chapter 41 and
  Appendix C source maps.
- `book/meta/OUTLINE.md`: Re-measured with `python scripts/check_book.py --pages`:
  128,638 words / 428.8 pp; Chapter 41 12.3 pp, Part III 93.5 pp, appendices 26.9 pp.

Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py
--pages` (56 files, 128,638 words, 428.8 pp), `python scripts/check_mojibake.py` (OK,
328 files), `python scripts/check_all.py` (25/25 checks passed), `git diff --check`
(clean).

### Widget families, AppHost seam, DOM catalog parity, and trait inventory synchronization (2026-10-18 UTC)

Trigger: `book-update` synchronization across `crates/`, `examples/`, and canonical `docs/` covering:
- B-1023: feature-gated widget families (`widgets-text`, `widgets-choice`, `widgets-range`, `widgets-data`, `widgets-media`, `widgets-canvas`, `widgets-chrome`, `widgets-pickers`) and `default = ["full"]`.
- B-1207 / HOST-001: the `AppHost` application-service seam (`crates/native-gui-host`, `crates/native-gui-web/src/host.rs`, opt-in `host` feature, `run_web_with_host`, standalone vs full-stack BFF/MCP deployments).
- B-1185: Web backend DOM mappings completed for all 33 `WidgetKind` variants (30 authentic HTML controls/structures, 3 labeled capability placeholders: `FontDialog`, `VulkanCanvas`, `MetalCanvas`, and labeled DOM notes in a fixed viewport stack for system tray requests via `ng-tray-placeholder-stack`).
- Backend method inventory update: verified exact count of 150 declared methods + 1 associated type (`NativeHandle`) + 1 supertrait method (`TextMeasure::measure_text`) = 152 trait items across 17 subsystems.
- Cocoa wake hook reference: documented `CFRunLoopWakeUp` (B-666) in Chapter 15 alongside Win32 and GTK event-loop integration.

Changes:
- `book/part-1-foundations/ch-05-widget-model.md`: Updated `WidgetKind` count to 33, added `RichText` (Text) and `MetalCanvas` (Media & drawing) to the table, and explained the 8 widget-family features (`widgets-*`, B-1023) for fine-grained dependency footprint management.
- `book/part-2-building-applications/ch-15-background-work.md`: Updated honesty callout to document Cocoa's native event loop wake mechanism (`CFRunLoopWakeUp`, B-666) and linked background services to the `AppHost` application-service seam.
- `book/part-2-building-applications/ch-36-packaging-and-shipping.md`: Added binary footprint slicing guidance using `default-features = false` and selecting individual `widgets-*` families.
- `book/part-3-backends/ch-17-backend-contract.md`: Corrected trait inventory from 144 to 150 declared methods across 17 subsystems (152 total items including associated type and supertrait method). Preserved the existing platform note on `HOST-001`.
- `book/part-3-backends/ch-22-parity-and-capabilities.md`: Fixed DOM mapping description to distinguish the 30 genuine controls from the 3 labeled capability placeholders (`FontDialog`, `VulkanCanvas`, `MetalCanvas`), and documented tray icon requests yielding labeled DOM notes in `ng-tray-placeholder-stack`.
- `book/part-3-backends/ch-41-wasm-and-tui.md`: Updated introductory bullets; corrected DOM mapping table (FontDialog and GPU canvases as labeled placeholders with `—` events; Toolbar events); updated GPU canvas paragraph; added comprehensive `## Application host services: Standalone versus Full-Stack (HOST-001)` section detailing client-side versus server-hosted BFF/MCP architectures and `run_web_with_host`; updated summary bullets and source citations.
- `book/appendices/ap-a-widget-quick-reference.md`: Added footnote `‡` on `Image` for the `widgets-media` feature gate under `default-features = false`.
- `book/appendices/ap-c-feature-platform-matrix.md`: Added `web`/`web-backend` and `host` feature rows; updated Web platform lane description for 30/3 split and `AppHost`; added `HOST-001` capability family row.
- `book/meta/SOURCES.md`: Updated source mappings for Chapter 41, Chapter 17, and Appendix C to reference `crates/native-gui-host`, `crates/native-gui-web/src/host.rs`, `web/host.js`, and `HOST-001`.
- `book/meta/OUTLINE.md`: Re-measured page ledger with `python scripts/check_book.py --pages`: 56 content files, 128,177 words, 427.3 pp (+736 words / +2.5 pp); updated individual chapter and section totals.
- Verified via `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --self-test` (passed), and `cargo test -p native-gui-core backend_inventory`.

### WebAssembly and terminal-lane coverage (2026-10-18 UTC)

Trigger: user request to update the book for **WASM and TUI**, following the
WebAssembly/HTML5 DOM substrate (`B-1166`…`B-1171`, `B-1180`) and the open TUI/WASM
full-catalog capture epic (`B-1181`…`B-1200`).

- Added `book/part-3-backends/ch-41-wasm-and-tui.md`: the browser as a native platform
  (semantic HTML5 mapping for all 33 `WidgetKind` variants, with the two GPU kinds as
  labeled placeholders and several setters still typed refusals), the cooperative `run_web` loop and why `wait_event`/`run_until_closed` do
  not apply, DOM text measurement and CSS geometry, dialogs and 2D canvas, the evidence
  tier (host contract suite, wasm32 L0 gate, 18/74 gallery lane), and the terminal lane
  as **in development** (`crates/native-gui-tui` first cut with `snapshot_rgba`, the
  landed `B-1182` capture contract, the `B-1191` fifth gallery lane, the `B-1184` full-catalog mapping, and the open
  `B-1188` runner / `B-1190` capture rows).
- Corrected the Web section in `book/part-3-backends/ch-22-parity-and-capabilities.md`:
  replaced "all controls / zero-reflow / bisimulation" claims with the implemented
  33-kind creation surface, the remaining setter refusals, the unrendered menu model, the `/local-storage`
  `data_dir()` caveat, and the actual evidence tier.
- Added the non-desktop evidence lanes and the TUI gap to
  `book/part-4-quality/ch-24-test-matrix.md`, and the Web/TUI capture lanes to
  `book/part-4-quality/ch-25-screenshots-visual-qa.md`.
- Updated `book/part-1-foundations/ch-04-architecture.md`,
  `book/part-3-backends/ch-17-backend-contract.md`, and
  `book/part-6-contributing-and-future/ch-35-road-ahead.md` for the five implemented
  lanes plus the in-development terminal lane; corrected the Road Ahead's shipped Web claim.
- Updated `book/appendices/ap-c-feature-platform-matrix.md` (widget-family features,
  Web status, TUI row), `book/appendices/ap-e-further-reading.md` (wasm-bindgen/web-sys
  and Web commands), `book/SUMMARY.md`, `book/part-3-backends/00-part-intro.md`,
  `book/front/01-preface.md`, `book/front/02-reading-paths.md`, `book/meta/STYLE.md`
  (Web/TUI terminology), `book/meta/SOURCES.md` (new Chapter 41 row and related
  source rows), `book/meta/OUTLINE.md`, `book/README.md`, `CHANGELOG.md`, and
  `docs/quality/claim-evidence-ledger.md` (new CL-040/CL-041 rows for the Web and TUI
  claims).
- Re-measured with `python scripts/check_book.py --pages`: 56 files, 127,300 words,
  **424.3 pp** (+3,793 words / +12.6 pp); Chapter 41 measures 9.6 pp.
- Verified `python scripts/check_book.py --pages` (0 issues), `cargo test -p
  native-gui-web` (15 passed), `cargo check --target wasm32-unknown-unknown -p
  native-gui-web --tests --example web_demo` (clean), `cargo check --target
  wasm32-unknown-unknown -p native-gui --features native-gui-web` (clean), and
  `cargo test -p native-gui-tui` (9 passed).

### WebAssembly / HTML5 DOM monograph synchronization (2026-10-17 UTC)

- Synchronized *The Native Contract* monograph with the WebAssembly / HTML5 DOM backend (`crates/native-gui-web`, Epic `B-1166`..`B-1171`):
  - `book/part-1-foundations/ch-04-architecture.md`:
    - Updated Figure 4.1 layered architecture diagram to include `WebBackend` (`crates/native-gui-web`) targeting `wasm32-unknown-unknown` and `DOM` native HTML5 toolkits.
    - Updated shared model module mapping and compile-time configuration to document `crates/native-gui-web`, `wasm-bindgen`/`web-sys` dependencies, five backend implementations in the chapter summary, and added `crates/native-gui-web/src/lib.rs` to sources.
  - `book/part-3-backends/ch-17-backend-contract.md`:
    - Updated Figure 17.1 boundary diagram to route `SEAM --> WEB[Web backend]` and `WEB --> DOMAPI[HTML5 DOM elements]`.
    - Added dedicated platform note contrasting synchronous blocking OS message pumps (`wait_event`) on Win32/GTK4/Cocoa with the Web backend's cooperative non-blocking event pump (`run_web`) driven by `requestAnimationFrame`.
    - Added `crates/native-gui-web/src/lib.rs` to sources.
  - `book/part-3-backends/ch-22-parity-and-capabilities.md`:
    - Added "The Web substrate: HTML5 DOM as native controls" subsection covering semantic HTML element mapping, zero-reflow layout via `CssGeometry`, non-blocking cooperative interaction, and headless contract verification (`tests/web_dom_contracts.rs`).
    - Added `crates/native-gui-web/src/lib.rs` and `tests/web_dom_contracts.rs` to sources.
  - `book/appendices/ap-c-feature-platform-matrix.md`:
    - Added Web platform lane row (`wasm32-unknown-unknown`, contract test suite, cooperative rAF pump) to `## Platform lanes` and updated compilation rules and sources.
  - `book/part-6-contributing-and-future/ch-35-road-ahead.md`:
    - Documented WebAssembly and HTML5 DOM substrate in "Shipped and evidenced", added interactive zero-install web showcase demo to "Planned, not built", and added `B-1166`..`B-1171` to tracker rows.
  - `book/meta/SOURCES.md`:
    - Updated primary source mappings for Chapters 4, 17, 22, and Appendix C to include `crates/native-gui-web/src/lib.rs` and `tests/web_dom_contracts.rs`.
  - `book/meta/OUTLINE.md`:
    - Re-measured book metrics via `scripts/check_book.py --pages`: 55 files, 123,507 words, 411.7 pp (+565 words / +1.9 pp).
    - Updated chapter rows (Ch 4 -> 7.8 pp, Ch 17 -> 12.3 pp, Ch 22 -> 6.8 pp, Ch 35 -> 8.2 pp, Appendix C -> 3.1 pp) and section summary totals (Part III -> 79.6 pp, Part VI -> 17.6 pp, Appendices -> 25.6 pp, Total -> 411.7 pp).
- Verified via `scripts/check_book.py --pages` (55 files, 0 issues), `scripts/check_all.py` (25/25 checks passed), `cargo test`, and `cargo check --target wasm32-unknown-unknown -p native-gui-web`.

### WebAssembly / HTML5 DOM backend substrate (2026-10-16 UTC)

- Integrated WebAssembly and HTML5 DOM backend substrate (`crates/native-gui-web`, `B-1166`..`B-1171`):
  - Created `crates/native-gui-web` crate scaffold with `wasm-bindgen` and `web-sys` dependencies for `wasm32-unknown-unknown` compilation, providing `WebBackend` implementing `Backend` and `TextMeasure` (`B-1167`).
  - Mapped semantic HTML5 controls for basic widgets (`Button`, `Label`, `TextInput`, `TextArea`, `Checkbox`, `RadioButton`, `Slider`, `ProgressBar`) with DOM event listener forwarding to `UiEvent` and non-blocking `requestAnimationFrame` event pump (`B-1168`).
  - Implemented CSS geometry layout application, `TextMeasure` measurement fallback and DOM calculation, and window resize listener forwarding `UiEvent::WindowResized` (`B-1169`).
  - Mapped composite controls (`GroupBox`, `ComboBox`, `Tabs`, `SplitPane`, `ListView`, `LinkLabel`, `Separator`), HTML5 dialogs (`<dialog>`, `<input type="file">`, `<input type="color">`), and HTML5 2D Canvas context rendering (`B-1170`).
  - Delivered headless browser CI integration test harness (`tests/web_dom_contracts.rs`), web demo harness (`crates/native-gui-web/web/index.html` & `examples/web_demo.rs`), and verification runner `scripts/test_web_backend.sh` (`B-1171`).
- Verified via `scripts/check_book.py --pages` (55 files, 0 issues), `scripts/check_all.py` (25/25 checks passed), `cargo test` (200 passed, 0 failed), and `cargo check --target wasm32-unknown-unknown -p native-gui-web` (clean).

### Commercial publication and proprietary licensing cutover (2026-10-16 UTC)

- Transitioned *The Native Contract* monograph from MIT license to a proprietary commercial publication:
  - Updated `book/front/00-title.md` and `book/README.md` with explicit copyright reservation (Copyright © 2026 Chris Liebert, All Rights Reserved), declaring the book as a commercial product sold separately and not open source or MIT-licensed.
  - Formally demarcated the licensing boundary: the accompanying Native GUI codebase, crates, tools, and examples remain open source under the MIT License, while the book is proprietary and commercial.
  - Updated root `LICENSE` with an explicit exclusion note for the `book/` directory.
  - Updated `.agents/skills/book-update/SKILL.md` and `.github/skills/book-update/SKILL.md` (and verified skill parity) to reflect that the book is a proprietary commercial publication.
  - Updated `book/meta/STYLE.md` and `book/appendices/ap-f-book-maintenance.md` to document the proprietary licensing boundary and authoring rules.
  - Re-measured book metrics via `scripts/check_book.py --pages`: 55 files, 122,942 words, 409.8 pp (+59 words / +0.2 pp).
  - Updated `book/meta/OUTLINE.md` front-matter row (`front/00-title.md` -> 0.8 pp, Front matter -> 7.9 pp, total -> 409.8 pp).
- Verified via `scripts/check_book.py --pages` (0 issues), `scripts/check_skill_parity.py` (0 issues), and `scripts/check_all.py` (25/25 checks passed).

### Substrate integration, AT-SPI accessibility check, and Rust 1.92 toolchain elevation (2026-10-16 UTC)

- Integrated PR #2 (`fix/ci-quick-wins`) and follow-on FFI safety comment adjacency alignment across the workspace:
  - Documented GTK backend headless AT-SPI context presence checks (`8ca6cdc0`), suppressing accessibility announcements in headless CI when the AT-SPI bus launcher is absent without causing synchronous D-Bus timeout hangs.
  - Enforced strict adjacent `// SAFETY:` comment positioning in `crates/native-gui-win32/src/tray.rs:1000` (`3d7616ef`), ensuring idempotence under `cargo fmt --check` and compliance with `check_safety_comments.py`.
  - Upgraded workspace `rust-version` to 1.92, resolved GTK backend Clippy lints, and aligned `mock_file_manager` and `mock_drawing_board` assertions.
- Re-captured fresh Linux screenshot assets for all 33 widgets and 18 applications under headless Xvfb, regenerated manifest and visual gallery, and verified visual regression (256/256 captures passing across Linux, Windows, macOS).
- Verified via `python scripts/check_book.py --pages` (55 files, 122,883 words, 409.6 pp, 0 issues), `python scripts/check_all.py` (25/25 checks passed), and `cargo test` (200 passed, 0 failed).

### Example binary name resynchronization and walkthrough executable contracts (2026-10-15 UTC)

- Resynchronized all book chapters and metadata referencing example binaries following the example naming refactor (`B-1163`):
  - Updated `gui_notepad` -> `gui_text_editor`, `mock_notepad` -> `mock_text_editor`, and `notepad_core` -> `text_editor_core` across Chapters 5, 6, 10, 18, 24, 25, 34, 36, 37, 38, and `book/meta/SOURCES.md`.
  - Updated `gui_paint` -> `gui_drawing_board`, `mock_paint` -> `mock_drawing_board`, `paint_core` -> `drawing_board_core`, and `paint_shell_core` -> `drawing_board_shell_core` across Chapters 14, 18, 21, 24, 30, and `book/meta/SOURCES.md`.
  - Updated `markpad` -> `markdown_editor` across Chapter 11 and `book/meta/SOURCES.md`.
  - Updated canvas surface evidence artifact names in Chapter 24 (`gui_drawing_board_surface.png`, `gui_drawing_board_surface_post_click.png`).
- Verified via `scripts/check_book.py --pages` (55 files, 122,883 words, 409.6 pp, 0 issues), `python scripts/check_all.py` (25/25 checks passed), and confirmed zero obsolete example names remain across all 55 book files.

### GTK4 security hardening, CSS provider lifecycle, and clipboard isolation (2026-10-15 UTC)

- Synchronized Chapters 20 and 40 with GTK backend security and lifecycle remediations (`B-961`..`B-964`):
  - `book/part-3-backends/ch-20-gtk-backend.md`:
    - Documented scoped `CssProvider` lifecycle management (`B-962`): per-widget provider maps (`bg_providers`, `padding_providers`, etc.) reloaded in place and explicitly unregistered via `style_context_remove_provider_for_display` upon `remove()`.
    - Documented clipboard reentrancy hardening (`B-963`): in-process reads served from `cached_clipboard_text` without loop pumping; external reads isolated in a thread-default `MainContext` capped at 50 iterations.
    - Updated signal wiring catalog to document `activate-link` returning `glib::Propagation::Stop` for application URL control (`B-961`), and synchronous X11 child window destruction on canvas teardown (`B-964`).
  - `book/part-4-quality/ch-40-security-considerations.md`:
    - Linked Linux GTK LinkButton URI authorization control (`B-961`) and nested loop pump isolation (`B-963`) to the defense-in-depth model.
- Re-measured book metrics via `scripts/check_book.py --pages`: 55 files, 122,881 words, 409.6 pages (+152 words / +0.5 pages).
- Updated `book/meta/OUTLINE.md` chapter rows (Ch 20 -> 12.1 pp, Ch 40 -> 6.6 pp) and summary table (Part III -> 78.2 pp, Part IV -> 66.5 pp, Total -> 409.6 pp).
- Verified via `scripts/check_book.py` (0 issues) and `scripts/check_all.py` (25/25 checks passed).

### Visual style consistency & 3-platform comparison slide cards (2026-10-15 UTC)

- Addressed visual style disparity between marketing slide cards (`docs/screenshots/blog/`) and raw screenshot dumps:
  - Created `scripts/generate_comparison_card.py` to composite 1400x860 px dark-themed presentation slide cards featuring Windows (Win32), macOS (Cocoa), and Linux (GTK4) native windows side-by-side with platform pill badges, title/subtitle typography, and category accent stripes.
  - Generated and integrated 3-platform comparison slide cards into Chapters 3 and 5:
    - `book/part-1-foundations/ch-03-hello-window.md`: *Figure 3.1: A minimal native window frame initialized with genuine system chrome across Windows Win32 (left), macOS Cocoa (center), and Linux GTK4 (right)* (`docs/screenshots/comparisons/card_widget_window.png`).
    - `book/part-1-foundations/ch-03-hello-window.md`: *Figure 3.2: Native push button control across Windows Win32 (left), macOS Cocoa (center), and Linux GTK4 (right)* (`docs/screenshots/comparisons/card_widget_button.png`).
    - `book/part-1-foundations/ch-05-widget-model.md`: *Figure 5.3: Composite native window exercising buttons, labels, text inputs, and choice widgets across Windows Win32 (left), macOS Cocoa (center), and Linux GTK4 (right)* (`docs/screenshots/comparisons/card_multi_widget.png`). Fixed duplicate Figure 5.2 numbering.
- Verified via `scripts/check_book.py --pages` (0 issues, 122,729 words, 409.1 pages) and `scripts/check_all.py` (25/25 checks passed).

### Comprehensive book audit of screenshots, variant counts, and platform claims (2026-10-15 UTC)

- Audited and updated *The Native Contract* across all 55 content files to eliminate outdated screenshots, stale `WidgetKind` variant counts, and outdated platform claims:
  - **Three-Platform Visual Parity Enforcement:**
    - Updated Appendix A (`ap-a-widget-quick-reference.md`) Visual Atlas from single-column Win32 tables to full 3-platform side-by-side comparison tables (`Windows (Win32) | macOS (Cocoa) | Linux (GTK4)`) across Layout, Text and Choice, Input, Data, Feedback and Dialogs, and Drawing categories, showing verified screenshots on all three desktop targets (with documented exceptions only for GPU-specific targets `VulkanCanvas` on Win32/GTK4 vs `MetalCanvas` on macOS Cocoa).
    - Injected Figure 21.2 into Chapter 21 (`ch-21-cocoa-backend.md`) showing native macOS Cocoa controls (`gui_widget_group_box.png`, `gui_widget_text_input.png`, `gui_widget_combo_box.png`), mirroring Chapter 19 (Win32) and Chapter 20 (GTK4).
    - Updated book authoring style guide (`book/meta/STYLE.md`) to formally require three-platform visual parity across all screenshot figures and comparison tables.
  - **Platform Maturity & Status Updates:**
    - Eradicated all references to Cocoa/macOS as being "in development" or "developing lane"; established Cocoa as a first-class shipping backend throughout the book (preface, Chapter 5, Chapter 9, Chapter 11, Chapter 13, Chapter 17, Chapter 18, Chapter 21, Chapter 23, Chapter 24, Chapter 35, Appendices A and C).
    - Synchronized screenshot capture metrics across Chapter 21, Chapter 24, Chapter 35, and Appendix C to 73/74 captures (98.6%) with `VulkanCanvas` unsupported on macOS and native `MetalCanvas` supported instead (B-1155).
    - Updated Chapter 5, Chapter 17, Chapter 37, and Appendix A to state the exact closed vocabulary of 33 `WidgetKind` variants (including `RichText` and `MetalCanvas`), and added `RichText` to Appendix A's master reference table.
    - Corrected Cargo features in Chapter 3, Chapter 27, and Appendix C to state `default = ["full"]` (headless Mock by default).
- Re-measured book metrics via `python scripts/check_book.py --pages`: 55 files, 122,744 words, 409.1 pages (+332 words / +1.1 pages).
- Updated `book/meta/OUTLINE.md` chapter rows, total word and page counts, and section summary table.

### Comprehensive architectural visualization enrichment (2026-10-15 UTC)

- Authored and integrated 17 new Mermaid architectural, workflow, and state diagrams across Parts I through V of *The Native Contract*:
  - **Part I (Foundations):**
    - `ch-01-why-native.md`: *Figure 1.1: The Desktop GUI Trilemma* (Webview vs Custom GPU Renderer vs Native GUI across cold-start latency, memory overhead, OS design cohesion, and implementation complexity).
    - `ch-05-widget-model.md`: *Figure 5.2: The Retained Widget Spec Graph & Backend Seam Dispatch* (flowchart illustrating `Ui<B>` spec graph mutation, layout resolution, and dispatch to backend control trees).
  - **Part II (Building Applications):**
    - `ch-06-notepad-walkthrough.md`: *Figure 6.2: The Core + Shell + Twin Architecture* (visualizing the separation between pure headless app logic, shell wrappers, and platform runner twins).
    - `ch-09-events-and-input.md`: *Figure 9.2: Event Normalization & Non-Reentrant Dispatch Lifecycle* (sequence diagram tracing native OS event loops to `UiEvent` translation, non-reentrant dispatch, and state update queueing).
    - `ch-11-dialogs-and-modals.md`: *Figure 11.2: Programmatic Confirm Dialog Lifecycle & Token Pairing* (`stateDiagram-v2` showing dialog state machine transitions, nonce tracking, and event emission).
    - `ch-13-data-widgets.md`: *Figure 13.4: Virtualized DataGrid Viewport & Row Slicing Pipeline* (flowchart detailing visible window calculation, slice extraction, and native row recycling).
    - `ch-14-canvas-and-painting.md`: *Figure 14.3: Retained Canvas & Platform GPU Context Architecture* (visualizing native swapchain handles, Direct3D/Vulkan/Metal rendering surfaces, and the UI event bridge).
    - `ch-16-persistence-settings.md`: *Figure 16.2: Atomic Durable Save Pipeline* (sequence diagram illustrating atomic staging file write, fsync, and atomic rename pattern).
  - **Part III (The Backends):**
    - `ch-18-mock-backend.md`: *Figure 18.2: Mock Semantic Oracle Architecture* (flowchart showing the headless oracle verification pipeline for state assertion without display servers).
    - `ch-19-win32-backend.md`: *Figure 19.2: Win32 Bridging Pattern Sequence Diagram* (sequence diagram tracing `WM_COMMAND`/`WM_NOTIFY` messages through custom `WM_BRIDGED_*` window messages to `UiEvent` queueing).
    - `ch-20-gtk-backend.md`: *Figure 20.1: GTK4 Signal Mediation Architecture* (flowchart mapping GObject signals through `Rc<RefCell<VecDeque<UiEvent>>>` mediation into the shared `Ui` event pump).
    - `ch-22-parity-and-capabilities.md`: *Figure 22.3: Four-Backend Parity Gate Workflow* (flowchart mapping the PR submission pipeline across Mock, Win32, GTK4, and Cocoa parity gates).
  - **Part IV (Quality and Operations):**
    - `ch-26-performance.md`: *Figure 26.5: Headless Benchmark Verification Pipeline* (flowchart of Criterion L1 headless benchmark execution against regression thresholds).
    - `ch-27-pitfalls-field-guide.md`: *Figure 27.1: Desktop GUI Defect Triage Decision Tree* (flowchart guiding developers through systematic debugging of cross-platform GUI anomalies).
    - `ch-40-security-considerations.md`: *Figure 40.1: Defense-in-Depth Trust Boundaries* (flowchart demarcating untrusted inputs, bounded IPC, FFI boundary isolation, and the pure-Rust core).
  - **Part V (Case Studies):**
    - `ch-29-file-manager.md`: *Figure 29.2: File Manager Dual-Pane & Async Scanning Architecture* (flowchart illustrating background directory crawler threads communicating via mpsc channels to the UI thread).
    - `ch-32-wysiwyg-builder.md`: *Figure 32.2: WYSIWYG Builder Layered Pipeline* (flowchart tracing declarative component hierarchy, drag-and-drop hit-testing, live canvas rendering, and code generation).
- Re-measured book metrics via `python scripts/check_book.py --pages`: 55 files, 122,412 words, 408.0 pages (+1,648 words / +5.5 pages).
- Updated `book/meta/OUTLINE.md` chapter rows and section summary table.
- Verified all 25 hygiene and consistency checks pass via `python scripts/check_all.py`.

### Taffy reference eradication and owned layout engine synchronization (2026-10-15 UTC)

- Eradicated all references to Taffy across the book, updating prose, tables,
  architecture diagrams, theorems, and case studies to reflect the repository-owned,
  zero-dependency layout engine (`native-gui-core::layout`).
- Updated Chapters 2, 4, 5, 12, 15, 17, 19, 20, 21, 24, 26, 28, 30, 32, 33, 35,
  Appendices B and E, and meta docs (OUTLINE, polish-log).
- Replaced third-party layout dependency references with descriptions of the pure-Rust
  flex/grid solver with zero external dependencies.
- Verification: `python scripts/check_book.py` passed with 0 issues; `python scripts/check_all.py`
  passed 25/25 checks; 0 occurrences of Taffy remain across `book/`.

### Cocoa full native parity and in-development reference eradication (2026-10-15 UTC)

- Completed a comprehensive sweep across all 55 book files to eradicate all references
  to Cocoa / macOS as being "in development", "developing lane", or "outside the gate".
- Chapter 21 retitled to "Cocoa: Real Controls on macOS" across the book, SUMMARY, and
  OUTLINE; Part 3 intro and chapter links updated.
- Chapter 22 (Parity and Capabilities), Chapter 23 (Porting a Widget), Chapter 24 (Test
  Matrix), Chapter 25 (Screenshots & Visual QA), Chapter 34 (Working in the Repo),
  Appendix D (Glossary), and STYLE.md now define the core parity contract explicitly as
  Mock + GTK4 + Win32 + Cocoa, supported by live MATRIX-007 test and screenshot evidence.
- Updated `book/README.md`, `book/part-1-foundations/ch-01-why-native.md`, `ch-02`, `ch-03`,
  and `ch-04` architecture diagrams/text removing in-development labels.
- Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_all.py`
  (25/25 checks passed), `python scripts/check_book.py --pages` (120,770 words / 402.6 pages)
  re-measured and synchronized into `book/meta/OUTLINE.md`.

### Three-platform screenshot coverage across the book (2026-10-15 UTC)

- Synchronized all generic widget, container, event, dialog, theme, data-widget,
  background process, settings, and application case-study figures across the
  book (Chapters 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 22, 25, 28, 29, 30,
  31, 32) to display all three native desktop platforms (Windows Win32, macOS Cocoa,
  and Linux GTK4) side-by-side / stacked, rather than single-platform frames or
  Win32+GTK-only comparisons.
- Maintained the platform-specific GPU surface target exception in Chapter 14
  (Figure 14.2 VulkanCanvas on Win32/GTK4 with the note documenting macOS MetalCanvas
  via CAMetalLayer per CAP-026).
- Verification: `python scripts/check_book.py` passed with 0 broken links and 0
  broken images across all 55 book files; `--pages` re-measured 120,827 words / 402.8
  pages and reflected in `book/meta/OUTLINE.md`; `python scripts/check_all.py` passed
  25/25 checks.

### MetalCanvas sync and input-hardening entries (2026-10-14 UTC, B-1155 / B-1159 / B-1160)

- The book now describes `WidgetKind::MetalCanvas` as a shipped native Apple
  Silicon surface (`CAMetalLayer`, `metal_surface` capability,
  `Ui::metal_canvas_handle`): Chapter 14's GPU-boundary section, Chapter 21's
  intro plus its AppKit mapping table (now 33 variants — the stale "27-variant"
  count missed `MetalCanvas` entirely and also dropped `RichText`, which is
  listed as not-yet-mapped rather than omitted), the CAP-026 rows of Chapters
  22 and 35, a new Appendix A row, and the Cocoa and CAP-026 rows of Appendix
  C. Work that is still planned is now consistently worded as the
  `VulkanCanvas`-to-Metal fallback bridge (M17).
- Chapter 17 records the transactional string-setter contract, and Chapters
  39/40 document the core's rejection of user-supplied strings containing an
  embedded NUL (B-1159/B-1160), the Win32 `WM_DROPFILES` null-handle guard,
  and the `pen-test` skill — now in Chapter 34's skill table and the source
  map — with Chapter 40 linking the 2026-10-14 security-audit record.
- Verification: `scripts/check_book.py` (0 issues), `--pages` re-measurement
  (120,176 words / 400.6 pages) reflected in the OUTLINE per-chapter rows
  (Chapters 14/17/21/34/35/39/40, Appendix A) and section totals; source map
  rows updated for Chapters 14/17/21/34/39/40; `book/README.md` last-synced
  date updated to 2026-10-14.

### Log Viewer severity colors (2026-10-11 UTC, B-1151)

- Log entries now use severity-colored markers (blue for Info, yellow for Warn,
  red for Error); clicking a row preserves the full-detail and copy flow.
  Chapter 15 and the changelog describe the updated interface, and the Mock
  showcase clicks a real data row.
- Verification: Log Viewer tests (10/10), showcase data tours (35/35), full
  `cargo test`, default `cargo check --examples`, Cocoa-feature example check,
  and `scripts/check_book.py --pages` (0 issues) passed. Chapter 15 remains
  8.4 pages.

### Flex cross-axis defaults (2026-10-11 UTC, B-1139)

- The owned flex solver now stretches auto-sized cross axes by default without
  overriding positive intrinsic dimensions or aspect-ratio sizes. Explicit
  stretch remains effective for measured and constrained panes. Chapter 8 and
  the changelog describe the behavior.
- Verification: full `cargo test -p native-gui-core`, default
  `cargo check --examples`, and `scripts/check_book.py --pages` passed; reference
  E2E suites passed (27/27). No third-party layout references were found in the workspace
  manifests or source tree.

### TODO Board row sizing (2026-10-11 UTC, B-1138)

- The Task Board now reserves 36 logical pixels for its title/progress header
  and add-task row, keeping the board columns below both. Chapter 8, its source
  map, page count, and the changelog describe the layout constraint and Mock
  geometry regression.
- Verification: focused Task Board geometry regression, full `cargo test`,
  Cocoa-feature unit/integration tests (`cargo test --features cocoa --lib
  --tests`), default and Cocoa-feature example checks, and
  `scripts/check_book.py --pages` (0 issues). The full Cocoa-feature test command
  fails in doctests because rustdoc cannot resolve `native_gui_mock` and
  `native_gui_cocoa`; live Cocoa rendering was not re-captured.

### Cocoa live TextInput edits (2026-10-11 UTC, B-1137)

- Cocoa now emits `TextChanged` from its retained text-field delegate for every
  `TextInput`; disabling completion suggestions leaves ordinary edit events
  wired, so the setup wizard can enable Next as soon as its fields validate.
  Chapter 11, the Cocoa platform notes, the chapter page ledger, and the
  changelog describe the behavior.
- Verification passed: Cocoa backend tests (59/59), workspace `cargo test`,
  wizard E2E tests (14/14), default `cargo check --examples`, Apple Silicon
  Cocoa checks for the library/examples/tests, and `check_book.py --pages`
  (0 issues). A later re-run was blocked by a concurrent syntax error in the
  unrelated `crates/native-gui-core/src/layout/flex.rs` at lines 989/996.

### Photo Gallery layout constraints (2026-10-11 UTC, B-1136)

- The gallery reserves its sidebar width and inspector rating-row height at the
  parent containers, preventing adjacent controls from overlapping. Chapter 31
  now describes the live tile-pool fit and its geometry regression test; the
  source map and page count are synchronized.
- Verification: targeted photo gallery layout regression passed; full
  `cargo test`, default `cargo check --examples`, Cocoa-feature example check,
  and `scripts/check_book.py --pages` passed (0 book issues).

### Cocoa Canvas pointer input (2026-10-11 UTC, B-1135)

- Cocoa `Canvas` now translates AppKit mouse down, drag, release, and tracked
  movement into logical-coordinate pointer events. Chapter 21 documents the
  native input bridge and keeps live pixel capture as the acceptance criterion.
- Verification: Cocoa unit suite (59 passed before the new callback test),
  `canvas_mouse_callbacks_bridge_appkit_events` (pass), Cocoa cross-target
  check and `clippy -D warnings`, Mock tests, default example check, and
  `scripts/check_book.py --pages` (0 issues). A later full Cocoa rerun is
  blocked by an unrelated syntax error in the concurrently edited layout
  engine. The Cocoa safety scan also reports a missing adjacent comment in a
  concurrent TextInput change. Live graphical stroke capture remains unverified.

### Notepad stock-art toolbar (2026-10-11 UTC, B-1134)

- Notepad now uses a native toolbar with stock-art tools for file and edit
  actions; Undo and Redo follow document history. Chapter 6, its source map,
  page count, and the changelog describe the new toolbar and hidden file-chooser
  activation targets.
- Verification: Notepad Cocoa-feature build passed; its focused example tests
  passed (24/24); default `cargo check --examples` and `scripts/check_book.py
  --pages` passed (0 book issues). Full `cargo test` passed after the
  photo-gallery layout regression test was corrected (B-1136).

### MarkPad open-file actions (2026-10-11 UTC, B-1133)

- MarkPad's File → Open menu item, toolbar tool, and Ctrl+O shortcut now activate
  the same hidden native file chooser. Accepted paths load through the document
  engine; cancellation preserves the current document. Chapter 11 and its source
  map describe the shared chooser flow, and the changelog records the fix.
- Verification: focused MarkPad open-action regression, all 96 editor showcase
  tests, full `cargo test`, default example check, Cocoa-feature example check,
  and `scripts/check_book.py --pages` (0 issues).

### Log Viewer interface polish (2026-10-11 UTC, B-1132)

- The native log viewer now separates file actions, severity filters, the live
  stream, and entry details; stock-art icons identify open, pause/resume,
  severity, and copy actions. Log rows display one severity label instead of
  repeating it. Chapter 15 and the changelog describe the shell and its Mock UI
  contract.
- Verification: focused log-viewer tests (10/10), full `cargo test`,
  `cargo check --examples`, the native-gui-examples default and Cocoa example
  checks, Cocoa screenshot capture (0 failures), `scripts/check_book.py --pages`
  (0 issues), and screenshot gallery verification all pass.

### Configurable Job Runner commands (2026-10-11 UTC, B-1131)

- The Job Runner example now adds and edits in-memory command definitions, blocks
  edits while workers remain active, resets a saved job's old run state, and runs
  user-configured commands directly without shell parsing. Chapter 15, its source
  map, and the changelog describe the controls, execution boundary, and lack of
  durable persistence.
- Verification: Job Runner showcase tests (3/3), Mock Job Runner tests (10/10),
  full `cargo test`, `cargo check -p native-gui-examples --examples`, and
  `scripts/check_book.py --pages` (0 issues).

### Cocoa app-bar overlap (2026-10-11 UTC, B-1130)

- Declarative containers now retain the shared stretch default, and the CSV
  Workbench and File Manager reserve minimum heights for their stacked control
  bars. Chapter 8 documents the sizing contract and the example source map.
- Verification: nested declarative layout regression, CSV interaction tests
  (31/31), Cocoa contracts (3 PASS), `cargo check --examples`, live Cocoa
  captures on macOS 27.0.1, and `check_book.py --pages` (0 issues). Full
  `cargo test` hit two unrelated Download Manager failures:
  `completed_log_round_trips_and_caps` and `unique_name_never_clashes`.

### Parent-first layout frame application (2026-10-11 UTC, B-1129)

- Shared layout updates now apply parent frames before descendants so Cocoa
  converts child positions against the final parent height; the core now
  normalizes nested engine rectangles into parent-local coordinates. Chapter 8
  documents the owned layout engine and frame contract; its source map includes
  the owned layout implementation. The changelog records the calculator fix.
- Verification: nested core geometry test, full `cargo test`, Cocoa contract
  (`PASS Cocoa nested calculator keypad geometry`), `cargo check --examples`,
  live 636 x 708 Cocoa calculator capture, and `scripts/check_book.py --pages`
  (0 issues).

### Cocoa LinkLabel opens configured URL (2026-10-10 UTC, B-1125)

- Cocoa LinkLabel activation now asks `NSWorkspace` to open the registered URL
  and still emits `LinkActivated`; invalid or refused destinations are logged.
  Updated the macOS runbook, widget reference, Chapter 21, its source map, and
  the changelog. The regression test injects a harmless opener so tests do not
  launch a browser.
- Verification: Cocoa LinkLabel unit test and all 56 Cocoa backend unit tests,
  `cargo test`, `cargo check --examples`, `cargo test --features cocoa`,
  LinkLabel example build, Cocoa SAFETY scan, and `scripts/check_book.py` pass.

### Cocoa Calendar date elements (2026-10-10 UTC, B-1124)

- Cocoa `Calendar` now configures AppKit's year-month-day elements for its
  graphical date picker, rather than hour/minute/second clock elements. Updated
  the macOS mapping guide, Chapter 21, and the Cocoa unit contract.
- Verification: Cocoa Calendar unit contract, `cargo test`,
  `cargo check --examples`, `cargo test --features cocoa`,
  `cargo build --features cocoa --examples`, and `scripts/check_book.py` pass.

### Remaining identity residue (2026-10-09 UTC, B-1111)

- Current book prose that still said `Native GUI`, `NATIVE_GUI_*`, or `WM_NATIVE_GUI_WAKE` now uses
  Native GUI / `NATIVE_GUI_*` / `WM_NATIVE_GUI_WAKE`. Historical polish entries
  and historical snapshots were left unchanged so they still describe the tree
  they reviewed.
- Page counts are unchanged; this is a naming correction, not a new chapter.

### Canonical Native GUI naming and crate paths (2026-10-09 UTC, B-1083)

- Chapters 1–40, appendices A–F, front matter, and meta sources updated to canonical Native GUI identity: crate `native-gui`, core `native-gui-core`, backends `native-gui-{mock,gtk,win32,cocoa}`, examples `native-gui-examples`, builder `native-gui-builder`, tool `native-gui-mcp`, and repository `native-gui-rs`.
- Zero legacy name residue across all 55 content files and metadata.
- Verification: `python scripts/check_book.py --pages` reports 0 issues.

### Serde as an opt-in feature (2026-10-08 UTC, B-1101)

- Chapters 4, 15, 16, and 28 plus Appendix C now describe Serde and JSON
  window-state persistence as opt-in; Chapter 16 clarifies that the helpers are
  explicit calls, not automatic window lifecycle behavior. Updated the source
  map and refreshed page counts: 7.6, 7.7, 6.5, 9.3, and 2.9 pages respectively.
- `scripts/check_book.py --pages` reports 0 issues. No-Serde and explicit-Serde
  window-state tests pass (5/5 and 7/7), the isolated consumer feature-graph
  test passes, and `cargo check -p native-gui-examples --examples` passes. The full
  Mock suite remains blocked by the CRLF-sensitive backend inventory test in
  `crates/native-gui-core/src/ui.rs` (B-1101 work did not touch that file).

### Original owned layout engine plan (2026-10-08 UTC, B-1076/B-1080)

- Chapters 8/35 and their source map describe the owned layout engine plan
  (M20): original owned algorithms/types, independent geometry
  and performance gates, separate native runtime evidence and versioned
  raw-API migration before complete dependency removal.
- No solver, public API, support claim or dependency changed. Fourteen
  dependency-gated children are recorded; inventory B-1082 starts first.
- Book/link, backlog, mojibake and whitespace checks pass; backlog warnings
  concern existing long cells/archive duplicates, not this epic.
- Re-measured Chapter 8: 5,060 words / 16.9 pages; Chapter 35: 2,379 words /
  7.9 pages. Part II: 126.4 pages; Part VI: 17.3 pages; book: 118,579 words /
  395.3 pages. Documentation-only work needs no Rust execution.

### Shared Rust form computation (2026-10-07 UTC, B-1069)

- Chapter 26 and its source map now point to the standalone W1 Rust core.
  Native framework controls, navigation, durable persistence and observation
  remain B-1068/B-780 rather than being inferred from headless state tests.
- All 1,065 frozen checkpoints match the independent Python oracle, including
  validation, visible invalid values, focus, geometry and normalized Save.
  Three Rust unit tests and strict standalone Clippy pass; portable runner
  suite: 27 total / 20 pass / 7 Linux-only skips. Default examples pass.
- Root `cargo test` still fails with five E0308 errors in the externally owned
  editor-tour test. No coordinator changes were made in that scope; this
  independent core acceptance is not a stable-tree drain acceptance.
- Chapter 26: 2,709 words / 9.0 pages; Part IV: 64.5 pages; book:
  118,425 words / 394.8 pages. Book and whitespace checks pass.

### Fixture-only task benchmark admission (2026-10-07 UTC, B-1067)

- Chapter 26, adapter/runner docs and CL-039 now distinguish workload/protocol
  fixtures from real native applications. Native implementation remains
  B-1068/B-780; controlled campaigns remain B-775 and its host prerequisites.
- Red tests reproduced 22 admission/presentation failures. Producer guards
  now require exact `synthetic=true`; malformed/native requests emit no
  markers or files. Simulated presentation is never labeled as accepted
  compositor/external evidence. The runner propagates its synthetic flag.
- Portable runner tests: 26 total / 19 pass / 7 Linux-only skips; reporting:
  29 pass; frozen Rust contracts: 15 pass; default examples pass. The tests
  compile and execute all five actual standalone form entrypoints through a
  minimal offline protocol harness, including native refusal and synthetic
  opt-in; this does not compile their unused GUI dependency manifests.
- Chapter 26: 2,633 words / 8.8 pages; book: 118,349 words / 394.5 pages.

### Package-aware MCP dispatch (2026-10-07 UTC, B-1065)

- Chapter 34 and its source map now explain crate/app path routing,
  package-specific Mock/E2E commands, missing-source errors and the retained
  allowlist/timeouts/path guards. App-core guidance uses the actual workspace
  directory rather than the retired root examples directory.
- The MCP owner explicitly stopped. Independent acceptance now passes 82
  tests, strict MCP Clippy and scoped formatting after the playback owner
  repaired its coupled Mock initializer/import errors. Live discovery reports
  73 GUI / 69 Mock examples, 66 pairs and 45 E2E tests; actual Mock Notepad
  execution and the reference Notepad E2E suite pass through package-aware
  dispatch. No coordinator edits were made in reserved playback source.
- These are MCP acceptance results, not final workspace or native runtime
  certification; other external source/capture lanes remain active.
- Chapter 34: 2,584 words / 8.6 pages; Part VI: 17.0 pages. Book:
  118,271 words / 394.2 pages. Book and whitespace checks pass.

### Mock RGBA resources and motion acceptance (2026-10-07 UTC, B-1048/B-1050)

- Chapters 17/18, Appendix B, the reference, CAP-009/010 and CL-037 now
  describe bounded RGBA lifecycle and coalesced linear motion. Native
  providers/motion, previews, codecs and playback remain deferred.
- The resource/motion owner explicitly stopped. Independent core/facade/Mock
  tests, root Cocoa tests, scoped Clippy, no-default core/Cocoa checks,
  Cocoa examples and builder checks pass. Core has 399 passing unit tests;
  Backend inventory has 148 declared methods / 150 total items.
- Chapters 17/18: 3,406 / 1,995 words (11.4 / 6.7 pages); Appendix B:
  3,155 words / 10.5 pages. Book: 118,066 words / 393.6 pages.
- B-881 holds the next exclusive formatting turn; no new source lanes launch
  before that sweep is verified and persisted.

### Cocoa single-line grid cells (2026-10-07 UTC, B-1052)

- Chapter 21, the native runbook, reference and CL-036 now describe tail
  truncation on fixed-height grid cells, with unchanged model payloads.
- Native readback failed before the repair, then passed single-line/no-wrap/
  tail-ellipsis assertions across six column-count rebuilds. Cocoa unit tests
  pass 52/52, standalone grid smoke exits 0, and the no-default main-thread
  formatting/editing contract exits 0; backend Clippy and safety checks pass.
- The full/default contract rebuild encountered the resource/motion lane's
  in-progress missing event-route arms, not a grid failure. The lane was
  explicitly given the coupled route scope; final full gates wait for its stop.
- Chapter 21: 5,599 words / 18.7 pages; book: 117,801 words / 392.7 pages.

### Declarative native Window sizing (2026-10-07 UTC, B-1059)

- Chapter 8 and the reference now distinguish explicit Window length sizes
  forwarded before show from layout-only child and relative dimensions.
  Invalid rounded lengths fail before creation; CL-038 records the boundary.
- Verified 20 declarative tests, 37 showcase tests, default/Cocoa examples and
  targeted Clippy. A main-thread Cocoa contract reads actual client bounds
  of 1100 by 760 both before and after show; an initial use of `native_frame`
  correctly failed because that hook deliberately excludes Window, so the
  final test uses a dedicated client-size readback rather than a proxy.
- Chapter 8: 4,992 words / 16.6 pages; book: 117,728 words / 392.4 pages.
  CSV workaround removal/capture and fresh GTK/Win32 evidence remain B-1055.

### Portable foundations and inventory closeout (2026-10-07 UTC, B-1058)

- Chapters 17/18 and Appendix B now document shared/Mock window sessions,
  bounded MIME drags and virtual-clock timers. Native/resource/motion/playback
  phases remain explicitly open; updated source ownership and CL-037.
- Replaced the stale manually numbered Backend list with its source-backed
  inventory: 144 declared methods / 146 total items, guarded by a regression.
  Corrected the printed counter to skip its own docstring.
- Verified complete core tests (382 unit, 10 doctests), core Clippy, the printed
  counter and claim/book checks. Root default/Cocoa suites passed foundation
  acceptance; isolated module footprints and 40 feature checks are recorded
  in the lean plan. Chapter 17: 11.2 pages; chapter 18: 6.2; Appendix B: 10.3.
- Integrated completed visualization and CSV-menu metadata: 117,617 words /
  392.1 pages across 55 prose files. This is a book-length measure, not native
  runtime evidence.

### CSV Workbench menu bar (2026-10-07 UTC, B-1056)

- Chapter 13 documents the File/Edit/View menu bar, shared command handlers,
  chooser-based open/export, native shortcut conventions, and guarded Close.
- Refreshed Chapter 13's outline estimate: 2,987 words / 10.0 pages.
- Verification: 37 action-tour/Mock tests pass, including menu/button visible
  state equivalence, chooser activation, and clean/dirty/cancelled close;
  `cargo test`, `cargo check --examples`, the Cocoa CSV example check, and
  `python scripts/check_book.py --pages` pass. Native menu interaction is not
  runtime-verified by these compile and Mock checks.

### Evidence-grounded data visualizations (2026-10-07 UTC, B-1044)

- Trigger: request to make the docs and book easier to read with data visuals.
  Five shared SVG assets in `docs/visualizations/` cover executable size, all
  five launch samples, Mock layout median ranges, widget-graph live heap bytes,
  and configured CI levels. Each has accessible text, units and source/date
  provenance; historical measurements are not current performance guarantees.
- Chapters 24/26 and the benchmark results, startup audit, and testing matrix
  embed the same assets beside source links. Chapter 26 replaces its startup
  Gantt with a millisecond-scale sample plot; Chapter 24 keeps manual Cocoa
  captures separate from automated CI coverage. Existing source tables remain.
- Updated `meta/STYLE.md`, `meta/SOURCES.md`, `meta/OUTLINE.md`, and changelog.
  Chapter 24: 5,178 words / 17.3 pages; Chapter 26: 2,555 words / 8.5 pages;
  Part IV: 62.3 pages; book: 116,581 words / 388.6 pages.
- Verification: book checker/pages and fixture self-test, UTF-8 and backlog
  hygiene, source-value/geometry and embed checks, five rendered SVG previews,
  and scoped whitespace checks. No Rust behavior changes.

### Explicit Cocoa file-drop refusal (2026-10-07 UTC, B-1036)

- Chapter 21 now distinguishes the typed generic file-drop refusal from native
  Finder delivery and separate RichText drag paths. Native delivery is not claimed.
- Measured chapter 21: 5,526 words / 18.4 pages; book: 116,167 words / 387.2
  pages. Refreshed Part III and total measurements in the outline.

### Shared-layout ownership on Cocoa (2026-10-07 UTC, B-1035)

- Chapter 21 and the macOS runbook now distinguish computed frame application
  from imperative native flow. Zero-origin computed nodes and split panes keep
  their shared geometry; the unregistered native-flow path remains intact.
- Verification: main-thread shared_layout_smoke passes exact frame equality
  across three size passes; Cocoa unit suite 52 passed and cocoa_contracts
  exited 0. SQLite cell re-captured window-scoped after the repair.

### Cocoa main-thread regressions and capture inventory (2026-10-07 UTC)

- Trigger: B-1025 grid shrink abort and row-cache double count, B-1030 worker
  menu deadlock, B-1009 native icon-only tool names, B-976 macOS capture closure.
- Updated Chapter 21, macOS runbook and live matrix to 71/73 captured with two
  Vulkan cells unsupported; documented exact main-thread smoke commands and
  native-name evidence without claiming GTK/Win32 or full VoiceOver parity.
- Verification: native grid/menu/toolbar examples passed; actual SQLite
  Sample: Join survived and self-exited rc0; Cocoa unit suite 52 passed with
  zero ignored. Book page count and outline refreshed before closeout.

### EVENT-009 pointer-coordinate contract sync (2026-10-07 UTC, B-1019)

- Trigger: B-526 now normalizes `PointerDown`, `PointerMove`, and `PointerUp` in
  the shared event-return path. The previous CAP-016 gap statement and the
  B-526 changelog entry still described the conversion as caller opt-in.
- Reference and decision: `docs/decisions/cap-016-multi-monitor-dpi-contract.md`,
  `docs/reference/architecture.md`, and the pointer/Canvas sections of
  `docs/reference/widget-reference.md` now define the exact contract: backend
  coordinates are divided by `max(widget_scale_factor(widget_id), 1.0)` and
  arrive as widget-local logical pixels at the 96-DPI baseline; the backend
  method defaults to `1.0`, and the public projection helper is reserved for raw
  positions outside `UiEvent`. Native-lane conformance and host-gated evidence
  remain tracked by B-1020.
- Book: Chapters 8, 9, 14, and 17 plus Appendix B now use the same coordinate
  and scale-default contract. `book/meta/OUTLINE.md` was re-measured at 115,913
  words (386.4 pages); `book/meta/SOURCES.md` already maps the affected chapters.
- Changelog: added the B-1005 bounded-run/autoclose API entry and synchronized
  the B-526 pointer-projection history with its automatic event normalization.
- Verification: `python scripts/check_book.py --pages` (0 issues, 115,913 words,
  386.4 pages); `python scripts/check_all.py` (25/25, including claims: 34
  checked, 0 issues); `python scripts/check_content_shrink.py` (clean);
  `cargo test` (all tests passed) and `cargo check --examples` (pass);
  scoped `git diff --check` (clean).

### AppKit exceptions across the Cocoa boundary (2026-10-06 UTC, B-1017)

- Trigger: a macOS crash dialog (`gui_multi_state_tabs quit unexpectedly`) left by the
  capture lane. `MacosBackend` sent `selectTabViewItemAtIndex:` with an index past the
  last page, from both `create_widget` and `set_selected_index`; AppKit raised
  `NSRangeException`, and the run died with
  `fatal runtime error: Rust cannot catch foreign exceptions` (SIGABRT).
- Chapter 21 (Cocoa): new section 8.3 "AppKit exceptions must never be raised across the
  boundary" states the naming-namespace rule (an `NSException` cannot unwind into Rust,
  so it aborts the process, and it aborts underneath `catch_unwind`, so it takes a test
  binary with it), the guard-before-the-send pattern, the cross-backend contract that an
  impossible tab index is ignored (GTK `set_current_page`, Win32 `TCM_SETCURSEL`) rather
  than reported, the two live defects of this class (B-1014/B-1015 `setEditable:` and
  B-1017), and the unit-test trap that `addTabViewItem:` blocks on a main-thread
  condition variable, so a Cocoa unit test must not create a tab view with pages. The
  section-2 `Tabs` mapping row now names the bounds check and the attach-page-first rule.
- Reference and roadmap: the `Tabs` entry in `docs/reference/widget-reference.md` and the
  page-label/shared-behavior section of `docs/roadmaps/widget-expansion-roadmap.md`
  record the same contract for the shared API surface.
- Meta-only resync: no chapter was added or removed, so `book/meta/OUTLINE.md` needed only
  a re-measure (115,557 words ≈ 385.2 pages; Chapter 21 now 17.6 pp; Part III 72.0 pp).
  `book/meta/SOURCES.md` already maps Chapter 21 to `crates/native-gui-cocoa/src/lib.rs` and to
  `docs/platforms/macos.md`.
- Verification: `python scripts/check_book.py` (0 issues);
  `cargo test -p native-gui-cocoa` (52 passed); `bash scripts/capture_macos_screenshots.sh
  --example gui_multi_state_tabs` (0 failures, macOS cell now `captured`);
  `python scripts/check_all.py` (25/25).

### Toolbar accessible names and tray-icon API in the reference (2026-10-06 UTC)

- Trigger: B-1010 (dispatch L4 batch w29b-4). Two wave-29 L1 API additions had
  landed without the reference/book sync: tray icon pixels (B-988) and per-tool
  toolbar accessible names (B-412).
- Reference (`docs/reference/widget-reference.md`): the *System Tray and Status
  Icons* section gained `Ui::create_tray_icon_with_icon(tooltip, icon_bytes)`,
  `Ui::set_tray_icon_icon(id, Option<Vec<u8>>)` (the stored spec is updated only
  after the lane accepted the payload, so a lane that cannot swap pixels reports
  `UnsupportedCapability("tray_icon")` and leaves the icon unchanged), the
  read-only `Ui::tray_icon`/`tray_icons` inspectors, the shared encoding contract
  (a square straight-alpha RGBA raster, or an encoded container the lane's own
  loader recognises — Cocoa; a payload that fits neither shape is refused with a
  typed error), the `UiEvent::Clicked` tray-click mapping (a tray icon has no
  `WidgetId`, so the id travels in that slot) and lane-accurate backend coverage.
  The stale "Win32 `Shell_NotifyIconW` integration ... planned (B-920)" and
  "Cocoa `NSStatusItem` ... planned (B-920)" lines are replaced by the landed
  implementations (B-979, B-980), their host-gated runtime evidence (B-978) and
  the remaining GTK/Win32/Cocoa pixel-update gap (B-1007). The *Toolbar* section
  gained `accessible_label` in the model and `ToolUpdate` field lists plus an
  *Accessible names* entry documenting the fixed fallback (explicit
  `accessible_label` → visible `label` → `tool <id>`, never empty); the
  accessibility-metadata list cross-references it, and the native lanes that
  still compose their buttons from `label` alone are named as B-1009.
- Chapters resynced (`book/meta/SOURCES.md` maps `widget-reference.md` to
  Chapters 5, A and B): `part-1-foundations/ch-05-widget-model.md` (new fifth
  tool-strip property, *Names are a model property too* — the list's own count
  corrected from "Three properties" to "Five properties"),
  `part-2-building-applications/ch-37-accessibility.md` (icon-only `Toolbar`
  tools name themselves through `ToolSpec::accessible_label` /
  `accessible_name()` because they are not widgets, plus a gap-matrix row showing
  the native per-tool mapping as pending under B-1009),
  `appendices/ap-a-widget-quick-reference.md` (Toolbar row) and
  `appendices/ap-b-event-catalog.md` (`Clicked` now names the tray-icon service
  as a producer).
- `book/meta/OUTLINE.md` re-measured: 115,220 words ≈ **384.1 pages**, with the
  per-chapter and section rows corrected to the `check_book.py --pages` figures
  (several rows had drifted from earlier waves).
- Recorded gap, not filled here: the tray-icon service has no owning book
  chapter yet, so this pass documents it in the reference and the Cocoa/Win32
  chapter callouts only.
- Verification: `python3 scripts/check_book.py` (0 issues, 0 count drift);
  `python3 scripts/check_all.py` (25/25); `python3 scripts/check_mojibake.py`
  clean; `python3 scripts/check_corruption.py` and
  `python3 scripts/check_content_shrink.py` clean.

### SAFETY-checker scope resync in the backend chapters (2026-10-06 UTC)

- Trigger: B-1008 (dispatch L4 batch w29b-4). The checker widened by B-991 and
  B-997 now registers `cocoa`, `gtk` and `win32` and scans **every** backend when
  `--backend` is omitted (with `--all` stating the default), so the existing CI
  step enforces all three. Two chapters still described the older Cocoa-only or
  Cocoa+Win32 arrangement.
- Chapters touched: `part-3-backends/ch-21-cocoa-backend.md` section 8.2 (the
  checker registers every native backend and `--backend cocoa` narrows to this
  crate; the stale "Cocoa only / Win32 tracked in B-717" sentence is gone) and
  `part-3-backends/ch-19-win32-backend.md` (the shared guard is no longer
  "both native sources" but one pass over three).
- Meta-only change inside existing chapters: no chapter was added or removed, so
  `book/meta/OUTLINE.md` page figures move only by the measured word delta and
  `book/meta/SOURCES.md` already maps both chapters to
  `scripts/check_safety_comments.py`.
- Verification: `python3 scripts/check_book.py` (0 issues);
  `python3 scripts/check_mojibake.py` clean.

### B-595 rhetorical-crutch sweep, book-wide (2026-10-06 UTC)

- Trigger: B-595 (BOOK-VOICE-001), restored to the live backlog after the
  2026-09-27 partial pass (`d15a17d`) covered only Parts IV–VI, the preface
  conventions and `STYLE.md`.
- Files touched (rhetorical uses rewritten as direct statements):
  `README.md`, `part-1-foundations/ch-01-why-native.md`,
  `part-1-foundations/ch-04-architecture.md`,
  `part-3-backends/ch-22-parity-and-capabilities.md`,
  `part-3-backends/ch-23-porting-a-widget.md` (four sites, incl. the porting
  artifact table's `Honesty artifact` row → `Status artifact`),
  `part-3-backends/ch-39-error-handling.md` (the chapter's tenet is now
  "unsupported work refuses by name rather than failing silently"),
  `part-4-quality/ch-25-screenshots-visual-qa.md` (section heading
  `Honesty in visual claims` → `Accuracy in visual claims`),
  `part-4-quality/ch-26-performance.md`,
  `part-4-quality/ch-28-advanced-controls.md`,
  `part-5-case-studies/ch-32-wysiwyg-builder.md` (prose site plus the bare
  `**Honesty.**` paragraph normalized to the defined `> **Honesty.**` callout
  form), `part-5-case-studies/ch-33-migrating-from-webviews.md`,
  `part-6-contributing-and-future/ch-34-working-in-the-repo.md`,
  `part-6-contributing-and-future/ch-35-road-ahead.md`.
- Kept deliberately: the 20 `> **Honesty.**` callouts (the defined convention
  for marking partial or Mock-only capabilities), the convention definitions
  (`meta/STYLE.md` "Honest" voice rule and "No self-congratulation" guard rule,
  `README.md` "Honesty rule", `front/01-preface.md`,
  `front/02-reading-paths.md`, `part-2-building-applications/00-part-intro.md`,
  `appendices/ap-f-book-maintenance.md`, the two `… and Honesty Callouts`
  section headings, and `part-3-backends/ch-21-cocoa-backend.md`'s overview
  bullet), and historical records (`meta/polish-log.md` and
  `meta/polish-log.md`).
- The `meta/STYLE.md` guard rule against the crutch already exists (added by
  `d15a17d`); it needed no change, so this pass adds none.
- Ledger: sentence- and heading-level edits only; no chapter added, renamed or
  moved, so `meta/OUTLINE.md` page counts, `meta/SOURCES.md` and `SUMMARY.md`
  are unaffected.
- Verification: `python scripts/check_book.py` 0 issues;
  `python scripts/check_mojibake.py` clean; `python scripts/check_claims.py` OK;
  `python scripts/check_backlog.py` OK; repo-wide grep confirms every remaining
  `honest*` match under `book/` is a kept callout, definition, or historical
  record.

### GTK progress-bar size floor (2026-10-05 UTC)

- Trigger: B-969 (gallery review: the GTK `gui_widget_progress_bar` cell showed
  a 4 px strip pinned to the window edge while Win32 painted a 239x17 band).
- `part-3-backends/ch-20-gtk-backend.md`: the allocation-boundary paragraph now
  records the unsized progress-bar floor at the Win32 240x24 default, the
  contract test that asserts it, and the honest split between control footprint
  (parity) and Adwaita's native 4 px painted trough (not parity).
- Ledger: chapter 20 status unchanged at 11.1 pages; the added clause is inside
  the existing paragraph.
- Verification: `python scripts/check_book.py` 0 issues; `cargo check
  --features gtk --lib` exit 0; `xvfb-run cargo test --no-default-features
  --features gtk-backend --test gtk_contracts` 1 passed / 0 failed; re-captured
  Linux cell `gui_widget_progress_bar` (band now spans the 240 px control).

### CSV workbench button art (2026-10-05 UTC)

- Trigger: B-973 (user request that the CSV workbench use more art-provider
  icons in its buttons). The shell now binds a role to all fourteen
  art-capable commands and a lane without button art reports one status-line
  note instead of failing the build.
- `part-2-building-applications/ch-12-themes-styling-artprov.md`: corrected the
  portable role set from twenty-six to the current forty (the MarkPad formatting
  roles had landed without a book update) and added the CSV workbench as the
  app-scale `set_icon` reference, including the capability-note degradation path.
- `part-2-building-applications/ch-13-data-widgets.md`: the workbench's command
  buttons now carry stock-art roles.
- Ledger: chapters 12/13 refreshed to 15.1/9.7 pages.
- Verification: `python scripts/check_book.py` 0 issues; `cargo test`,
  `cargo run --example mock_csv_editor`, and a GTK capture of
  `gui_csv_editor` showing the themed icons.

### GTK backend E2E unification and warning cleanup (2026-10-05 UTC)

- Trigger: user request to make `cargo test --features gtk-backend` run the
  complete E2E suite and to fix all resulting diagnostics.
- Updated `part-4-quality/ch-24-test-matrix.md` to document the new contract:
  `gtk-backend` implies `e2e` for both `Native GUI` and `native-gui-examples`, so one GTK
  test command now runs GTK native contracts plus all E2E suites.
- Synced the corresponding docs in `docs/quality/testing-matrix.md` and
  `docs/design/e2e-testing-framework.md`, including an explicit statement that
  `ScenarioRegistry` remains Mock-only while native coverage uses `Driver`
  fixtures.
- Verification: `dbus-run-session -- xvfb-run -a cargo test --features gtk-backend`
  passed with all suites green and no `warning:` lines in the run log.

### Audiobook narrator rotation (2026-10-05 UTC)

- Trigger: user request to rotate among auditioned audiobook voices. Kokoro now
  keeps a narrator consistent within each book part and cycles the four selected
  voices across parts; `--voice` remains the fixed-voice option. The book's
  listening instructions now explain the rotation and override.
- Verification: `scripts/generate_audiobook_test.py`, audiobook CLI voice listing,
  dry-run manifest checks, and `scripts/check_book.py`.

### Go-live runbook and strategy reconciliation (2026-10-05 UTC)

- Trigger: user request to make the `/go-live` skill use the new Go-Live Package
  as its strategy source. Synced both skill copies to the package's locked
  decisions and the state script: `chrisliebert/native-gui-rs` stays private and is not
  renamed; public repos use a selected org; the package is lab-only; the license
  decision gates the first public snapshot; announcement publication follows the
  crates.io release.
- Corrected the package's conflicting cutover, repo-name, licensing, and
  announcement instructions. Chapter 35 now distinguishes the go-live plan from
  the five-year roadmaps and points to the detected status script; its ledger is
  refreshed to 7.6 pages.
- Verification: `check_all.py`, book check, skill parity, go-live status
  self-test, and relative-link audit.

### Documentation plan relocation (2026-10-05 UTC)

- Trigger: user request to reconcile the root `plan/` documents into the
  organized documentation tree. Moved completed file-manager sprint plans and
  the superseded matrix implementation plan into `docs/archive/`, retargeted
  active and review-record references to their canonical or archived locations,
  and updated the book's source map and matrix guidance.
- Updated the matrix-related chapters and appendices; the edits do not change
  their rounded page counts.
- Verification: `python scripts/check_book.py --pages` (0 issues), skill parity
  check (0 issues), `git diff --check`, and a live-reference scan.

### GTK native E2E lane resynchronization (2026-10-05 UTC)

- Trigger: B-911 after the B-909 adapter repairs and B-918 facade GTK dependency
  wiring. Chapter 24 now records bounded GTK signal/live-readback evidence rather
  than the stale pre-split test command, and explains the one-thread fixture.
- Updated `part-4-quality/ch-24-test-matrix.md`; synchronized the testing matrix,
  E2E design, roadmap, guide and CL-031 with the explicit GTK CI/MCP command.
  The chapter growth is below half a page, so its rounded page ledger is unchanged.
- Verification: WSL Ubuntu-24.04/GTK 4.14.5/Xvfb contract passed with
  `e2e_native_actions_use_signals_and_live_readback: passed` and
  `gtk_native_contracts ... ok`; the MCP command regression test passed.

### Dev-cycle Phase 10: final blocker-resolution pass (2026-10-05 UTC)

- Trigger: the composite `dev-cycle` ended each run by *listing* blockers it could
  have resolved itself. A real run exposed three distinct classes being missed: a
  row blocked on an undocumented VS Code hook contract (resolvable from the
  official reference), a row whose cited dependency (`B-757`) had long been
  closed and archived (stale), and a verification gate requiring `cargo-hack`,
  which was simply not installed (missing tooling).
- Added **Phase 10 — Fix blockers** to `.agents/skills/dev-cycle/SKILL.md`
  (mirrored to `.github/skills/`, both trees byte-identical): enumerate every
  recorded blocker, classify it as resolvable / stale / host-gated / external,
  fix the fixable ones one at a time under the normal claim protocol, never edit a
  row another live session holds, and report the residue with its closing host or
  CI lane. Phase 9 is now re-examination only; the final report follows Phase 10
  and gains a **Blockers** entry. Two quality gates cover the pass.
- Synchronized the front matter, flow diagram, phase-control list (`skip
  blockers`), the maintainer guide phase table (`docs/guides/dev-cycle.md`) and
  `AGENTS.md`.
- Verification: `python scripts/check_skill_parity.py` 0 issues and the two trees
  hash-identical, `python scripts/check_all.py` 22/22, `check_book.py` clean.

### Workspace-split path migration (2026-10-04 UTC)

- Trigger: B-829 split the former flat single-crate layout into a Cargo multi-crate workspace
  (`crates/native-gui`, `crates/native-gui-core`, `crates/native-gui-gtk`, `crates/native-gui-win32`,
  `crates/native-gui-cocoa`, `crates/native-gui-mock`, `apps/*`, `tools/*`), but the book still
  referenced pre-split single-crate paths, so its traceability chain no longer
  resolved (B-860).
- Re-pointed every source reference in `book/` to the crate layout: `meta/SOURCES.md`
  (all rows plus the high-traffic table), `part-1-foundations/ch-04-architecture.md`
  (topology rewritten for the facade + core + per-platform crates + apps/tools),
  and every chapter/appendix/meta file that named a pre-split path. Refreshed
  `meta/OUTLINE.md` page counts and this entry.
- Verification: `python scripts/check_book.py` (0 issues), `python scripts/check_book.py --pages`,
  `python scripts/check_mojibake.py`, and a recursive sweep confirming zero pre-split
  path references remain in `book/`.

### Hygiene entry point (2026-10-03 UTC)

- Trigger: nine fast checkers across `scripts/`, each its own CI step, with no
  single local entry point for humans or agents.
- Added `scripts/check_all.py` (+ fixture tests) with `--list`/`--only`/
  `--self-test`/`--json`, and exposed it as the `hygiene_all` MCP lane. Its first
  run found three committed mock examples missing from the mock runner list
  (B-855, fixed), a red CI gate nobody had run locally.
- Verification: `check_all.py` 16/16, `check_example_coverage.py` 0 issues,
  `cargo check --examples`, `cargo test -p native-gui-mcp`, and `git diff --check` pass.

### Custom-agent and instruction lint (2026-10-03 UTC)

- Trigger: custom agents and always-on instructions had no validator, so a blank
  agent `description` or an absolute `file:///` link could land unnoticed.
- Added `scripts/check_agent_customization.py` with fixture tests, CI wiring, and
  an MCP lane; also fixed the MCP `script_test:` lane, which built the broken
  command `python scripts <file>` instead of `python scripts/<file>`.
- Verification: customization lint and its 12 fixture tests, skill parity,
  `cargo test -p native-gui-mcp`, book/backlog/mojibake checks, and `git diff --check` pass.

### Skill-tree parity (2026-10-03 UTC)

- Trigger: `.agents/skills/` (runtime-discovered) and `.github/skills/` had
  drifted; the stale `add-widget` copy described `DatePicker` as `gtk::Entry`
  while the code implements a `GtkMenuButton` + popover `GtkCalendar` (B-351).
- Normalized both trees, added the missing `phd-review` mirror, and added
  `scripts/check_skill_parity.py` with fixture tests, CI wiring, and an MCP lane.
  Updated Chapter 34 and its source row.
- Verification: `python scripts/check_skill_parity.py` and its fixture suite,
  `cargo test -p native-gui-mcp`, book/backlog/mojibake checks, and `git diff --check` pass.

### MCP E2E verification lanes (2026-10-03 UTC)

- Trigger: `native-gui-mcp` had no lane that ran the opt-in `e2e` feature, and
  `verification_plan` routed `crates/native-gui-mock/src/e2e/**`/`crates/native-gui/tests/e2e_gallery_scenarios.rs` only to generic
  lanes; a path whose lanes an earlier path already covered was also
  misreported as needing no lanes.
- Added `e2e_lib_tests`, `e2e_reference_suites`, `e2e_examples_check`, and the
  Linux-only `gtk_e2e_contract` lanes plus routing rules in
  `tools/mcp/src/verify.rs`; updated Chapter 24, the source map, `tools/mcp/README.md`,
  and `docs/quality/testing-matrix.md`.
- Verification: `cargo test -p native-gui-mcp`, the new e2e lanes, `cargo check
  --examples`, backlog/book/mojibake checks, and `git diff --check` pass.

### Label alignment and wrapping (2026-10-03 UTC)

- Trigger: source change adding shared `LabelAlignment` and `LabelWrap` setters
  with Mock, GTK4, and Win32 mappings; Cocoa remains explicitly unsupported.
- Updated Chapters 5, 7, 17, 19, 20, and 25, the source map, and page estimates.
  Chapter 19 now maps the portable measured-wrapping helper.
- Verification: `cargo test --workspace`, `cargo test --examples`, default and
  GTK example checks, Win32 library and `functional_flow` cross-target checks,
  focused GTK Xvfb test, Mock Example Browser walkthrough, book/claim/example
  coverage/mojibake checks, and `git diff --check` pass. The complete GTK library
  suite was attempted serially but remains blocked by the test harness trying to
  initialize GTK from different test threads.

### Rolling backlog dispatch (2026-10-03 UTC)

- Trigger: make `/dispatch-wave` refill freed lanes with newly added and unblocked
  backlog rows until no host-dispatchable work remains.
- Updated both host skill variants and lane briefs, preserved `/dev-cycle`'s
  between-wave gates through explicit `single-batch` mode, and documented scope
  reservations and final-rescan completion in Chapter 34 and the maintainer guide.
  Refreshed Chapter 34's source map and page estimate in the outline.
- Verification: book hygiene and page measurement, documentation encoding,
  mirrored scheduler/brief consistency, and working-tree/staged whitespace checks.
  No live agents were dispatched for this documentation-only workflow change.

### GTK4 menu bar theme selector (2026-10-03 UTC)

- Trigger: File Manager screenshot showed the GTK menu strip using the desktop
  theme instead of the application's theme.
- Targeted the `GtkPopoverMenuBar` `menubar` CSS node and documented the GTK
  selector detail in Chapter 20.
- Verification: GTK example check, focused menu-theme test, File Manager Xvfb
  smoke, book hygiene, and `git diff --check` pass. The broader GTK test suite
  fails in this host's test harness because GTK initialization is attempted
  from multiple test threads; the all-target test run also fails to compile an
  unrelated fixture that does not cover `LabelAlignment` and `LabelWrap`.

### Keyed-row viewport end detection (2026-10-03 UTC)

- Trigger: B-737, the log-viewer prerequisite for observing whether a row
  viewport is at its end and reporting failed anchor restoration.
- Added `Backend::rows_end_visible` implementations and Mock fixtures; keyed
  updates now return restoration errors. Updated Chapters 13 and 17, the widget
  reference, and the source map.
- Verification: `cargo test --lib` (326 passed), `cargo test --test keyed_rows`
  (2 passed), GTK keyed-row Xvfb test (1 passed), default examples, GTK library
  and examples checks, Win32 cross-target library check, book/backlog checks,
  and `git diff --check` pass. Full `cargo test` is currently blocked by the
  separate B-805 `functional_flow::setter_for` match gap; the current Cocoa
  cross-target build is blocked by separate in-progress Cocoa and icon-role
  changes.

### File Manager dialog geometry after layout (2026-10-03 UTC)

- Trigger: `cargo test --examples` found message lines collapsing to zero size
  after the dialog's root layout pass.
- Reapplied each wrapped message line's explicit size and position after layout
  computation; fixed Paint text gesture tracking and monospace family matching
  exposed by the same example-suite run; clarified Chapter 11 and Chapter 30.
- Verification: focused file-manager and Paint tests, GTK toolbar regression,
  and book hygiene checks pass.

### Getting started with the Example Browser (2026-10-03 UTC)

- Trigger: make the existing Example Browser easy to find and run from the
  getting-started documentation.
- Added a prominent command and host-backend guidance to the docs hub, linked
  it from the README opening, and pointed Appendix E to the new entry point.
- Verification: `python scripts/check_book.py`; confirmed the documented
  Example Browser command and backend feature names against
  `examples/gui_example_browser.rs`.

### Controls Lab catalog parity (2026-10-03 UTC)

- Trigger: `cargo test --examples` found that the Controls Lab catalog omitted
  the portable `Calendar` widget.
- Added Calendar to the shared catalog and made the summary-count assertion
  derive from the catalog length. Updated Chapter 24 and its source map.
- Verification: the focused Controls Lab tests and book hygiene checks pass.

### Canonical Native GUI naming and crate paths (2026-10-03 UTC)

- Trigger: B-768, repository-wide legacy-branding cleanup.
- Updated the current front matter, terminology guide, glossary, and chapters
  across Parts I–V to use Native GUI/`Native GUI`; retained dated review evidence,
  migration-history notes, and the existing GitHub repository destination.
- Verification: `python scripts/check_book.py` passed with 0 issues.

### Unified brand mark (2026-10-03 UTC)

- Trigger: user request to use the README mark for all logo, mark, and Example
  Browser assets.
- Standardized the SVG variants and 96px Example Browser PNG on the README's
  gear-window artwork. Updated brand guidance, Chapter 12, its source map, and
  the outline page estimate.
- Verification: SVG copies match the canonical mark; the browser PNG matches
  a fresh render; `scripts/check_book.py` reports 0 issues.

### Capability-gated native E2E adapters (2026-10-03 UTC)

- Trigger: B-756, initial native-input contract and explicit fidelity refusal.
- Updated Chapters 4/24, source mappings, roadmap and matrix for GTK native
  click/type/check/readback evidence and compile-only Win32 button activation.
  Hardware input, additional actions/readiness, captures and watchdog remain
  explicitly gated.
- Verification: isolated GTK E2E fixture under Xvfb, Mock E2E regressions,
  and Win32 cross-target library check passed; full closeout recorded in B-756.

### Initial Mock-only E2E driver core (2026-10-03 UTC)

- Trigger: B-755, the first implementation child of the Native GUI-e2e epic.
- Updated Chapters 4 and 24 and their source map for the opt-in `e2e` feature,
  Mock-only locators/actions, and the limits on native evidence.
- Verification: focused E2E tests and feature-enabled example compilation
  passed; broader test-matrix checks recorded with B-755.

### Spreadsheet selection and tabular clipboard copy (2026-10-03 UTC)

- Trigger: B-814, user-requested cell/range selection status and table-format copy.
- Updated Chapter 13 and its source map for the shared spreadsheet shell,
  persistent address/count line, quoted TSV copy, and GTK/Win32 mouse gestures.
  Cocoa remains a visibly labeled whole-row fallback (B-818).
- Verification: Mock regression suite and spreadsheet event tests passed;
  GTK Xvfb/xdotool mouse and exact clipboard test passed; default/GTK examples
  and Win32 cross-target spreadsheet/library checks passed. Book hygiene checked.

### Native close-guard parity for CSV editor flows (2026-10-03 UTC)

- Trigger: B-704 exposed that the GTK and Cocoa lanes could not protect dirty
  editor state on window close.
- Implemented GTK `close-request` interception and Cocoa
  `windowShouldClose:`/`CloseRequested` translation; updated the Cocoa platform
  mapping and Chapters 11/13 to distinguish shared close behavior from
  unverified native runtime evidence.
- Verification: GTK close-guard selector test under Xvfb and CSV Workbench GTK
  smoke launch passed; Cocoa library, test, and CSV example cross-target checks
  passed after the delegate change. These checks do not replace live Cocoa
  runtime verification.

### GTK Task Board layout and entry echo (2026-10-03 UTC)

- Trigger: B-809, a user-reported broken GTK4 Task Board where typed text
  arrived reversed.
- No chapter prose changed. The fixes are inside the GTK/Win32 backends:
  unchanged-text `set_text` guard, leaf `natural_size`, and `NON_UNIQUE`
  application flags. They also add a default-no-op `Backend::apply_flow_padding`
  hook. The layout chapters' description of flex-driven sizing stays accurate.
- Verification: GTK nextest under Xvfb (607/608; one pre-existing toolbar icon
  failure), Mock nextest 531/531, `cargo check --examples` with and without
  `gtk-backend`.

### CSV editor shell and example pair (2026-10-03 UTC)

- Trigger: B-704, the keyboard-first CSV editor shell.
- Updated Chapter 13 and its source mapping for the new GUI/Mock workbench,
  bounded import preview and paging, cell editing/history, and TSV clipboard
  actions. The chapter records that synchronous indexing, missing save/query
  workflows, and native runtime evidence remain open.
- Verification: focused CSV tests, `cargo check --examples`,
  `cargo check --examples --features gtk-backend`, the Mock walkthrough,
  `check_example_coverage.py`, backlog validation, and `check_book.py --pages`
  passed. A whole-workspace format check still reports unrelated concurrent
  formatting differences; the CSV storage file is formatted separately.

### CSV editor interaction core (2026-10-03 UTC)

- Trigger: B-704, the keyboard-first CSV grid/editor phase.
- Updated `part-2-building-applications/ch-13-data-widgets.md` with the bounded
  keyboard-navigation and TSV clipboard core, explicitly noting that the native
  editor shell and asynchronous large-file grid access remain unfinished.
- Verification: `cargo test --test csv_interaction --test csv_document` and
  `cargo test` passed; `cargo check --examples`, focused strict Clippy, and
  `python scripts/check_book.py --pages` passed (0 issues).

### Example Browser and GTK list/background fixes (2026-10-03 UTC)

- Trigger: new `gui_example_browser`/`mock_example_browser` pair plus two GTK
  library fixes in `crates/native-gui-gtk/src/lib.rs` (container background CSS,
  `ListView` single-click activation).
- Updated `part-3-backends/ch-20-gtk-backend.md` (activation and background
  notes), `part-4-quality/ch-24-test-matrix.md` (app pair table), and
  `part-4-quality/ch-25-screenshots-visual-qa.md` (gallery consumers table);
  added the example files to `meta/SOURCES.md`.
- Verification: `python scripts/check_book.py`; `cargo run --example
  mock_example_browser` (29 checks PASS).

### CSV document model (2026-10-03 UTC)

- Trigger: B-703, the CSV editor's stable-identity and transactional-history
  phase.
- Updated `part-2-building-applications/ch-16-persistence-settings.md` to
  describe the immutable disk-backed source, edited-cell overlay, all-or-nothing
  transactions, grouped undo/redo, and remaining native-editor/save/performance
  gates. Added the new test and module paths to the chapter source list.
- Verification: `cargo test --test csv_document` passed (4 tests); full suite,
  default and GTK examples, and `python scripts/check_book.py` passed.

### Mobile-reference removal (2026-10-03 UTC)

- Trigger: user request to remove all mobile/Android/iOS/tablet references from the
  repository, since Native GUI targets desktop applications only (no mobile backend ever
  existed in the crate layout). This completed a prior "permanent mobile cancellation" pass that
  had left "permanently excluded" framing in place instead of removing it.
- Updated book chapters: `ch-01-why-native.md`, `ch-02-rust-gui-landscape.md`,
  `ch-07-app-bootstrap-and-routing.md`, `ch-15-background-work.md`,
  `ch-24-test-matrix.md`, `ch-25-screenshots-visual-qa.md`, `ch-35-road-ahead.md`
  (rewrote the "why mobile is permanently excluded" section into "Desktop
  priorities"), `part-6-contributing-and-future/00-part-intro.md`, and
  `appendices/ap-c-feature-platform-matrix.md`; refreshed affected chapter page
  counts in `OUTLINE.md`.
- Also removed mobile references across root docs (`README.md`, `AGENTS.md`,
  `prd.md`, `CHANGELOG.md`), `docs/quality/*`, `docs/roadmaps/*` (heaviest edit:
  `five-year-concurrent-execution-plan.md` dropped its mobile workstream lanes and
  capacity slots), `docs/decisions/cap-019-pen-touch-input-contract.md` (rewritten to
  drop the retired mobile design-doc cross-references), `docs/business/*`,
  `docs/audits/*` and `blog/posts/*`; removed claim `CL-005` from
  `docs/quality/claim-evidence-ledger.md`; deleted the obsolete
  `docs/platforms/mobile-platform-five-year-plan.md`,
  `scripts/find_mobile.py`, and `scripts/capture_mobile_screenshots.sh`.
- Left untouched: historical/archival records (`docs/archive/backlog-archive.md`,
  this log, review closing-remarks quotes documenting past reviewer findings)
  and third-party/market-context mentions (`Cargo.lock`/generated schema files,
  `docs/business/customer-validation-study.md`,
  `docs/business/monetization-market-research.md`).
- Verification: `cargo test` (all suites pass), `cargo check --examples` (clean),
  `python scripts/check_book.py --pages` (0 issues, 372.8 pp total), `python
  scripts/check_claims.py` (28 claims, 0 issues), `python scripts/check_mojibake.py`
  (256 files, 0 issues), `python scripts/check_backlog.py` (153 rows, 0 issues),
  `git diff --check` (clean).

### Task Board drag and drop and GTK selection highlight (2026-10-03 UTC)

- Trigger: B-811. `gui_todo_board` gained cross-column and in-column drag and
  drop. The GTK `set_row_drag` controllers now pick the row under the pointer
  and add a list-level drop target. List background CSS no longer hides
  `row:selected`.
- Updated `part-3-backends/ch-20-gtk-backend.md` (a row-drag and selection
  paragraph after the signal table).
- Verification: `python scripts/check_book.py`; `cargo run --example
  mock_todo_board` (PASS).

### Resize guidelines, `Ui::set_min_size`, Ui-driven example loop (2026-10-03 UTC)

- Trigger: B-819. Most `gui_*` examples ignored window resizes. Three causes:
  they had no layout root, they pinned panes with `set_size`, and
  `run_event_loop` dropped the `Ui`. Added `Ui::set_min_size`. Layout roots
  now flush pending invalidations before each event poll. The guidelines
  live in `docs/guides/resize-guidelines.md`, and
  `scripts/audit_example_resize.py` audits them.
- Updated `part-2-building-applications/ch-08-state-lifecycle-layout.md`
  (paragraph after the `set_flex_grow` one).
- Verification: `python scripts/check_book.py`; `cargo test --lib`.

### Photo gallery resize re-layout and `Ui::set_flex_grow` (2026-10-03 UTC)

- Trigger: B-810. `gui_photo_gallery` ignored window resizes because every
  pane was `set_size`-pinned. The new imperative `Ui::set_flex_grow` lets
  pinned panes absorb spare space; the gallery re-fits its thumbnail grid to
  the live viewport and its inspector follows the content-row height.
- Updated `part-2-building-applications/ch-08-state-lifecycle-layout.md` (the
  `flex_grow` paragraph now covers `ui.set_flex_grow`).
- Verification: `python scripts/check_book.py`; `cargo test --example
  mock_photo_gallery` (110 passed); GTK Xvfb resize run at 1100x740,
  1800x1000 and 1000x650.

- 2026-10-03 (B-831, lean plan D4/D7): `part-2-building-applications/ch-12-themes-styling-artprov.md`
  now covers `Theme::high_contrast` / `HighContrastPreset`, which were salvaged from the
  deleted, never-compiled `theme_listener.rs` module. It points to B-832 for OS high-contrast
  detection. Verification: `cargo test --lib` (338 passed), `python scripts/check_book.py`.

### `NATIVE_GUI_*` window-property prefix correction (2026-10-04 UTC)

- Trigger: B-867. The Win32 backend has always installed and consumed window
  properties under the `NATIVE_GUI_*` prefix (all 26 distinct names verified in
  `crates/native-gui-win32/src/lib.rs`); live documentation still named them `NGRS_*`.
  Corrected the window-property names only (no prose or claim changes) in
  `part-2-building-applications/ch-12-themes-styling-artprov.md` (1) and
  `part-3-backends/ch-19-win32-backend.md` (9). Environment variables
  (`NATIVE_GUI_GALLERY_FOLDER`, `NATIVE_GUI_PAINT_SELF_DEMO`, …) are unaffected.
- Word/page counts unchanged: `book/meta/OUTLINE.md` already records
  114,152 words ≈ 380.5 pages, which `python scripts/check_book.py --pages`
  reproduces exactly.
- Verification: `python scripts/check_book.py` (0 issues).

### Content-loss guard coverage (2026-10-04 UTC, dev-cycle iteration 1)

- Trigger: the iteration-1 P0 (B-884). Commit `9c14dea` deleted the WYSIWYG
  builder and two of its examples and replaced them with plausible refactor
  prose; `scripts/check_corruption.py` reported "OK" because the replacements
  used none of its placeholder idioms. B-888 added
  `scripts/check_content_shrink.py` (a content-mass shrink guard, with
  `scripts/content-shrink-allowlist.txt` recording triaged history, its own
  fixtures, and wiring into `check_all.py` and the CI hygiene job); B-887 added
  the `apps/native-gui-builder` CI check step that the gutted crate had slipped past.
- `part-6-contributing-and-future/ch-34-working-in-the-repo.md` now describes
  both guards and the P0 repair rule (read the good bytes from the
  pre-corruption revision, never patch the stub); the chapter-34 row in
  `book/meta/SOURCES.md` lists `scripts/check_corruption.py` and
  `scripts/check_content_shrink.py`.
- Verification: `python scripts/check_book.py` (0 issues);
  `python scripts/check_all.py` (20/20 checks).

### Chapter 32 restored (2026-10-05 UTC, dev-cycle iteration 2 / B-885)

- Trigger: B-885, the residual half of the `9c14dea` gutting that B-884 repaired
  for code but had to leave alone because a concurrent session owned uncommitted
  `book/**` edits. The operator's commit `f6f936e` committed that edit, releasing
  the blocker, so `part-5-case-studies/ch-32-wysiwyg-builder.md` is restored
  byte-exact from `842cd91` (= `9c14dea^`): 49 lines back to 385. No content was
  written to replace it - the stub's claim that the WYSIWYG core had moved into a
  reusable `native_gui_builder` library described a commit that deleted the code rather
  than moving it (see B-886 for the extraction that was actually intended).
- `book/meta/OUTLINE.md` re-measured: 55 files, **114,266 words ≈ 380.9 pages**
  (was recorded as 114,152 / 380.5). Section rows refreshed to the measured
  figures; the deltas are the restored chapter plus this cycle's chapter-34
  paragraph on the two corruption guards.
- Verification: `python scripts/check_book.py` (0 issues); `--pages` reproduces
  380.9 pp; `python scripts/check_mojibake.py` 270 files clean.

### Containment for content destruction (2026-10-05 UTC, dev-cycle iteration 3 / B-895)

- Trigger: the 2026-10-05 incidents, in which one live session gutted the
  WYSIWYG builder, the CSV editor, the paint application and the
  claim-evidence ledger across six commits and overwrote a manual restore within
  30 seconds. The cycle's repair recipe was prose, so every restore had to be
  re-derived from `git log --numstat` under time pressure.
- Chapter 34's hygiene section now names `scripts/recover_worktree.py` - the
  tool that performs the repair the guards describe - and states the containment
  rule the incidents forced: when damage is still being produced by a live
  session, probe for liveness, never trade blows, record a `P0` with the exact
  restore command, escalate, and repair once the writer is quiet. The
  chapter-34 row in `book/meta/SOURCES.md` lists the new script.
- `book/meta/OUTLINE.md` re-measured: 55 files, **114,334 words ≈ 381.1 pages**
  (Part VI 15.9 pp, from the expanded chapter 34).
- Verification: `python scripts/check_book.py` (0 issues); `--pages` reproduces
  381.1 pp; `python scripts/check_mojibake.py` 272 files clean;
  `python scripts/check_all.py` 21/21.

### WYSIWYG core extraction completes (2026-10-05 UTC, wave 25 / B-886)

- Trigger: B-886 completed - the editor core is now the reusable `native_gui_builder` library
  (`apps/native-gui-builder/src/wysiwyg/`), examples and tests are thin consumers, and the retired
  `examples/common/wysiwyg_editor/` tree is gone. The book still described the old layout.
- Chapter 32's layer map now points at `apps/native-gui-builder/src/wysiwyg/` and calls it the reusable
  library; the responsive-reflow section references the library path and
  `native_gui_builder::wysiwyg::layout`. Chapter 14's canvas note, the chapter-32 row in
  `book/meta/SOURCES.md`, the editor design doc, the tutorial's loading sample (now
  `use native_gui_builder::wysiwyg::json;` with the path-dependency note), the fuzzing audit and the
  five-year plan were retargeted; a dated `Landed 2026-09-24` roadmap record keeps its
  historical path on purpose.
- Verification: `python scripts/check_book.py` (0 issues); `python scripts/check_mojibake.py`
  (278 files clean); `python scripts/check_all.py` 22/22.

### Root image cleanup (2026-10-05 UTC)

- Trigger: repository-root tidy-up. Seventeen orphaned Win32 capture-debugging
  PNGs (`test_*.png`, produced 2026-10-03 around the B-577 capture work and the
  B-704 CSV-editor commits and referenced by nothing) and two byte-identical
  copies of the brand artwork (`logo.svg`, `mark.svg`) were relocated from the
  repository root into `docs/archive/root-cleanup-2026-10/`; the canonical
  artwork stays in `docs/screenshots/brand/`.
- The chapter-12 row in `book/meta/SOURCES.md` now lists only the canonical
  brand paths, and `docs/archive/README.md` indexes the new folder. Meta-only
  change: book word/page counts are unaffected.
- Verification: `python scripts/check_book.py` (0 issues);
  `python scripts/check_mojibake.py` (282 files clean);
  `python scripts/check_corruption.py` OK; `python scripts/check_content_shrink.py`
  OK.

### Capture-lane repair and lane-count resync (2026-10-05 UTC)

- Trigger: gallery review (B-965/B-966). Three capture scripts resolved examples
  under a top-level `examples/` path that no longer exists since the examples
  moved into the `native-gui-examples` workspace member, so the Linux and macOS lanes
  could not re-capture by category or by name; `docs/screenshots/manifest.json`,
  `docs/screenshot-gallery.md` and `docs/examples-index.md` had also fallen one
  example behind (`gui_tray_icon`, added by B-959), so `--verify` exited 1.
- Chapters touched: `part-4-quality/ch-24-test-matrix.md` (MATRIX-007's lane
  status now reads `L4` 56/73 captures, two unsupported and fifteen pending, and
  its command column keeps the shared example-root resolver semantics) and
  `part-3-backends/ch-21-cocoa-backend.md` (the 56-example claim is scoped to the
  73-example matrix and names the pending and unsupported cells).
- Meta-only resync: no chapter was added or removed, so word/page counts in
  `book/meta/OUTLINE.md` are unaffected and `book/meta/SOURCES.md` already maps
  both chapters to `docs/quality/testing-matrix.md`.
- Verification: `python scripts/check_book.py` (0 issues);
  `python scripts/update_screenshot_gallery.py --verify` (pass);
  `bash scripts/verify_screenshot_manifest.sh` (34 features validated);
  `python scripts/check_all.py` (23/23).

### Action showcase pilot (2026-10-07 UTC, B-1038)

- Chapters touched: `part-4-quality/ch-25-screenshots-visual-qa.md` gains
  "Action showcases: one capture per action" (tours, the Mock coverage and
  toolbar-twin checks, `NATIVE_GUI_SHOWCASE_STEP`, the `--showcase` macOS lane, the
  generated `docs/showcase/` pages, and the two defects the pilot surfaced), and
  its macOS capture bullet names `--showcase`.
- `book/meta/SOURCES.md` maps Chapter 25 to the showcase runner, both tours,
  `tests/showcase_tours.rs`, `docs/showcase/`, and `docs/screenshots/showcase.json`.
- Status discipline: only the macOS lane captures showcase steps today; GTK and
  Win32 showcase lanes are pending under B-1042, and the chapter says so.

### Host-service seam sync (2026-10-18 UTC, B-1207)

- Chapter 17 gains a platform note distinguishing the optional `AppHost`
  application-service seam from the rendering `Backend`: one wasm artifact,
  runtime host selection, local/BFF/MCP providers, and host results applied as
  commands on a later tick.
- `book/meta/SOURCES.md` maps Chapter 17 to `crates/native-gui-host/`,
  `crates/native-gui-web/src/host.rs`, `web/host.js`, and `HOST-001`.
- Status discipline: the `host` feature is opt-in and off by default; no MCP
  code is compiled into a standalone bundle. The library ships the browser
  adapter, not a hosted BFF or app-domain MCP server; those remain deployment
  choices.
- Verification: `python scripts/check_book.py` (0 issues).

### Layout cache and keyed-row copy audit (2026-10-18 UTC, PERF-008/PERF-009)

- Chapter 8 gains the "Unchanged passes are cached" contract bullet: root cache
  keyed by available space and revisions, the Window normalization value guard,
  the skipped geometry write-back on a hit, and the two pinned benchmark lanes
  (`flat_10k_full_pass` forces a relayout, `flat_10k_cached_pass` measures the
  hit).
- `book/meta/SOURCES.md` already maps Chapter 8 to `ui.rs` and the layout tree;
  no new source path is needed.
- Status discipline: the cached-pass figure (~0.12 µs at 10k nodes on the audit
  host) is a Mock-engine number, not a presented-frame or native-lane claim.
- Verification: `python scripts/check_book.py`.

### Split-pane divider tracking and event catalog parity (2026-10-24 UTC, B-1317/B-1318)

- Appendix B (`ap-b-event-catalog.md`) adds `UiEvent::SplitPaneMoved`: the first
  pane's extent along the split axis, the total extent across both panes, and the
  ratio derivation rules; summary table row synchronized with core `events.rs`.
- `crates/native-gui-mock/src/lib.rs` adds `MockBackend::inject_split_pane_moved`
  for deterministic headless testing of split divider relayout workflows.
- Status discipline: GTK4 and Mock backends implement divider tracking; native
  Win32 sash dragging and Cocoa `NSSplitViewDelegate` remain explicitly
  host-gated on Windows and macOS.
- Verification: `python scripts/check_book.py` (0 issues), `cargo test --test functional_flow` (58/58 passed).

### WebAssembly radio group mutual exclusion and container scoping (2026-10-24 UTC, B-1319)

- Chapter 41 (`ch-41-wasm-and-tui.md`) and Appendix C (`ap-c-feature-matrix.md`):
  documented semantic HTML5 projection calculus for checkable controls in `native-gui-web`.
  `WebBackend` maintains radio group membership tracking (`radio_groups` and `group_members`),
  scopes default radio button grouping to parent containers (`ng-radio-group-<parent_id>`) to
  prevent cross-container mutual exclusion collisions, and enforces mutual exclusion across
  `checked_states` and the browser DOM in `set_checked`.
- Verification: `python scripts/check_book.py` (0 issues), `cargo test -p native-gui-web` (44 lib + 10 integration passed), `bash scripts/test_web_backend.sh`.
## 2026-11-01 — sale polish PR

- Voice rewrite Ch.08, 12, 17, 21, 24 (stakes openers; agendas removed; narrative backlog IDs → Sources).
- Appendices H–J (solutions, cheat sheet, index); glossary expansion; media LFS scaffolding; EPUB/slim PDF tooling.


## 2026-11-12 — later-chapter voice and readability pass (author request)

- **Reason:** The author asked for the later chapters to sound less robotic, be a
  little more interesting, and avoid ultra-technical jargon so a motivated
  14-year-old can follow them. Voice/readability pass; no screenshots recaptured,
  no library code changed.
- **Files:** Part III intro and Chapters 17–23, 39, 41; Part IV intro and Chapters
  24–28, 38, 40; Part V intro and Chapters 29–33; Part VI intro and Chapters 34–35;
  Chapters 36–37; Chapter 8 (one stale file-name and notification correction);
  Appendix D (new "Plain-language terms" block); `meta/OUTLINE.md` page counts.
- **What changed:** every later chapter's "Engineering Reality" epigraph rewritten to
  describe the chapter's actual content in plain words; openings rewritten around a
  concrete situation; first-use plain-English explanations for trait, backend/lane,
  seam, headless, oracle, HWND, message, window procedure, subclassing, FFI, GObject,
  signal, main context, re-entrancy, Cocoa/AppKit, delegate, parity, capability, IME,
  Xvfb, MIME, WebAssembly, DOM, ANSI escapes, trust boundary, threat model, chrome,
  feature gate, PRD, and notarization; Summary bullets rewritten as plain sentences;
  narrative backlog IDs and wave numbers trimmed where they stood in for a story;
  leftover empty `()` citation stubs removed (Ch. 17, 21, 24).
- **Ch. 17:** the "Contract invariants" section (set-theory notation) replaced with
  plain promises, each tied to code.
- **Ch. 24:** the "Formal Invariants" section (formulas) replaced with five plain
  promises, each tied to its code path and test.
- **Prose corrected to match code at `764e8bac`:**
  - Ch. 17/18: timers are native on Win32, GTK4, and Cocoa, and window options are
    partly native (`window_capabilities()` per lane); only MIME drag sessions,
    RGBA image resources, and motion remain Mock-only. The prose said all were
    Mock-only.
  - Ch. 17: removed the claims that a failed call always leaves every widget
    untouched (`Ui::remove` keeps a retryable tail, not a full rollback) and that
    user closures cross the platform boundary (callbacks stay in `Ui`; only
    `wake_handle` crosses).
  - Ch. 19/22/37: the Win32 lane serves both MSAA (`IAccessible`) and a UI
    Automation root provider for backend-owned window classes; the prose said UIA
    was roadmap-only.
  - Ch. 20: the GTK backend source is `crates/native-gui-gtk/src/lib.rs`, not
    `linux_gtk.rs`; the backend does not integrate Libadwaita (epigraph claim
    removed).
  - Ch. 8: the GTK and Cocoa DPI paragraphs named non-existent files
    (`linux_gtk.rs`, `macos_cocoa.rs`) and a Cocoa notification the backend does not
    observe; Cocoa observes `NSApplicationDidChangeScreenParametersNotification`.
  - Ch. 22: CAP-005 display metrics are reported by all three desktop lanes, not
    Win32 only.
  - Ch. 27: the pitfalls fall into six groups, not five.
  - Ch. 29: rename does not check for an existing target name
    (`rename_selected` / `rename_path` call `Fs::rename` directly), so the "every
    policy in the core" claim gained an honesty note.
  - Ch. 36: removed the unsourced "15–30 MB" and "80–150 MB" size claims; the
    chapter now cites Chapter 26's measured bare-window figures.
  - Ch. 39: epigraph listed `GuiError` variants that do not exist
    (`WindowCreationFailed`, `BackendNotAvailable`).
  - Ch. 40: the Web lane does not check `isTrusted`, and the new interactive TUI
    renderer (`render_grid_ansi`) writes cell text without filtering control
    characters; both claims were rewritten with honesty notes and app-side
    guidance.
  - Ch. 41: documented the new interactive terminal building blocks
    (`new_interactive`, `feed_terminal_input`, `focus_next`/`focus_prev`, `resize`,
    `render_ansi`) with a note that `app::run` does not yet drive a live terminal;
    the Summary no longer calls the Web gallery complete (74 of 76).
  - Several epigraphs promised content the chapters do not contain (MSIX/AppImage,
    WinDbg/Valgrind-only debugging, mobile targets, LRU/EXIF, Electron "orders of
    magnitude", "zero regressions"); all were rewritten to match the chapter body.
- **Left alone:** Parts I–II except Chapter 8's correction; appendices other than D;
  existing `<!-- ANECDOTE -->` prompts for the author.
- **Verification:** `python scripts/check_all.py` (30/30), `python
  scripts/check_book.py` (0 issues), `git diff --check` clean; full PDF built with
  `scripts/build_book_pdf.py --strict` (no missing images, no Mermaid warnings). The
  renamed Chapter 8 and Chapter 39 diagrams were rendered to new cached SVGs; the
  old cached SVGs were left in place.
