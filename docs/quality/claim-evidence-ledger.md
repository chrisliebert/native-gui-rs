# Claim-to-Evidence Ledger

Every public claim this project makes about support, parity, or readiness is
listed here with the evidence that proves it and the backlog items that still
qualify it. The ledger is **checked**: `python scripts/check_claims.py` validates
its structure, evidence paths, backlog references, and the status policy below,
and the hygiene CI job runs that check on every push.

The point is the rule the PhD review board asked for: a claim may carry
`supported` only when the artifact that proves it exists in the repository.
Claims that are ahead of their evidence must say so — `partial`,
`in-development`, or `planned` — and name the open items that close the gap.
This is a structural guard, not a natural-language proof: the reviewer still
reads the claim, and the release checklist (`docs/quality/release-checklist.md`) keeps
the manual step.

## Policy

- **Evidence levels** (one per row): `mock-test` (deterministic Mock/headless
  tests), `compile-only` (cross-target or feature check, no runtime), `native-smoke`
  (the example/backend runs on a real native lane), `screenshot` (committed
  capture), `runtime-at` (assistive technology observed it), `measured`
  (benchmark/measurement artifact), `ga-parity` (all supported lanes pass the
  portable capability sets), `planned` (no implementation evidence yet).
- **Statuses**: `supported` (evidence level is runtime-backed and no open items
  remain), `partial` (real evidence exists, with named gaps), `in-development`
  (implementation exists but runtime evidence is pending), `planned` (roadmap
  only).
- **Rules enforced by the checker**: seven data cells per row; unique `CL-nnn`
  ids; vocabulary above; every backticked path exists; every `B-nnn` reference
  resolves to a backlog row; a `supported` row must use a runtime-backed
  evidence level and list no open items (`—`).

## Ledger

