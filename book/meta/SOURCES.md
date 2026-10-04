# Source Map

Every chapter is responsible for a set of repository files. When one of those files
changes in a user-visible way, the owning chapter must be reviewed and updated in the
same session as the change. This table is the maintenance index for the
[`book-update` skill](../../.github/skills/book-update/SKILL.md).

Legend: **SRC** = library source, **EX** = examples, **DOC** = documentation,
**SCRIPT** = tooling/CI.

| Chapter | Primary sources |
|---|---|
| 1 Why Native | DOC `docs/audits/the-webview-tax.md`, DOC `README.md` (positioning), DOC `docs/benchmarks/comparison.md` |
| 2 Landscape | DOC `docs/benchmarks/comparison.md`, DOC `docs/audits/wxwidgets-sample-audit.md`, `docs/audits/qt-sample-audit.md`, `docs/audits/gtk-sample-audit.md`, SRC `Cargo.toml` |
| 3 Hello, Window | EX `starter-template/src/main.rs`, SRC `crates/nrg/src/app.rs`, SRC `crates/nrg/src/prelude.rs`, SRC `crates/nrg/src/lib.rs` (backend module) |
| 4 Architecture | SRC `crates/nrg/src/lib.rs`, `crates/nrg-core/src/ui.rs` (`Backend`), `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/events.rs`, `crates/nrg-mock/src/e2e.rs` (opt-in capability-gated driver), DOC `docs/guides/backend-development.md` |
| 5 Widget Model | SRC `crates/nrg-core/src/widgets.rs`, SRC `crates/nrg-core/src/ui.rs` (create/attach/setters), SRC `crates/nrg-core/src/toolbar.rs`, DOC `docs/reference/widget-reference.md` |
| 6 Notepad | EX `examples/gui_notepad.rs`, `examples/mock_notepad.rs`, `examples/common/notepad_core.rs`, SRC `crates/nrg-core/src/ui.rs` (`compute_layout`), SRC `crates/nrg-gtk/src/lib.rs`, TEST `crates/nrg/tests/gtk_contracts.rs`, DOC `docs/backlog.md` (B-727) |
| 7 Bootstrap & Routing | SRC `crates/nrg/src/app.rs`, `crates/nrg-core/src/routes.rs`, `crates/nrg-core/src/bindings.rs`, `crates/nrg/src/prelude.rs`, EX `examples/first_app.rs`, `examples/dx_api_prototype.rs` |
| 8 State, Lifecycle, Layout | SRC `crates/nrg-core/src/state.rs`, `crates/nrg-core/src/declarative.rs`, SRC `crates/nrg-core/src/ui.rs` (`compute_layout`, `set_layout_root`), SRC `crates/nrg-core/src/displays.rs`, `crates/nrg-win32/src/lib.rs`, `crates/nrg-gtk/src/lib.rs`, `crates/nrg-cocoa/src/lib.rs`, EX `examples/gui_declarative_demo.rs`, `examples/gui_taborder.rs`, `examples/mock_ui_macro.rs`, `examples/gui_menu_example.rs` |
| 9 Events & Input | SRC `crates/nrg-core/src/events.rs`, `crates/nrg-core/src/ui.rs` (`dispatch_events`, `wait_event`, `run_until_closed`), `crates/nrg-core/src/focus.rs`, EX `examples/gui_keyboard.rs`, `examples/gui_event_dispatch.rs` |
| 10 Menus & Shortcuts | SRC `crates/nrg-core/src/menus.rs`, SRC `crates/nrg-core/src/ui.rs` (menu APIs), SRC `crates/nrg-core/src/toolbar.rs` (tool strips), EX `examples/gui_menu_example.rs`, `examples/gui_widget_toolbar.rs` |
| 11 Dialogs & Modals | SRC `crates/nrg-core/src/ui.rs` (`show_confirm_dialog`, close guard), SRC `crates/nrg-gtk/src/lib.rs`, `crates/nrg-win32/src/lib.rs`, `crates/nrg-cocoa/src/lib.rs`, SRC `crates/nrg-core/src/pickers.rs`, EX `examples/gui_widget_file_chooser_dialog.rs`, `examples/gui_widget_alert_dialog.rs`, `examples/gui_widget_window.rs`, `examples/gui_wizard.rs`, `examples/mock_wizard.rs`, `examples/common/file_manager_ops.rs`, `examples/gui_file_manager.rs`, `examples/common/csv_editor/shell.rs` |
| 12 Themes, Styling & Localization | SRC `crates/nrg-core/src/theme.rs`, `crates/nrg-core/src/artprov.rs`, `crates/nrg-core/src/i18n.rs`, DOC `docs/business/brand-guidelines.md`, `docs/screenshots/brand/mark.svg`, `docs/screenshots/brand/logo.svg`, `logo.svg`, `mark.svg`, `docs/spikes/defense-009-fluent-evaluation.md`, EX `examples/gui_widget_theme.rs`, `examples/gui_artprov.rs`, `examples/assets/nrg_mark.png`, `examples/mock_i18n.rs` |
| 13 Data Widgets | SRC `crates/nrg-core/src/widgets.rs` (`TreeItem`, `DataGridModel`), SRC `crates/nrg-core/src/ui.rs` (data APIs), EX `examples/gui_widget_data_grid.rs`, `examples/common/data_grid_demo.rs`, `examples/gui_spreadsheet.rs`/`examples/mock_spreadsheet.rs`, `examples/common/spreadsheet_app.rs`/`examples/common/spreadsheet_core.rs` (inline editors, selection and TSV copy), `examples/gui_csv_editor.rs`/`examples/mock_csv_editor.rs`, `examples/common/csv_editor/**`, `examples/common/file_manager_core.rs`, TEST `apps/nrg-examples/tests/csv_interaction.rs`, `apps/nrg-examples/tests/spreadsheet_selection.rs`, `crates/nrg/tests/keyed_rows.rs` |
| 14 Canvas & Painting | SRC `crates/nrg-core/src/widgets.rs` (`CanvasScene`, `CanvasSurface`, primitives), SRC `crates/nrg-core/src/ui.rs` (`set_canvas_scene`, `set_canvas_surface`), EX `examples/gui_paint.rs`, `examples/canvas_api_prototype.rs`, DOC `docs/design/canvas-api-rfc.md`, `docs/prds/prd-paint-app.md`, `docs/decisions/cap-026-gpu-surface-contract.md`, `docs/quality/testing-matrix.md`, `README.md` |
| 15 Background Work | SRC `src/async_ui.rs`, SRC `src/ui.rs` (`task_proxy`, `drain_task_commands`, `wake_handle`), EX `examples/gui_background_tasks.rs`, `examples/mock_background_tasks.rs`, `examples/gui_process_monitor.rs`, `examples/mock_process_monitor.rs`, `examples/gui_folder_watcher.rs`/`examples/mock_folder_watcher.rs`, `examples/common/log_viewer/**`, TEST `tests/log_viewer.rs` |
| 16 Persistence | SRC `src/ui.rs` (`app_data_dir`), EX `examples/gui_preferences.rs`, `examples/mock_preferences.rs`, `examples/gui_calendar_planner.rs`, `examples/mock_calendar_planner.rs`, `examples/common/calendar_planner_core.rs`, `examples/common/todo_board.rs` (versioned persistence), `examples/common/csv_editor/**`, `examples/common/batch_renamer/**`, TEST `tests/csv_storage.rs`, `tests/csv_parser.rs`, `tests/batch_renamer.rs` |
| 36 Packaging & Distribution | SRC `build.rs`, SRC `Cargo.toml`, SRC `src/backend/windows_win32.rs`, `src/backend/linux_gtk.rs`, `src/backend/macos_cocoa.rs`, SCRIPT `.github/workflows/ci.yml`, DOC `docs/quality/testing-matrix.md` |
| 37 Accessibility | SRC `src/access.rs`, `src/events.rs`, `src/widgets.rs`, `src/ui.rs`, `src/backend/windows_win32.rs`, `src/backend/linux_gtk.rs`, `src/backend/macos_cocoa.rs`, TEST `tests/gtk_contracts.rs`, `Cargo.toml`, DOC `docs/backlog.md` (B-720/B-721), `book/meta/defense-critical-review-2026-09-24.md` |
| 17 Backend Contract | SRC `src/ui.rs` (`pub trait Backend`), SRC `src/error.rs`, TEST `tests/keyed_rows.rs`, DOC `docs/guides/backend-development.md`, DOC `docs/roadmaps/widget-expansion-roadmap.md` |
| 18 Mock Backend | SRC `src/backend/mock.rs`, DOC `docs/quality/test-plan.md`, EX `examples/mock_demo.rs`, `examples/mock_widget_*.rs` |
| 19 Win32 | SRC `src/backend/windows_win32.rs`, SRC `src/backend/label_wrap.rs`, SRC `build.rs` (embedded manifest: DPI awareness), DOC `docs/guides/backend-development.md`, SCRIPT `scripts/capture_windows_screenshots.ps1` |
| 20 GTK4 | SRC `src/backend/linux_gtk.rs`, SRC `src/events.rs`, SRC `src/ui.rs` (computed layout hooks), EX `examples/gui_widget_calendar.rs`, TEST `tests/gtk_contracts.rs`, `Cargo.toml`, DOC `docs/guides/backend-development.md`, `docs/backlog.md` (B-205/B-720/B-727/B-734/B-735), SCRIPT `scripts/capture_gui_widget_screenshots.sh` |
| 21 Cocoa | SRC `src/backend/macos_cocoa.rs`, SCRIPT `scripts/check_safety_comments.py`, DOC `docs/platforms/macos.md` (requirements, design, test plan, runbook), DOC `docs/decisions/cap-026-gpu-surface-contract.md`, `docs/quality/testing-matrix.md`, DOC `docs/backlog.md` (MATRIX-007, B-150/B-152) |
| 22 Parity & Capabilities | SRC `src/access.rs`, `src/theme.rs`, `src/focus.rs`, `src/artprov.rs`, `src/displays.rs`, `src/widgets.rs`, `src/ui.rs`, DOC `docs/decisions/cap-026-gpu-surface-contract.md`, `docs/quality/testing-matrix.md`, `docs/roadmaps/widget-expansion-roadmap.md`, `plan/infrastructure-testing-matrix-1.md` |
| 23 Porting a Widget | `.github/skills/add-widget/SKILL.md`, SRC `src/backend/mock.rs` + `windows_win32.rs` + `linux_gtk.rs`, EX `examples/gui_widget_*.rs` + `examples/mock_widget_*.rs`, TEST `tests/functional_flow.rs`, `tests/gtk_contracts.rs`, SCRIPT `scripts/check_example_coverage.py` |
| 39 Error Handling | SRC `src/error.rs`, `src/ui.rs`, `src/widgets.rs`, `src/backend/mock.rs`, `src/backend/windows_win32.rs`, `src/backend/linux_gtk.rs` |
| 24 Test Matrix | DOC `plan/infrastructure-testing-matrix-1.md`, DOC `docs/quality/testing-matrix.md`, DOC `docs/quality/test-plan.md`, SRC `src/e2e.rs` (Mock E2E tests), TEST `tests/gtk_contracts.rs`, `tests/win32_contracts.rs` (native E2E fixtures), TOOL `tools/mcp/src/verify.rs` (E2E verification lanes), `src/backend/linux_gtk.rs` (native allocation regression), EX `examples/common/controls_lab.rs`, SCRIPT `scripts/run_widget_examples*.sh`, `.github/workflows/ci.yml` |
| 25 Screenshots | SCRIPT `scripts/capture_gui_widget_screenshots.sh`, `scripts/capture_linux_screenshots.sh`, `scripts/capture_linux_screenshots_test.sh`, `scripts/capture_linux_canvas_surface_evidence.sh`, `scripts/capture_macos_screenshots.sh`, `scripts/crop_macos_screenshots.py`, `scripts/verify_screenshot_manifest.sh`, `scripts/update_screenshot_gallery.py`, DOC `docs/screenshot-gallery.md` (single gallery), `docs/examples-index.md` (examples index), `docs/quality/testing-matrix.md`, `docs/screenshots/linux/apps/gui_notepad.png`, `docs/screenshots/linux/widgets/gui_widget_data_grid.png`, `docs/screenshots/linux/widgets/gui_socket_chat.png`, `docs/screenshots/linux/widgets/gui_widget_calendar.png`, `docs/screenshots/manifest.json`, DOC `docs/backlog.md` (B-667/B-670/B-696/B-732/B-733/B-734/B-735), EX `examples/gui_example_browser.rs`, `examples/mock_example_browser.rs`, `examples/common/example_browser_*.rs` |
| 26 Performance | `benches/*.rs`, DOC `docs/benchmarks/benchmark-results.md`, DOC `docs/benchmarks/comparison.md`, DOC `docs/ways-of-work/plan/competitive-task-benchmarks/epic.md`, SCRIPT `scripts/measure_memory.sh`, `scripts/measure_binary_size.sh`, SRC `src/backend/windows_win32.rs` + `src/backend/linux_gtk.rs` (resource-exhaustion mapping paths) |
| 27 Pitfalls | DOC `docs/guides/backend-development.md`, DOC `AGENTS.md` (Gotchas), SRC backend files, DOC `docs/guides/cookbook.md` |
| 28 Advanced Controls | SRC `src/advanced*.rs` / `src/advanced/`, DOC `docs/roadmaps/advanced-controls-five-year-plan.md`, `docs/quality/advanced-controls-test-plan.md`, `docs/spikes/advanced-control-architecture-rfc.md`, SRC `src/properties.rs` |
| 38 Debugging & Diagnostics | SRC `src/ui.rs`, `src/error.rs`, `src/backend/mock.rs`, `src/backend/windows_win32.rs`, `src/backend/linux_gtk.rs`, `src/backend/macos_cocoa.rs`, `src/async_ui.rs` |
| 40 Security Considerations | SRC `src/ui.rs`, `src/widgets.rs`, `src/declarative.rs`, `src/async_ui.rs`, DOC `docs/quality/v1-security-and-sbom-audit.md`, `docs/quality/safety-evidence.md`, EX `examples/common/file_manager_core.rs` |
| 29 File Manager | DOC `docs/prds/prd-file-manager.md`, EX `examples/gui_file_manager.rs`, `examples/mock_file_manager.rs`, `examples/common/file_manager_*.rs` |
| 30 Paint | DOC `docs/prds/prd-paint-app.md`, EX `examples/gui_paint.rs`, `examples/mock_paint.rs`, `examples/common/paint_core.rs` |
| 31 Photo Gallery | DOC `docs/prds/prd-photo-gallery.md`, EX `examples/gui_photo_gallery.rs`, `examples/mock_photo_gallery.rs` |
| 32 WYSIWYG Builder | DOC `docs/design/wysiwyg-editor-design.md`, `docs/design/wysiwyg-coverage.md`, `docs/guides/designer-export.md`, EX `examples/gui_wysiwyg_editor.rs`, `examples/mock_wysiwyg_editor.rs`, `examples/common/wysiwyg_editor/`, `examples/common/design_export/`, TEST `tests/design_export.rs` |
| 33 Migration | DOC `docs/audits/wxwidgets-sample-audit.md`, `docs/audits/qt-sample-audit.md`, `docs/audits/gtk-sample-audit.md`, DOC `docs/audits/the-webview-tax.md`, DOC `docs/benchmarks/comparison.md` |
| 34 Working in the Repo | DOC `AGENTS.md`, `CONTRIBUTING.md`, DOC `docs/backlog.md` (protocol), DOC `docs/guides/dev-cycle.md`, `.github/skills/dispatch-wave/SKILL.md`, `.github/skills/dev-cycle/SKILL.md`, SCRIPT `scripts/check_backlog.py`, `scripts/check_example_coverage.py`, `scripts/check_skill_parity.py`, `scripts/check_agent_customization.py`, `scripts/check_all.py` |
| 35 Road Ahead | DOC `docs/roadmaps/product-improvements-roadmap.md`, DOC `docs/ways-of-work/plan/competitive-task-benchmarks/epic.md`, `docs/roadmaps/five-year-concurrent-execution-plan.md`, `docs/roadmaps/advanced-controls-five-year-plan.md`, `docs/roadmaps/wysiwyg-builder-five-year-plan.md`, DOC `docs/decisions/cap-026-gpu-surface-contract.md`, `docs/quality/testing-matrix.md`, DOC `docs/business/nrg-assurance.md`, `docs/business/nrg-assurance-marketing-kit.md`, `docs/business/nrg-assurance-sales-playbook.md`, `docs/business/nrg-assurance-business-plan.md`, `docs/business/donations-and-sponsorship.md`, `docs/business/press-release.md`, DOC `README.md` (Assurance/funding), `.github/FUNDING.yml`, `prd.md`, `CHANGELOG.md` |
| A Widget Quick Reference | SRC `src/widgets.rs`, DOC `docs/reference/widget-reference.md` |
| B Event Catalog | SRC `src/events.rs`, DOC `docs/reference/widget-reference.md` |
| C Feature/Platform Matrix | SRC `Cargo.toml`, DOC `docs/decisions/cap-026-gpu-surface-contract.md`, `docs/quality/testing-matrix.md`, `README.md` widget rows |
| D Glossary | SRC public exports (`src/lib.rs`), DOC `docs/README.md` |
| E Further Reading | DOC `docs/README.md`, the docs set |
| F Book Maintenance | `book/meta/*`, `.github/skills/book-update/SKILL.md`, DOC `AGENTS.md` |

## High-traffic files

These files change often and fan out to many chapters. A change here triggers a
wider review:

| File | Chapters to re-check |
|---|---|
| `src/ui.rs` | 4, 5, 7, 8, 9, 10, 11, 13, 14, 15, 17 |
| `src/widgets.rs` | 4, 5, 13, 14, A |
| `src/events.rs` | 4, 9, B |
| `src/toolbar.rs` | 5, 10, A, B |
| `src/backend/mock.rs` | 18 |
| `Cargo.toml` features | 2, 3, 22, C |
| `README.md` (positioning) | 1, 2, 35 |
