# Showcase App Design (SHOWCASE-001)

Status: design complete, implementation split into SHOWCASE-002..005
Date: 2026-09-19
Owner: GitHub Copilot (backlog-dev), per user request 2026-09-19
Backlog: `B-502` (this design), implementation rows `B-503`..`B-506`
Reading order: this file, then `docs/example-gallery.md` (index), then
`docs/testing-matrix.md` (evidence lanes)

> One command, one window, every capability: `cargo run --features gtk-backend
> --example gui_showcase` (or `--features windows-backend`). The headless twin
> `mock_showcase` walks the same flows without a display.

## 1. Why

The README lists widgets, dialogs, toolbars, canvases, async, menus, and the
headless backend - but there is no single runnable artifact that demonstrates
the whole claim at once. Today the evidence is deliberately fragmented:

- 115 examples, each one capability deep and narrow (`gui_widget_*` pairs,
  app examples, demos).
- `gui_controls_lab` is a widget *browser* (search + preview + inspector), not
  a composed application; it does not exercise menus, toolbars, dialogs,
  Canvas, async, i18n, or the window shell.
- The strongest app examples (`gui_paint`, `gui_photo_gallery`,
  `gui_file_manager`, `gui_wysiwyg_editor`) each demonstrate one product
  story.
- Several public surfaces have **no example home at all**: `DisplayInfo`
  (display/DPI enumeration) is referenced by no example, and the `i18n` module
  (`Locale`, `MessageCatalog`, plural/ordinal categories, RTL isolation) has
  only the headless `mock_i18n` walkthrough - no native surface.
- README embeds no product screenshot; the visual story lives entirely behind
  the gallery link.

A single composed application closes all of these gaps at once: it is the
README's "see it all" artifact, an executable map from claims to code, the
first home for the remaining public APIs, and a capture target whose pages
double as marketing material. It fits the repository's evidence culture: the
same binary has a `mock_showcase` twin, so every page it advertises has a
headless scenario asserting it.

## 2. Goals and non-goals

Goals:

1. One application (`gui_showcase` + `mock_showcase`) that reaches every
   public capability family: all 30 `WidgetKind` variants, the menu bar and
   `Toolbar`, the four dialogs/pickers, `DataList`/`DataGrid`/`ListView`/
   `TreeView`, retained `Canvas`, `VulkanCanvas` (feature-gated), `UiProxy`
   background work, focus/tab-order/keyboard/IME, theme and per-widget colors,
   stock art, accessibility names/roles, i18n, `Routes`, displays, and
   declarative `Signal`s.
2. A shell that is itself a demonstration: menu bar with accelerators and
   checkable items, toolbar with radio/dropdown/disabled tools, navigation
   list, split pane, event log, and a status bar with progress.
3. Capability-honest pages: anything not yet at parity on a backend (native
   color/font pickers B-095/B-097, theme capability gates B-230/B-231)
   renders its real status instead of pretending.
4. Deterministic capture: env-gated page selection, seeded state, and
   autoclose so every capture lane can produce stable, window-scoped images.
5. README hero: two images and a run snippet, taken from the same files the
   screenshot gallery owns, gated on real captures.

Non-goals:

- No new widget kinds. If building a page exposes a library gap, the fix goes
  into the library (with Mock + GTK/Win32 parity rules) or gets its own
  backlog row - never a platform workaround inside the example.
- Not a replacement for the deep examples: every page footer links its
  single-topic example ("deep dive: `gui_paint`").
- No `advanced-controls` feature-family content (PropertyGrid, StyledText,
  RichText, WebView): those are feature-gated and have their own plan.
- No macOS/mobile claims: the app is capturable wherever the lanes exist, and
  the README wording follows `docs/testing-matrix.md`, never leads it.

## 3. The application

Window: `native-gui-rs Showcase` (~1200x780). One process, one window, a
navigation rail switching pages inside a split pane.

```
+--------------------------------------------------------------------------+
| File | Edit | View | Go | Help                                           |  menu bar
+--------------------------------------------------------------------------+
| [<] [>] | [ Page v ] | == | (o) Comfortable  ( ) Compact | [x] Log      |  toolbar
+----------------+---------------------------------------------------------+
| Overview       |                                                         |
| Controls       |   active page                                            |
| Data & Layout  |   (live widgets, seeded state, page footer with the     |
| Canvas         |    deep-dive example and the mock scenario name)        |
| GPU            |                                                         |
| Dialogs        |                                                         |
| Async          +---------------------------------------------------------+
| Input & Focus  |   event log: last 200 UiEvents, newest at the bottom    |
| Look & Feel    |                                                         |
| A11y & i18n    +---------------------------------------------------------+
| Declarative    | status: page | events: N | backend: GtkBackend | [====] |
| Evidence       +---------------------------------------------------------+
+----------------+---------------------------------------------------------+
```

