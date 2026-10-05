# Testing Matrix (updated post E2E expansion)

## Test levels (refreshed)

| Level | Name | What it verifies | Coverage |
|-------|------|------------------|----------|
| L0 | Compile | cargo check | All examples, including new E2E |
| L1 | Unit | src/ tests | Core |
| L2 | Mock functional | functional_flow.rs + mock_* + e2e on Mock | **Strong** (now includes Paint, CSV, Spreadsheet via e2e_reference_suites.rs) |
| L3 | Native smoke | gui_* + e2e on GTK/Win32/Cocoa | Expanded with new Paint/CSV scenarios |
| L4 | Screenshots | gallery + manifest | Updated for new flows |
| L5 | E2E | e2e_reference_suites.rs (new Paint, CSV Editor, Spreadsheet, FileManager, Dialog, Vulkan, DX, background, widgets) | **Significantly improved** — highest-value items first per plan |

New E2E scenarios (E2E-014 Paint highest priority, then CSV, Spreadsheet, etc.) added to `apps/nrg-examples/tests/e2e_reference_suites.rs`. Mock remains primary CI path. Cocoa Vulkan still partial. Matrix, ledger, and check_example_coverage.py all synchronized with the 10-point plan.
