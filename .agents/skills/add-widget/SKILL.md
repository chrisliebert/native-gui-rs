---
name: add-widget
description: 'Add a new shared widget to Native GUI, or complete parity/porting for an existing one across the Mock, GTK4, and Win32 backends. Use when adding a WidgetKind variant, WidgetSpec metadata, a new Ui::set_* accessor, a UiEvent, a new Backend trait method, widget porting, or gui_ examples + Mock tests.'
argument-hint: '[widget-name]'
---

# Add a Widget

Adds a shared widget end-to-end (or ports one to a missing backend) following the checklist `CONTRIBUTING.md` requires: Mock first, then native parity, examples, tests, docs, screenshot capture, and cross-platform visual inspection.

## Before You Start

Read `$NATIVE_GUI_PLANNING_DIR/roadmaps/widget-expansion-roadmap.md` — it is the source of truth for widget design: GTK4/Win32 control mapping, metadata fields, event expectations, and example/test plans. Do not invent API that is not listed there.

Query the read-only tools first: `widget_catalog` (the portable kinds) and `example_parity` (current `gui_*`/`mock_*` twin coverage) — `cargo run -p native-gui-mcp -- --tool widget_catalog`; see `tools/mcp/README.md` for the full tool surface.

## Files to Touch, in Order

1. **`crates/native-gui-core/src/widgets.rs`** — add a `WidgetKind` variant. Add `WidgetSpec` fields only if the widget needs state the struct does not already model (e.g. `range`, `value`, `tab_items`, `selected_index`, `image_source`, `date_value`, `link_url`).
2. **`crates/native-gui-core/src/ui.rs`** — add `Ui::set_*` accessors for configurable state. Follow the existing pattern: look up the `WidgetSpec`, validate the kind (return `GuiError::UnsupportedWidget`), update the field, then `self.backend.set_*(...)`.
3. **`Backend` trait** (`crates/native-gui-core/src/ui.rs`) — add a method only if the widget needs a new capability. Otherwise reuse existing methods: `set_text`, `set_value`, `set_range`, `set_step`, `set_selected_index`, `set_data_list_items`, `set_data_grid_rows`, `set_image_source`, `set_date_value`, `set_link_url`, `set_checked`.
4. **`crates/native-gui-mock/src/lib.rs`** — `create_widget` is already generic (stores the spec); add any new `set_*` and guard unsupported kinds with `GuiError::UnsupportedWidget`.
5. **`crates/native-gui-gtk/src/lib.rs`** — add a `WidgetKind::X => { ... }` arm in `create_widget` (see verified mappings below); wire GTK signals into the `events` queue; add `set_*` apply logic if needed.
6. **`crates/native-gui-win32/src/lib.rs`** — add the `WidgetKind::X` arm in `create_widget`, a default size in the `match kind` of the default-size helper, `set_*` apply logic, and (for event-emitting widgets) a notification-code arm near the bottom of the file.
7. **Examples** — add both the native example `apps/native-gui-examples/examples/gui_widget_<name>.rs` (backend-feature-gated, fallback `main()`, modeled on `gui_widget_button.rs`) and its headless Mock twin `apps/native-gui-examples/examples/mock_widget_<name>.rs`. Wire the mock twin into `scripts/run_mock_widget_examples.sh` and the native example into the platform runner scripts, then verify with `python scripts/check_example_coverage.py`.
8. **Tests** — add the new kind to `functional_all_widget_kinds_create_attach_show` in `crates/native-gui/tests/functional_flow.rs`; add `#[cfg(test)]` coverage in `crates/native-gui-core/src/widgets.rs`/`crates/native-gui-core/src/ui.rs` for new `set_*` accessors (positive + `WidgetNotFound`/`UnsupportedWidget` paths) using `MockBackend::default()`, `Ui::new`, `create`/`attach`/`show`, asserting via `widget_count()`, `widget(...)`, `backend().shown`.
9. **Docs** — update `docs/reference/widget-reference.md`, the README widget table, and mark the widget done in `$NATIVE_GUI_PLANNING_DIR/roadmaps/widget-expansion-roadmap.md`.
10. **Screenshot capture & cross-platform visual inspection** —
    - Capture the native widget example screenshot on the active host (`scripts/capture_windows_screenshots.ps1 -Example gui_widget_<name>`, or Linux/macOS equivalent).
    - Visually inspect the capture for layout glitches: clipped labels or descenders ('g', 'y', 'p', 'q'), crushed widget height/width (0px bounds), missing border/focus affordances, or unpainted gutters.
    - Compare with existing captures of the widget (or sibling controls) across other platforms in `docs/screenshots/<platform>/widgets/`.
    - Apply the **True Platform Difference vs. Layout Glitch** discriminator (`screenshot-review` skill):
      - *True Platform Difference*: Ensure the widget reflects authentic native OS affordances (e.g. AppKit pill styling on macOS, Fluent/classic rectangular borders on Win32, Adwaita styling on GTK). Preserve native platform fidelity.
      - *Layout Glitch / Parity Bug*: If default sizing, intrinsic dimensions, or container constraints produce truncation or collapsed geometry on any platform, log an evidence-backed row in `$NATIVE_GUI_PLANNING_DIR/backlog.md` and implement the layout fix immediately if on the active host.
    - Regenerate and verify the gallery: `python scripts/update_screenshot_gallery.py --verify`.