### Page map

| Page | Purpose | Headline APIs | Precedent | Seed (`SELF_DEMO=`) |
|---|---|---|---|---|
| Overview | Claim map: every README claim -> page -> evidence command; quick stats (widget kinds, event kinds, pages) | `Label`, `LinkLabel`, `GroupBox`, `Routes` | README "What you get" | `overview` |
| Controls | Live matrix of basic controls with inspector (text/value/enabled/visible/focusable) and tooltips | `Button`, `RadioButton`, `Checkbox`, `ComboBox`, `Slider`, `SpinBox`, `ProgressBar`, `Separator`, `GroupBox`, `Tabs`, `Image`, `DatePicker`, `LinkLabel` | `gui_controls_lab`, `gui_spin_control` | `controls` |
| Data & Layout | Paged data widgets with live filter, inline grid editing, clipboard; nested containers, scroll regions, split panes | `DataList`, `DataGrid` (`GridCellEditor`, `GridCellAttr`), `ListView`, `TreeView`, `set_container_direction`, `set_container_scroll`, `SplitPane` | `gui_spreadsheet`, `gui_widget_data_grid`, `gui_widget_container_scroll` | `data` |
| Canvas | Retained sketch surface: palette, brush size, undo/redo, clear, pointer event log | `Canvas`, `set_canvas_surface`, `PointerDown/Move/Up` | `gui_paint` (deep dive) | `canvas` |
| GPU | `VulkanCanvas` with the animated cube under `vulkan-demo`; without the feature, an honest placeholder naming the feature flag | `VulkanCanvas`, `vulkan_canvas_handle` | `gui_widget_vulkan_canvas`, `gui_vulkan_paint` | `gpu` |
| Dialogs | Open file, pick folder, info/warning/error alerts, colour picker, font picker; chosen values echo back as labels | `FileChooserDialog` (OpenFile/PickFolder), `AlertDialog` + `AlertLevel`, `ColorDialog` + `ColorDialogData`, `FontDialog` + `FontDialogData` | `gui_widget_file_chooser_dialog`, `gui_widget_alert_dialog` | `dialogs` |
| Async | Start/cancel background jobs through `UiProxy`; per-job progress; the UI thread never blocks | `UiProxy`, `TaskToken`, `TaskCommand`, `TaskEvent`, `TasksPending` | `gui_background_tasks` (deep dive) | `async` |
| Input & Focus | Tab-order form that skips disabled widgets, keyboard/IME log (KeyDown -> Char -> KeyUp, composition), shortcut display | focus APIs, `FocusChanged`, `KeyDown/KeyUp/Char/CompositionChanged` | `gui_taborder`, `gui_keyboard` | `input` |
| Look & Feel | Per-widget background colours, light/dark theme (capability-gated), stock icon grid, typography tokens | `set_background_color`, `Theme`/`ThemeMode`/`ThemeOverride`, `IconRole`/`render_stock_icon`, `set_font_*` | `gui_widget_background_colors`, `gui_widget_theme`, `gui_artprov` | `look` |
| A11y & i18n | Accessible names/descriptions/roles on live samples; locale switch (en/de/ar) driving `MessageCatalog` plurals and RTL text isolation; display/DPI table | accessible name/description/role APIs, `Locale`, `MessageCatalog`, `plural_category`, `isolate_text`, `DisplayInfo` | `gui_access`, `mock_i18n` (headless only), no display precedent | `a11y` |
| Declarative | The same counter/form written with `ui!` + `Signal<T>` next to the imperative version; live two-way binding | `ui!`, `Signal`, `set_layout_root`, `bindings` | `gui_declarative_demo` (deep dive) | `declarative` |
| Evidence | What `mock_showcase` asserts (scenario list from the walkthrough), the exact commands per lane, and the claim-evidence ledger pointer; no new claims | links `docs/testing-matrix.md`, `docs/claim-evidence-ledger.md` | `docs/testing-matrix.md` | `evidence` |

## 4. Shell specification

- **Menu bar**: File (Open... Ctrl+O, Save page state, Quit Ctrl+Q), Edit
  (Undo Ctrl+Z / Redo Ctrl+Y on the Canvas page, checkable Wrap log), View
  (Next/Previous page, checkable Light theme, checkable Event log), Go (one
  item per page), Help (About -> `AlertDialog`, Copy diagnostics ->
  clipboard). Menus exercise accelerators, checkable items, and dynamic
  enable/disable - and the shell demonstrates the B-466 mutable-menu contract
  by relabeling one item as the active page changes.