| ID | Claim | Public surface | Evidence level | Proving evidence | Status | Open items |
|---|---|---|---|---|---|---|
| CL-001 | Windows backend uses real Win32 controls via `windows-rs` | `README.md`, `docs/quality/testing-matrix.md` | native-smoke | `crates/nrg-win32/src/lib.rs`, `scripts/capture_windows_screenshots.ps1` | supported | — |
| CL-002 | Linux backend uses real GTK4 controls via `gtk4-rs` | `README.md`, `docs/quality/testing-matrix.md` | native-smoke | `crates/nrg-gtk/src/lib.rs`, `scripts/capture_linux_screenshots.sh` | supported | — |
| CL-003 | Headless Mock backend for deterministic tests and CI | `README.md`, `docs/quality/testing-matrix.md` | mock-test | `crates/nrg-mock/src/lib.rs`, `crates/nrg/tests/functional_flow.rs` | supported | — |
| CL-004 | Cocoa core is shipped with live Apple Silicon runtime evidence; screenshot and capability coverage remain partial | `README.md`, `docs/platforms/macos.md` | native-smoke | `crates/nrg-cocoa/src/lib.rs`, `docs/platforms/macos.md`, `docs/quality/testing-matrix.md` | partial | `B-696` |
| CL-006 | Screenshot gallery covers every example with per-lane cells, pending cells marked | `README.md`, `docs/screenshot-gallery.md` | screenshot | `docs/screenshot-gallery.md`, `scripts/update_screenshot_gallery.py` | partial | `B-438`, `B-447`, `B-449`, `B-450` |
| CL-007 | Portable ColorDialog: shared RGBA data, events, deterministic Mock injection; Cocoa `NSColorPanel` mapping (unit-tested, no example/screenshot) | `README.md`, `docs/reference/widget-reference.md` | mock-test | `crates/nrg-core/src/pickers.rs`, `crates/nrg-cocoa/src/lib.rs`, `docs/reference/widget-reference.md` | partial | `B-095` |
| CL-008 | Portable FontDialog: shared data, events, deterministic Mock injection; Cocoa `NSFontPanel` mapping (unit-tested, no example/screenshot) | `README.md` | mock-test | `crates/nrg-core/src/pickers.rs`, `crates/nrg-cocoa/src/lib.rs` | partial | `B-097` |
| CL-009 | Portable toolbar with stable ids, art-provider tool icons, and the native Win32/GTK compositions | `README.md`, `docs/reference/widget-reference.md` | native-smoke | `crates/nrg-core/src/toolbar.rs`, `crates/nrg-core/src/artprov.rs`, `apps/nrg-examples/examples/gui_widget_toolbar.rs` | partial | `B-392`, `B-394` |
| CL-010 | Desktop accessibility semantics across backends (CAP-001), including dynamic value/text/focus notifications and announcements | `docs/quality/testing-matrix.md`, `docs/guides/cookbook.md`, `docs/reference/widget-reference.md` | runtime-at | `crates/nrg-core/src/access.rs`, `crates/nrg-core/src/events.rs`, `crates/nrg-cocoa/src/lib.rs`, `crates/nrg-gtk/src/lib.rs`, `crates/nrg/tests/gtk_contracts.rs`, `docs/quality/testing-matrix.md` | partial | `B-205`, `B-207`, `B-721` |
| CL-011 | Theming and art provider with native application (CAP-004) | `docs/guides/cookbook.md`, `docs/quality/testing-matrix.md` | screenshot | `crates/nrg-core/src/theme.rs`, `docs/screenshots/windows/widgets/gui_widget_theme.png` | partial | `B-230`, `B-231` |
| CL-012 | Focus, tab order, and keyboard input contract (CAP-002) | `docs/guides/cookbook.md`, `docs/reference/widget-reference.md` | native-smoke | `crates/nrg-core/src/focus.rs`, `apps/nrg-examples/examples/gui_taborder.rs` | partial | `B-224`, `B-225` |
| CL-013 | Display and monitor metrics (CAP-005) | `docs/reference/widget-reference.md` | native-smoke | `crates/nrg-core/src/displays.rs`, `crates/nrg-gtk/src/lib.rs` | partial | `B-537` |
| CL-014 | Advanced controls program (PropertyGrid, StyledText, optional WebView) | `docs/roadmaps/advanced-controls-five-year-plan.md` | planned | `crates/nrg-core/src/advanced.rs`, `docs/roadmaps/advanced-controls-five-year-plan.md` | planned | `B-071`, `B-077`, `B-084` |
| CL-015 | Footprint measured at ~0.9 MB stripped release binary (tools/size-probe 2026-10-03 baseline; conservative 0.90 MB Linux GTK4 release-small), no browser runtime | `README.md` | measured | `tools/size-probe/README.md`, `docs/benchmarks/benchmark-results.md` | supported | — |
| CL-016 | VulkanCanvas exposes host GPU capabilities and typed degradation policies (CAP-026 delivered B-719); Win32/GTK4 report host surfaces, Cocoa reports unavailable | `docs/reference/widget-reference.md`, `docs/decisions/cap-026-gpu-surface-contract.md` | mock-test | `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs`, `crates/nrg-mock/src/lib.rs`, `crates/nrg-cocoa/src/lib.rs` | supported | — |
| CL-017 | App-style example pairs ship for file manager, paint, photo gallery, and WYSIWYG | `README.md`, `docs/examples-index.md` | screenshot | `apps/nrg-examples/examples/gui_file_manager.rs`, `docs/screenshots/windows/apps/gui_file_manager.png` | partial | `B-338`, `B-448` |
| CL-018 | *The Native Contract* documents the shared contract and its maintenance | `book/README.md`, `docs/README.md` | measured | `book/SUMMARY.md`, `scripts/check_book.py` | partial | `B-377` |
| CL-019 | File-manager keyboard contract: text-selection API, menu access keys, and the text-editing accelerator exception (FS-312) | `docs/reference/widget-reference.md`, `apps/nrg-examples/examples/gui_file_manager.rs` | native-smoke | `crates/nrg-win32/src/lib.rs`, `apps/nrg-examples/examples/common/file_manager_ops.rs`, `docs/roadmaps/widget-expansion-roadmap.md` | partial | `B-498` |
| CL-020 | Columned `ListView` shared model: `ColumnSpec` headers with optional widths plus `list_rows` cells, with Mock semantics, tests, and a headless walkthrough | `docs/reference/widget-reference.md`, `apps/nrg-examples/examples/mock_widget_list_view.rs` | mock-test | `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs`, `apps/nrg-examples/examples/mock_widget_list_view.rs` | partial | `B-562`, `B-563` |
| CL-021 | Stock art provider native tier across the role set: Win32 shell stock icons plus the legacy question resource, GTK icon-theme resolution with symbolic fallbacks, and Cocoa SF Symbols with named-asset fallbacks | `README.md`, `docs/reference/widget-reference.md` | native-smoke | `crates/nrg-core/src/artprov.rs`, `crates/nrg-gtk/src/lib.rs`, `apps/nrg-examples/examples/common/artprov_core.rs` | partial | `B-584` |
| CL-022 | Buttons and file-chooser buttons render art-provider icons beside their labels: `WidgetSpec.icon` + `Ui::set_icon` with the `WidgetProperty::ButtonIcon` applicability guard, native compositing on GTK/Win32/Cocoa, and example adoption (notepad Open/Save, calendar planner, preferences, access, download manager) | `docs/reference/widget-reference.md`, `apps/nrg-examples/examples/gui_notepad.rs` | native-smoke | `crates/nrg-win32/src/lib.rs`, `crates/nrg-gtk/src/lib.rs`, `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs` | partial | `B-583` |
| CL-023 | OS resource-exhaustion failure maps to typed `GuiError::ResourceExhausted` errors instead of panicking or bubbling as an opaque backend error | `docs/reference/widget-reference.md`, `book/part-4-quality/ch-26-performance.md` | native-smoke | `crates/nrg-core/src/error.rs`, `crates/nrg-win32/src/lib.rs` | partial | `B-540` |
| CL-024 | Keyed collection updates (DX-009): `RowSet`/`RowKey` model, diffing into `RowDelta`, selection and anchor tracking, in-place native patching on Win32/GTK/Cocoa, with live adoption in file manager and photo gallery | `docs/reference/widget-reference.md`, `apps/nrg-examples/examples/gui_file_manager.rs` | native-smoke | `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs`, `apps/nrg-examples/examples/gui_file_manager.rs`, `apps/nrg-examples/examples/gui_photo_gallery.rs` | supported | — |
| CL-025 | Calendar model and Mock behavior, GTK single-date selection/event mapping, and Cocoa single-date/bounds/weekday mapping with date-value events | `docs/reference/widget-reference.md`, `docs/roadmaps/widget-expansion-roadmap.md` | mock-test | `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs`, `crates/nrg-mock/src/lib.rs`, `crates/nrg-gtk/src/lib.rs`, `crates/nrg-cocoa/src/lib.rs`, `apps/nrg-examples/examples/mock_widget_calendar.rs`, `crates/nrg/tests/functional_flow.rs`, `crates/nrg/tests/cocoa_contracts.rs` | partial | `B-722`, `B-723` |
| CL-026 | WYSIWYG validated checkout-local Rust/project export compiles and runs its projected tree on Mock; GTK shell and preview have native evidence, but diagnosed JSON omissions and other-host runtime adoption remain distinct | `README.md`, `docs/guides/designer-export.md` | native-smoke | `apps/nrg-examples/tests/design_export.rs`, `apps/nrg-examples/examples/common/design_export/mod.rs`, `apps/nrg-examples/examples/gui_wysiwyg_editor.rs`, `crates/nrg-gtk/src/lib.rs` | partial | `B-751` |
| CL-027 | CSV storage foundation tests bounded buffered reads, disk offsets, scratch quotas, cancellation and observable source changes; no huge-file throughput or full editor claim | `CHANGELOG.md`, `book/part-2-building-applications/ch-16-persistence-settings.md` | mock-test | `apps/nrg-examples/tests/csv_storage.rs`, `apps/nrg-examples/examples/common/csv_editor/storage.rs` | supported | — |
| CL-028 | Bounded Log Viewer core and non-mutating Batch Renamer preview have headless integration evidence, not completed live-tail or filesystem mutation workflows | `docs/examples-index.md`, `CHANGELOG.md` | mock-test | `apps/nrg-examples/tests/log_viewer.rs`, `apps/nrg-examples/tests/batch_renamer.rs` | partial | `B-712`, `B-714`, `B-737`, `B-738`, `B-739`, `B-741` |
| CL-029 | CSV phase-1 parser has bounded real-file preview/indexing and located strict-format diagnostics; no native editor, portable identity guarantee or huge-file performance claim | `docs/examples-index.md`, `book/part-2-building-applications/ch-16-persistence-settings.md` | mock-test | `apps/nrg-examples/tests/csv_parser.rs`, `apps/nrg-examples/examples/common/csv_editor/parser.rs` | supported | — |
| CL-030 | Spreadsheet selection status and quoted TSV copy have Mock and GTK mouse/clipboard evidence; Win32 mouse selection is cross-target compile-checked, Cocoa remains row-only | `docs/reference/widget-reference.md`, `CHANGELOG.md` | native-smoke | `apps/nrg-examples/tests/spreadsheet_selection.rs`, `apps/nrg-examples/examples/common/spreadsheet_app.rs`, `apps/nrg-examples/examples/common/spreadsheet_core.rs`, `crates/nrg-core/src/backend_support/grid_selection.rs` | partial | `B-818` |
| CL-031 | E2E GTK semantic native click/type/check and live readback passed gtk_native_contracts under WSL Ubuntu-24.04, GTK 4.14.5 and Xvfb on 2026-10-05 after B-909/B-918 repairs; the GTK CI cell and MCP gtk_e2e_contract lane explicitly run the same target without a stale helper-name filter (B-911). Win32 button mapping (BM_CLICK) compiles and is implemented; its runtime verification remains pending. Not full cross-platform or hardware automation. | `docs/quality/testing-matrix.md`, `CHANGELOG.md` | native-smoke | `crates/nrg/tests/gtk_contracts.rs`, `.github/workflows/ci.yml`, `tools/mcp/src/verify.rs`, `crates/nrg/tests/win32_contracts.rs`, `crates/nrg-mock/src/e2e.rs` | partial | `B-753` |
| CL-032 | Label alignment and wrapping: Mock state and GTK/Pango have runtime tests; Win32 measured GDI wrapping is cross-target compile-checked pending Windows runtime verification; Cocoa reports typed unsupported capabilities | `docs/reference/widget-reference.md`, `docs/quality/testing-matrix.md` | native-smoke | `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs`, `crates/nrg-mock/src/lib.rs`, `crates/nrg-core/src/backend_support/label_wrap.rs`, `crates/nrg-gtk/src/lib.rs`, `crates/nrg-win32/src/lib.rs`, `crates/nrg/tests/functional_flow.rs` | partial | — |
| CL-034 | RichText widget and MarkPad markdown editor: Mock and GTK4 backends support text formatting runs, caret-projected drag-and-drop of URLs/text/files, clipboard image paste, and inline flow images; Win32 RichEdit and Cocoa NSTextView have cross-target compile-checked backends | `docs/reference/widget-reference.md`, `README.md`, `CHANGELOG.md` | native-smoke | `crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs`, `crates/nrg-mock/src/lib.rs`, `crates/nrg-gtk/src/lib.rs`, `crates/nrg-win32/src/lib.rs`, `crates/nrg-cocoa/src/lib.rs`, `apps/nrg-examples/examples/gui_markpad.rs`, `crates/nrg/tests/functional_flow.rs` | partial | — |
| CL-035 | Win32 automatic layout honours `set_min_size` as a size floor: a min-size-only widget lays out at `max(natural, minimum)` rather than falling back to its natural size, with a native contract test plus Mock forwarding coverage; GTK4 and Cocoa still size such children from `set_size` or natural size (documented divergence, cross-target compile evidence only) | `docs/reference/widget-reference.md`, `docs/guides/resize-guidelines.md` | native-smoke | `crates/nrg-core/src/ui.rs`, `crates/nrg-win32/src/lib.rs`, `crates/nrg-mock/src/lib.rs`, `crates/nrg/tests/functional_flow.rs` | partial | — |
| CL-033 | Lean embedding configuration and binary footprint budgets: OS-specific Cargo manifests with default-features disabled, size-optimized release profiles, headless MockBackend dev-dependencies, and binary size budgets under 1.5 MB stripped / 0.9 MB with z+lto+abort | `README.md`, `docs/guides/embedding-nrg.md` | measured | `docs/guides/embedding-nrg.md`, `scripts/measure_binary_size.sh`, `docs/benchmarks/benchmark-results.md` | supported | — |
| CL-036 | Cocoa live grid column replacement, dynamic menu mutation and icon-only toolbar accessible labels have main-thread native readback; GTK/Win32 toolbar-name parity remains pending and screenshot presence is not whole-backend parity | `docs/platforms/macos.md`, `book/part-3-backends/ch-21-cocoa-backend.md` | native-smoke | `crates/nrg-cocoa/examples/grid_column_refresh_smoke.rs`, `crates/nrg-cocoa/examples/dynamic_menu_smoke.rs`, `crates/nrg-cocoa/examples/toolbar_accessibility_smoke.rs`, `crates/nrg-cocoa/src/lib.rs` | partial | `B-1034` |

| CL-037 | CAP-008 window options/popup lifecycle, CAP-009 bounded MIME sessions and CAP-010 virtual-clock timers have shared vocabulary, validation and deterministic Mock coverage; native extensions, previews, motion and playback remain unimplemented | `docs/reference/widget-reference.md`, `book/part-3-backends/ch-18-mock-backend.md` | mock-test | `crates/nrg-core/src/windowing.rs`, `crates/nrg-core/src/drag.rs`, `crates/nrg-core/src/timer.rs`, `crates/nrg-mock/src/lib.rs` | partial | `B-1046`, `B-1047`, `B-1048`, `B-1049`, `B-1050`, `B-1051` |

## Maintenance

- Add a row whenever a new public claim lands (README, docs index, testing
  matrix, gallery copy, release notes); the row is part of the change, not a
  follow-up.
- Move a row to `supported` only when its evidence level is runtime-backed and
  the open items are closed and delisted.
- The guard checks structure and resolvable artifacts; wording is reviewed
  manually via the claim-evidence step in `docs/quality/release-checklist.md`.
