# Book Figure Expansion Plan — Wave 2

**Status:** proposal (2026-09-19). Relates to the executed epic
`docs/prd-book-screenshot-integration.md` (B-416–B-426) and its still-open
items B-425 (Part VI + Appendix A atlas) and B-426 (ledger).

**Progress (2026-09-19, first slice).** W2-01–W2-05 are embedded: the preface
and all six part-intro heroes, the first Cocoa figures (Ch 21, labeled in
development), the Ch 6 GTK twin, and the Ch 22 parity additions. W2-04 landed as
a three-lane Checkbox figure (Win32 + GTK4 + macOS) plus TextInput and Tabs
pairs — a separate Button triptych was unnecessary, and the title-page brand
mark is deferred. Open: W2-06–W2-18 and the `figures/` generator.

The baseline epic grounded Parts I–V with roughly one figure per concept. This
plan covers the *next* wave: where additional screenshots and authored figures
add the most reader value now that four capture lanes plus the authored blog set
exist, and how to source, generate, and verify them without touching the
screenshot-gallery pipeline.

## 1. Baseline audit (2026-09-19)

- **49 figures across 26 files** — **44 are Win32 captures, 5 are GTK4, 0 are
  Cocoa or XFCE4**. The book still reads as a Windows book with a Linux sidebar.
- **Diagram-only chapters (no figure):** Ch 21 (Cocoa), Ch 23 (Porting),
  Ch 24 (Test Matrix), Ch 26 (Performance), Ch 33 (Webviews).
- **No visuals at all:** front matter (`front/00-title.md`, `01-preface.md`,
  `02-reading-paths.md`), all six part intros, Ch 18 (Mock), **Ch 27
  (Pitfalls)**, Ch 34, Ch 35, and Appendices A–F.
- **Capture inventory available for reuse:**
  - `windows/` — 44 widget cells + 10 apps (⚠ stale until B-460 re-baseline);
  - `linux/` — 47 widget cells + 9 apps (headless WSL/Xvfb lane);
  - `linux-xfce4/` — 31 widget cells + 9 apps (live desktop lane, B-474);
  - `macos/` — 27 widget cells + 4 apps (18 invalid cells quarantined under
    B-480; treat as *In Development*);
  - `blog/` — 5 authored cards (the only non-raw-lane art today).
- **Rules already in force:** `book/meta/STYLE.md` (relative paths, alt text,
  italic `*Figure X.Y: …*` captions, honesty about platform/maturity);
  `scripts/check_book.py` validates that image paths resolve but does **not**
  enforce caption format, numbering, or the GH-072 <300 KB budget.

## 2. Principles

1. **Reuse before capture.** Prefer existing lane cells; capture only when the
   shot genuinely does not exist (dark theme, derived crops).
2. **One figure per claim.** No decorative repetition of the same app across
   parts; keep hero assignments distinct.
3. **Figures must teach.** Prefer pairs, triptychs, crops, and annotated
   callouts over dropping another raw window tile into prose.
4. **Honesty.** Every caption names the platform; Cocoa figures carry an
   *In Development* callout until the lane's live smoke lands.
5. **Derived art is generated, never hand-edited.** Book-owned art lives in a
   new `docs/screenshots/figures/` directory, produced by
   `scripts/make_book_figures.py` from the committed lane captures.
6. **Keep the gallery pipeline untouched.** Lane directories remain the
   manifest/gallery's territory; `figures/` is book-owned output (the same
   relationship `blog/` has today).
7. **Coordination.** Respect claimed rows (B-424, Part V is in flight); never
   embed a cell that an open defect row owns (B-477 `spin_box`; quarantined
   macOS frames).

## 3. Where figures add the most value

### Tier 1 — reuse only (no new captures)

| # | Target | Figure | Source |
|---|---|---|---|
| W2-01 | `front/01-preface.md` (plus brand mark on `front/00-title.md`) | Suite hero: the five-app composition | `blog/desktop-composition.png` |
| W2-02 | all six `part-*/00-part-intro.md` | One hero each (assigned so no two parts repeat): Part I `blog/native-window.png`; Part II `windows/apps/gui_controls_lab.png`; Part III the three-lane Button triptych (W2-04); Part IV `blog/data-grid.png`; Part V `windows/apps/gui_todo_board.png`; Part VI `blog/widget-vocabulary.png` | existing |
| W2-03 | Ch 21 (Cocoa) | First real AppKit captures: `gui_widget_button` + `gui_notepad`, captioned *In Development (Cocoa)* | `macos/widgets/`, `macos/apps/` |
| W2-04 | Ch 22 (Parity) | Extend the two existing pairs (Button, Slider) with **Checkbox, TextInput, Tabs**; add a Win32 + GTK4 + macOS (labeled) triptych for Button | `windows/widgets/`, `linux/widgets/`, `macos/widgets/` |
| W2-05 | Ch 6 | "One app, two toolkits": GTK4 Notepad directly under the Win32 figure | `linux/apps/gui_notepad.png` |
| W2-06 | Ch 11 | GTK4 dialogs: message dialog + file chooser beside the Win32 pair | `linux/widgets/gui_widget_alert_dialog.png`, `gui_widget_file_chooser_dialog.png` |
| W2-07 | Ch 10 | GTK4 toolbar (B-435 composition) beside the Win32 toolbar | `linux/widgets/gui_widget_toolbar.png` |
| W2-08 | Ch 28 | GTK4 accessibility inspector beside the Win32 readout | `linux/widgets/gui_access.png` |
| W2-09 | Ch 13 | GTK4 DataGrid + TreeView pair for the data chapter | `linux/widgets/gui_widget_data_grid.png`, `gui_widget_tree_view.png` |
| W2-10 | Appendix A (refines B-425) | **Visual atlas**: one compact row per `WidgetKind` with Win32 + GTK4 thumbnails (macOS where valid, labeled). Keep the existing API table; append a visual section, or six grouped montages produced by the generator | all lanes |