- **Toolbar**: Back/Forward (disabled-state demo), a `ToolDropdown` page menu,
  separator, radio tools for density (Comfortable/Compact), a checkable
  "Follow events" tool, and one disabled tool whose tooltip explains why.
- **Navigation**: `DataList` rail, one row per page, current row highlighted;
  switches on `SelectionChanged`.
- **Event log**: bounded `DataList` fed by a single dispatch tap (the app's
  only `dispatch_events` handler forwards to the page, then to the log).
  Newest at the bottom, capped at 200 entries; `TasksPending` is logged, not
  counted, to avoid noise.
- **Status bar**: page name, event counter, backend name
  (`std::any::type_name::<B>()`), and an idle `ProgressBar`.
- **Persistence**: `showcase.json` (schema v1, atomic write) under
  `Ui::app_data_dir()` holding last page, theme choice, density, and log
  visibility - the versioned-persistence pattern with a precedent in
  `preferences_core` and `calendar_planner_core`.
- **Close behavior**: standard `WindowClosed` unless the Canvas page has
  unsaved strokes, in which case `set_close_guard` + `CloseRequested` asks
  first (pattern from `gui_paint`).

## 5. Architecture and files

```
examples/common/showcase/
  mod.rs          # ShowcaseState, PageId, page registry, shared page trait
  shell.rs        # window, menus, toolbar, nav, split pane, log, status bar
  log.rs          # bounded event log model (pure, unit-tested)
  persist.rs      # showcase.json v1 load/save (pure core + Ui::app_data_dir)
  pages/
    overview.rs  controls.rs  data.rs   canvas.rs
    gpu.rs       dialogs.rs   async_page.rs
    input.rs     look.rs      a11y.rs   declarative.rs  evidence.rs
examples/gui_showcase.rs   # app::run + has_native_backend guard + env parsing
examples/mock_showcase.rs  # headless walkthrough, [pass]/[fail] + PASS summary
```

Rules:

- The core is generic over `B: Backend` and contains no `#[cfg]`; the only
  platform gate is the standard `app::run` bootstrap in `gui_showcase.rs`.
- Pure models (`log.rs`, `persist.rs`, page state helpers) carry
  `#[cfg(test)]` unit tests, matching `notepad_core` / `controls_lab`.
- `mock_showcase` drives the same core through `MockBackend`, one scenario per
  page plus shell scenarios, and prints the standard
  `mock_showcase PASS - N scenarios` summary so the `example_run` MCP tool can
  read it.
- Pages must be constructible without a display and must not require
  user interaction to render their seeded state (capture requirement).

## 6. Determinism and capture contract

Env-gated from day one, because retrofitting determinism is what makes
capture lanes flaky (the B-363 personal-folder incident and B-442 macOS
autoclose lesson):

| Variable | Values | Effect |
|---|---|---|
| `NGRS_SHOWCASE_PAGE` | page slug | Open directly on that page (capture per cell) |
| `NGRS_SHOWCASE_SELF_DEMO` | seed name from the page map | Deterministic page state (canvas drawn, grid filled, jobs finished, locale set) |
| `NGRS_SHOWCASE_AUTOCLOSE_MS` | milliseconds | Close after the delay; capture lanes never need to find a close button |
| `NGRS_SHOWCASE_THEME` | `light` / `dark` | Pin the theme for stable pixels; ignored where the backend cannot apply themes |
| `NGRS_SHOWCASE_TOUR_MS` | milliseconds | Auto-advance pages for frame-sequence/GIF recording (stretch, see section 11) |

Capture lanes additionally pin the config/data roots (`XDG_CONFIG_HOME`,
`XDG_DATA_HOME`, `APPDATA`) to `target/` directories, as the photo-gallery and
file-manager lanes already do, so persisted `showcase.json` state cannot leak
between cells or machines. All captures stay window-scoped.

## 7. Evidence plan

Mock walkthrough scenarios (target, one per page minimum):

1. shell: builds, shows, nav switches pages, menu + toolbar dispatch routes
   through `Routes`
2. shell: event log caps at 200 and survives a page switch
3. shell: persistence round-trip (save state, reload, same page/theme)
4. overview: claim map renders every page link
5. controls: inspector edits propagate to the live widget (text/value/enabled)
6. data: filter narrows rows; grid inline edit commits; clipboard round-trip
7. canvas: strokes accumulate, undo/redo restores, close guard arms
8. gpu: placeholder text without `vulkan-demo`; handle query path asserted
9. dialogs: Mock-injected file selection, alert levels, colour and font
   accept/cancel events