## Cocoa (macOS)

Cocoa is an active first-class `objc2` backend alongside Mock, GTK4, and Win32 (`crates/native-gui-cocoa/src/lib.rs`, AppKit mapping and contributor runbook in `docs/guides/macos-cocoa.md`, shared FFI rules in `docs/guides/backend-development.md`, and live/cross-target checks in `screenshot-review`).

## Validate

- `cargo test`
- `cargo check --examples`
- `cargo check --features gtk-backend --lib`
- `cargo nextest run --profile ci` (headless Mock tests)
- `cargo run --features gtk-backend --example gui_widget_<name>` (native; needs GTK4 + display)
- On Windows: `cargo check --examples --features windows-backend` and `cargo test --no-default-features --features windows-backend`
- macOS/Cocoa: `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend` (works off-Mac) and `cargo test -p native-gui --features cocoa-backend,e2e --test cocoa_contracts` (live macOS; details in `screenshot-review`)
- Screenshot & gallery verification: `python scripts/update_screenshot_gallery.py --verify`

## Verified GTK4 Mappings (from `crates/native-gui-gtk/src/lib.rs`)

| `WidgetKind` | GTK4 widget | Event |
|---|---|---|
| `Window` | `gtk::ApplicationWindow` | close-request → `WindowClosed`, notify width/height → `WindowResized` |
| `Container` | `gtk::Box` in `gtk::ScrolledWindow` | — |
| `GroupBox` | `gtk::Frame` wrapping a `gtk::Box` | — |
| `SplitPane` | `gtk::Paned` | — |
| `Label` | `gtk::Label` | — |
| `Button` | `gtk::Button` | clicked → `Clicked` |
| `RadioButton` | `gtk::CheckButton` | toggled → `Toggled` |
| `Slider` | `gtk::Scale` | value-changed → `ValueChanged` |
| `SpinBox` | `gtk::SpinButton` | value-changed → `ValueChanged` |
| `Separator` | `gtk::Separator` | — |
| `Tabs` | `gtk::Notebook` | switch-page → `SelectionChanged` |
| `Image` | `gtk::Picture` | — |
| `DatePicker` | `gtk::MenuButton` with a `gtk::Popover` / `gtk::Calendar` | day-selected → `DateChanged` |
| `Calendar` | `gtk::Calendar` | day-selected → `CalendarDateSelected` (single date only) |
| `LinkLabel` | `gtk::LinkButton` | clicked → `LinkActivated` |
| `ListView` | `gtk::ListBox` | row-selected → `SelectionChanged` |
| `TreeView` | `gtk::ListBox` (single-selection) | row-selected → `SelectionChanged` |

GTK Calendar supports one selected date; bounds, non-locale week starts, range/multiple selection, clearing the selection, and month-change events are not implemented.

Win32 mappings live in `crates/native-gui-win32/src/lib.rs`; full per-widget design notes are in `$NATIVE_GUI_PLANNING_DIR/roadmaps/widget-expansion-roadmap.md`.

## Events

Reuse existing `UiEvent` variants (`Toggled`, `SelectionChanged`, `ValueChanged`, `TextChanged`, `DateChanged`, `LinkActivated`) when semantics match. New variants go in `crates/native-gui-core/src/events.rs` and must be emitted by both native backends' event loops (GTK signal handlers / Win32 `WM_NOTIFY`).
