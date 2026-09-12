# Test Plan

Navigation: [documentation map](README.md) | [testing matrix](testing-matrix.md) | [widget reference](widget-reference.md) | [advanced controls](advanced-controls-test-plan.md)

## Scope

Validate:

- Shared abstraction API behavior
- Backend contract behavior via mock backend
- Native backend compile wiring and examples
- Event dispatch and callback registration behavior
- Native menu wiring and selection callback behavior
- Container orientation behavior (vertical/horizontal)
- Dialog behavior (`FileChooserDialog`, `AlertDialog`, alert severity)

Out of scope for current phase:

- Pixel-perfect visual assertions
- Accessibility audits
- Performance benchmarking

## Test levels

Taxonomy (canonical matrix: `docs/testing-matrix.md`):

- **L0** — compile-only checks (`cargo check`).
- **L1** — unit tests (`#[cfg(test)]` modules in `src/`).
- **L2** — Mock functional tests (`tests/functional_flow.rs`, headless).
- **L3** — native backend smoke (compile + headless run of native examples).
- **L4** — automated screenshot capture + manifest verification (GTK only).

Per-widget headless coverage lives in L1–L2 tests. App-style examples additionally ship headless `mock_*` walkthrough binaries (`mock_todo_board`, `mock_file_manager`, `mock_notepad`, `mock_calculator`, `mock_wysiwyg_editor`) that run with default features in CI via `scripts/run_mock_widget_examples.sh`. The interactive DataGrid pair also has a focused Mock walkthrough (`mock_widget_data_grid`); the earlier blanket claim that mock binaries were removed applies only to older per-widget coverage.

Pre-implementation spec reference: `docs/widget-expansion-roadmap.md` defines required example/test coverage and API/event expectations for each planned widget type.

The dedicated [advanced-controls test plan](advanced-controls-test-plan.md) extends this L0-L4 taxonomy with capability-level conformance, security, accessibility, performance, and soak gates for PropertyGrid, StyledText, WebView, ColorDialog, FontDialog, and Toolbar.

### 1) Unit tests (`src/**/*.rs`)

Focus:
- `WidgetSpec` builder behavior
- Enumerated abstractable widget list
- `Ui` manager create/attach/show/setters
- `Ui` event dispatch and callback registration
- `Ui` menu creation and item registration
- Error returns for invalid IDs

Success criteria:
- All unit tests pass on default build (`cargo test`).

### 2) Functional tests (`tests/functional_flow.rs`)

Focus:
- Build a realistic widget tree with multiple widget types.
- Validate parent-child relationships and visibility flow.
- Verify deterministic failure on invalid IDs.
- Validate event queue dispatch ordering via mock backend.
- `functional_all_widget_kinds_create_attach_show` enumerates every `WidgetKind` variant (create/attach/show + assertions).

Success criteria:
- Functional tests pass with no platform GUI dependencies.

### 3) Native backend smoke tests (manual)

#### Linux (GTK4)

Command:
```bash
cargo run --features gtk-backend --example gui_multi_widget
cargo run --features gtk-backend --example gui_widget_data_list
cargo run --features gtk-backend --example gui_widget_data_grid
cargo run --features gtk-backend --example gui_wysiwyg_editor
```

Checks:
- App window opens.
- Label and button appear in container.
- Text area supports multiline input.
- Vulkan canvas host surface is created and sized as expected.
- Container direction examples render with visible vertical/horizontal differences.
- Data list displays populated rows.
- Data grid displays tabular rows as expected.
- File chooser dialog opens native file picker and emits selection/cancel event.
- Alert dialog displays native info/warning/error variants with system icons.
- Menu bar is visible and menu item selection events are produced.
- No panic during `show` and backend `run`.

#### Windows (Win32)

Command:
```bash
cargo run --features windows-backend --example gui_widget_background_colors
cargo run --features windows-backend --example gui_widget_data_list
cargo run --features windows-backend --example gui_widget_data_grid
```

Checks:
- Native window opens.
- Label child is visible.
- Text area renders as multiline edit control.
- Vulkan canvas host surface is created and visible.
- Data list renders and accepts populated data.
- Data grid renders multiline/tabular data text.
- Data grid filter/sort controls update rows; selection reports an indexed row and double-click activation advances the task status.
- WYSIWYG palette selection arms a widget, Canvas clicks place or select nodes, and the scene shows frames and handles.
- File chooser dialog opens native file picker and reports selected path/cancel.
- Alert dialog uses system `MessageBox` icon variants for info/warning/error.
- Menu is attached to window and menu item selection events are produced.
- Message loop exits cleanly when window closes.

### Headless app walkthroughs

Run the application-level workflows without a display:

```bash
cargo run --example mock_widget_data_grid
cargo run --example mock_wysiwyg_editor
```

These checks exercise state transitions and shared events; they complement, but
do not replace, the native smoke checks above.

## Regression checklist

When adding a new shared widget abstraction:

1. Add type to `WidgetKind` and abstraction list.
2. Implement creation/update behavior in each native backend (including event mapping and severity/metadata support when applicable).
3. Add/extend unit tests for builder and manager behaviors.
4. Add functional test scenario that includes the new widget.
5. Add manual smoke test expectations for both platforms.

When adding new event or callback APIs:

1. Add event enum variants to the shared model.
2. Add backend event emission mapping for each native backend.
3. Add `Ui` tests for callback registration and dispatch behavior.
4. Add/extend shared example(s) demonstrating runtime behavior.

## Risk areas and mitigations

- **Risk:** Native APIs differ in parenting/layout semantics.
  - **Mitigation:** Keep abstraction minimal; validate parent-child operations with manual smoke tests.
- **Risk:** Platform dependencies unavailable in CI.
  - **Mitigation:** Core automated tests use mock backend; native checks are documented smoke tests.
- **Risk:** Backend feature-gating drift.
  - **Mitigation:** Keep examples behind matching cfg/feature gates and run platform-specific builds during release checks.