10. async: jobs progress to completion, cancel mid-job, `TasksPending` drains
11. input: tab order skips disabled and non-focusable widgets; key stream
    order holds
12. look: background colours apply; theme capability is reported, not assumed
13. a11y/i18n: names/descriptions round-trip; locale switch changes plurals
    and RTL isolation
14. declarative: signal updates re-render the same tree

Verification lanes for the implementation rows:

- `cargo check --examples` (default features - the CI contract)
- `cargo check --examples --features gtk-backend`
- `cargo test` (host, Mock)
- `bash scripts/run_mock_widget_examples.sh` (via the `example_run` tool)
- clippy gates as in CI, and the screenshot lanes for capture rows

Claims and book sync are part of SHOWCASE-005, not of the first cut: README
hero images only land after a real capture, with one `RBE-004` ledger row per
public claim, and the book chapters that own `examples/` are updated per the
`book-update` skill.

## 8. README plan

A new subsection between "Why native-gui-rs?" and "What you get":

```markdown
### See it all: the Showcase app

One binary that demonstrates every widget, dialog, canvas, and event loop in
this README - menus, toolbars, tabs, data widgets, a drawing surface, a Vulkan
canvas, background jobs, i18n, and the headless backend, all in one window.

![native-gui-rs Showcase - controls and shell](docs/screenshots/linux-xfce4/apps/gui_showcase.png)

```bash
cargo run --features gtk-backend --example gui_showcase   # Linux
cargo run --features windows-backend --example gui_showcase  # Windows
cargo run --example mock_showcase                          # headless walkthrough
```

- every page footer links its single-topic example and its mock scenario
- captures live in the [Screenshot Gallery](docs/screenshot-gallery.md)
```

Policy: at most two embedded images, pointing at files the gallery owns (the
gallery stays the single full collection); no image path lands before the
capture exists. `gui_showcase` joins the "App-style demo" list and
`docs/example-gallery.md` rows are regenerated, never hand-edited.

## 9. Risks and mitigations

| Risk | Mitigation |
|---|---|
| Overlap with `gui_controls_lab` and the deep apps | Showcase demonstrates composition and breadth; each page links the deep example instead of re-implementing it |
| Scope creep across 12 pages | Phased rows with hard exit criteria; first cut ships shell + 3 pages green |
| Backend differences (theme, pickers) | Capability-gated page rendering, Mock-first development, honest status labels |
| Native picker parity gaps (B-095/B-097) | Dialogs page shows the capability status rather than hiding the gap |
| Capture flakiness | Env contract + pinned config roots + autoclose from the first landing |
| One more example to maintain | Page registry + catalog constants keep pages uniform; the mock walkthrough fails loudly when a page drifts |
| README overclaims | Ledger row per claim, wording mirrors `docs/testing-matrix.md`, images gated on captures |
| Build time / binary size creep | Reuses existing cores where sensible, no optional features beyond the `vulkan-demo` gate |

## 10. Phase split

| Row | Scope | Exit criteria |
|---|---|---|
| B-502 | This design doc + `docs/README.md`/CHANGELOG registration | Checkers pass, follow-up rows filed |
| B-503 | Skeleton: core, shell, Overview + Controls + Dialogs pages, env contract, mock walkthrough, full repo wiring (runner scripts, `EXAMPLE_METADATA`, testing-matrix row, README entry, coverage checks) | `cargo check --examples` + GTK check + `cargo test` + `mock_showcase` PASS + coverage/gallery checks green |
| B-504 | Data & Layout, Canvas, Async pages | Same lanes, walkthrough extended, per-page capture recipes |
| B-505 | Input & Focus, Look & Feel, A11y & i18n, Declarative, GPU, Evidence pages; tour mode | Same lanes; first native surfaces for i18n and display info |
| B-506 | Capture lanes (Linux Xvfb + XFCE4 first, Windows/macOS lists), README hero, gallery regen + verify, ledger row, testing-matrix/CHANGELOG/book sync | `--verify` PASS, README images show real captures |

First-cut deltas (B-503, 2026-09-19): the shell shipped without the Edit menu
(undo/redo has no subject until the Canvas page lands in B-504) and without
checkable menu items (the shared menu API offers enable/disable and the B-466
relabel path, not a checked state); the next/previous items demonstrate the
relabel path instead. The density radios, checkable follow-events tool,
dropdown tool, and disabled tool shipped as specified. The colour and font
dialogs render capability placeholders on lanes without native mappings (GTK
today; B-095/B-097 own the native choosers) - the native smoke surfaced this
and the page degrades instead of failing the build.