*Part V note:* B-424 is claimed for Ch 29–33. Propose GTK4 counterparts for the
four app case studies as a follow-up child row **after** B-424 closes; do not
edit those chapters now.

### Tier 2 — small new captures on the Linux lane (feasible on this host)

| # | Target | Figure | Plan |
|---|---|---|---|
| W2-11 | Ch 12 (+ Ch 22) | Dark theme: `GTK_THEME=Adwaita:dark` capture of `gui_widget_theme` → `figures/theme-dark-gtk.png` | re-run `scripts/capture_linux_screenshots.sh` with the env override, output to `figures/` |
| W2-12 | Ch 9 | Focus-ring close-ups (crop/zoom of `gui_taborder`, `gui_keyboard`) | derived crop via the generator |
| W2-13 | Ch 14 | Canvas close-ups (paint stroke detail, Vulkan cube) | derived crop |
| W2-14 | Ch 25 | One gallery-matrix row as a figure: five lanes × `gui_widget_button` montage | derived montage |

### Tier 3 — authored teaching figures

| # | Target | Figure | Plan |
|---|---|---|---|
| W2-15 | Ch 8, **Ch 27** | Annotated layout figures with callouts (cross-axis fill, shrink, clipping) on real captures | generator annotations first; optionally a `gui_layout_pitfalls` demo pair later. Ch 27 is the biggest pedagogical gap in the book |
| W2-16 | Ch 5 | Visual taxonomy poster: labeled montage grouping all kinds by role (containers, inputs, data, dialogs) | derived montage; complements W2-10 without duplicating it |
| W2-17 | Ch 26 | Benchmark charts (startup, memory, binary size) | scripted charts from the committed benchmark data (`docs/benchmarks/`, `docs/benchmark-results.md`) so they never drift |
| W2-18 | Ch 33 | Webview vs native comparative figure | **stretch**: needs a Tauri baseline capture (`scripts/benchmarks/apps/tauri-min`) plus the existing memory numbers |

### Not recommended

- Terminal screenshots in Ch 18/24 — use fenced code blocks (exact, drift-free).
- Per-widget screenshot walls in Ch 5/13 — the atlas and montages own that job.
- Mockups or placeholders for planned lanes (mobile, Cocoa toolbar) — honesty
  rule; show only real captures with status labels.
- GIFs/video — out of scope by the PRD.
- Any figure built from a defective or quarantined cell.

## 4. Tooling and verification

1. **`scripts/make_book_figures.py`** (Pillow; ImageMagick is not installed on
   the current host): generates `docs/screenshots/figures/` — `crops/`,
   `montages/`, `annotations/`, `charts/` — plus `figures/manifest.json`
   recording each output's inputs (path + blob hash) for reproducibility.
   `--verify` must re-render and diff; fail on drift.
2. **`scripts/check_book.py` upgrade:** require an italic caption line after
   every image (`*Figure N.M: …`), enforce per-chapter numbering order, enforce
   the 300 KB budget, and verify `figures/` assets are tracked. Extend the
   self-test fixtures for each new failure class (the PRD's gate 4 is currently
   unenforced).
3. **`docs/README.md`:** add `screenshots/figures/` to the visual-assets layout
   and state that it is book-owned authored output, outside the
   manifest/gallery pipeline.
4. **Ledger:** after each batch, `check_book.py --pages`, refresh
   `book/meta/OUTLINE.md`, append to `book/meta/polish-log.md` (folds into
   B-426).

## 5. Dependencies and sequencing

- **B-460 (Windows lane re-baseline) first.** Every committed Windows cell
  predates the B-456 layout fix, so any *new* Windows figure would freeze stale
  rendering into the book.
- **macOS:** use only the current 31 valid cells and keep macOS figures few
  until the B-480 re-capture wave settles; always label *In Development*.
- **B-424 claimed:** Part V additions (W2-05 is Part II and safe) wait for it to
  close. **B-425 open:** W2-10 should either claim B-425 with this spec or
  supersede it as a child row.
- **B-477:** never embed the defective GTK `spin_box` cell.

## 6. Suggested work split

- **Epic row:** "BOOK-IMG-011: figure expansion wave 2 — execute
  `docs/book-figure-expansion-plan.md`" (claim it at the next free backlog id
  when the plan is picked up).
- **First slice (visible quality jump, zero new captures):** W2-01, W2-02,
  W2-03, W2-04, W2-05 + the W2-10 atlas spec + the `figures/` generator stub.
- **Second slice:** W2-11…W2-14 (Linux-lane captures + derived crops) and the
  checker upgrade.
- **Third slice:** W2-15…W2-17 (teaching figures + charts); W2-18 as stretch.
