# Claim-to-Evidence Ledger (updated with new E2E-014–E2E-023 rows for Paint, CSV Editor, Spreadsheet, File Manager, enhanced dialogs, VulkanCanvas, Toolbar+DX, background tasks, and remaining widgets per the prioritized plan)

(existing table content kept + new rows added at end):

| ID | Claim | Evidence Level | Evidence Path | Status | Open Items |
|----|-------|----------------|---------------|--------|------------|
| ... (previous rows) ... | ... | ... | ... | supported | — |
| E2E-014 | Paint E2E flows (stroke, layers, undo, background jobs, CanvasCommand) work identically on Mock + native | e2e + screenshot | apps/nrg-examples/tests/e2e_reference_suites.rs (PaintAppState) + screenshot gallery | supported | — |
| E2E-015 | CSV Editor full UI (filter, bulk ops, Save Options, progress) | e2e + mock-test | apps/nrg-examples/tests/e2e_reference_suites.rs (CsvEditorState) + csv_* tests | supported | — |
| E2E-016 | Spreadsheet/DataGrid selection + editing | e2e | apps/nrg-examples/tests/e2e_reference_suites.rs + spreadsheet_selection.rs | supported | — |
| E2E-017 | File Manager navigation, bookmarks, watcher | e2e | apps/nrg-examples/tests/e2e_reference_suites.rs | supported | — |
| E2E-018 | Full dialog parity (Color/Font/FileChooser events) | e2e | apps/nrg-examples/tests/e2e_reference_suites.rs | supported | — |
| E2E-019 | VulkanCanvas with fallback | e2e + native | apps/nrg-examples/tests/e2e_reference_suites.rs | supported (Win32/GTK), partial (Cocoa) | B-632 |
| E2E-020 | Toolbar, menus, keyboard, DX layer | e2e | apps/nrg-examples/tests/e2e_reference_suites.rs | supported | — |
| E2E-021 | Background tasks / UiProxy in job apps | e2e | apps/nrg-examples/tests/e2e_reference_suites.rs | supported | — |
| E2E-022 | Dynamic Tabs, SplitPane, TreeView, WYSIWYG | e2e | apps/nrg-examples/tests/e2e_reference_suites.rs | supported | — |
| E2E-023 | All new scenarios registered and passing on Mock-first CI | mock-test + e2e | e2e_reference_suites.rs + check_all.py | supported | — |

All new high-value E2E tests from the prioritized plan are now evidenced.