Wave-2 deltas (B-504, 2026-09-19): the design's single "Data & Layout" page
shipped as two pages (Data: filter, DataGrid, ListView, TreeView, clipboard;
Layout: containers, scroll regions, split pane); per-page capture recipes are
documented here and exercised by the smoke runs, with the capture-lane wiring
landing in B-506.

Wave-3 deltas (B-505, 2026-09-19): the design's "Declarative" page ships the
`Signal<i32>` half of the story (live signal -> label/driver buttons) and links
`gui_declarative_demo` for the full `ui!` tree; the walkthrough asserts focus
and IME composition on the Input page but not raw key events, whose stream
coverage lives in `mock_keyboard` (the handler arms are the same pattern); the
stock-art images render through the provider into BMPs under the temp dir; the
GPU page reports `vulkan_canvas_handle` and the lane's real `draw_demo_cube`
answer instead of embedding the feature-gated cube renderer; `NGRS_SHOWCASE_TOUR_MS`
auto-advances one page per interval in the native loop.

## 11. Open decisions

- **Name**: `gui_showcase` / title "Showcase" - decided here; the row texts
  use it everywhere.
- **Tour/GIF pipeline**: keep `NGRS_SHOWCASE_TOUR_MS` only if the Linux
  headless lane can produce deterministic frames with the existing tooling
  (`xwd`/`xdpyinfo` plus ImageMagick or Pillow, both already in use). If frames
  are not reproducible in two attempts, the tour mode stays a manual aid and
  README uses static images - no separate GIF pipeline row.
- **Evidence page scope**: it lists mock scenario names and commands only;
  `docs/testing-matrix.md` remains the canonical evidence document, linked,
  never duplicated.

## Appendix A: capability inventory (what "all the features" means)

- Widgets: Window, Container, Label, Button, RadioButton, Slider, SpinBox,
  Separator, GroupBox, Tabs, Image, DatePicker, LinkLabel, ListView, TreeView,
  SplitPane, FileChooserDialog, AlertDialog, TextInput, TextArea,
  VulkanCanvas, Checkbox, ComboBox, ProgressBar, DataList, DataGrid, Canvas,
  ColorDialog, FontDialog, Toolbar.
- Events: 45 variants from `UiEvent` (clicked/toggled/text/selection/grid
  editing, activation/submission/value/date/link/progress, menu and dialog
  responses, colour/font live preview and accept, toolbar five-way, drag and
  drop, window resize/close, pointer, key/char/IME, focus, theme, display,
  task flow) - all visible in the event log page.
- Runtime: `app::run` bootstrap, `run_until_closed`/`dispatch_events`,
  `UiProxy` tasks, close guards, window callbacks, clipboard, persistence,
  `Routes` message routing, accessibility names/roles, i18n catalogs and
  plurals, display enumeration, declarative `ui!` + `Signal`s, theming,
  stock art.

## Appendix B: new-example wiring checklist

Files that every implementation row must touch (and the checks that enforce
them):

1. `examples/gui_showcase.rs` + `examples/mock_showcase.rs` +
   `examples/common/showcase/` core.
2. `scripts/run_mock_widget_examples.sh` - add `mock_showcase` (enforced by
   `scripts/check_example_coverage.py`).
3. `scripts/run_widget_examples.sh` (+ headless/Windows lists where they
   exist) - add `gui_showcase` (same checker).
4. `scripts/update_screenshot_gallery.py` - `EXAMPLE_METADATA` entry
   (title, category `application`, description) and any app list in the
   generator.
5. `scripts/capture_linux_screenshots.sh`, `scripts/capture_linux_xfce4_screenshots.sh`,
   `scripts/capture_windows_screenshots.ps1`, `scripts/capture_macos_screenshots.sh` -
   app lists (and per-page recipes for extra cells).
6. `docs/testing-matrix.md` - app row with the focused commands.
7. `README.md` - app-demo list entry (B-503), hero section + images (B-506,
   gated on captures).
8. `docs/example-gallery.md` - regenerate via
   `scripts/update_screenshot_gallery.py`; never hand-edit generated rows.
9. `CHANGELOG.md` - one entry when the first cut lands and one for the
   captures/README pass.
10. `docs/claim-evidence-ledger.md` - one row per public claim introduced by
    README/gallery wording (B-506).
11. `book/` - update the chapters that own `examples/` per
    `book/meta/SOURCES.md` and the `book-update` skill (B-506).
