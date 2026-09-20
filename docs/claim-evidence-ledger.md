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
reads the claim, and the release checklist (`docs/release-checklist.md`) keeps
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
| CL-001 | Windows backend uses real Win32 controls via `windows-rs` | `README.md`, `docs/testing-matrix.md` | native-smoke | `src/backend/windows_win32.rs`, `scripts/capture_windows_screenshots.ps1` | supported | — |
| CL-002 | Linux backend uses real GTK4 controls via `gtk4-rs` | `README.md`, `docs/testing-matrix.md` | native-smoke | `src/backend/linux_gtk.rs`, `scripts/capture_linux_screenshots.sh` | supported | — |
| CL-003 | Headless Mock backend for deterministic tests and CI | `README.md`, `docs/testing-matrix.md` | mock-test | `src/backend/mock.rs`, `tests/functional_flow.rs` | supported | — |
| CL-004 | macOS Cocoa backend exists and is in active development | `README.md`, `docs/macos.md` | mock-test | `src/backend/macos_cocoa.rs`, `cargo test --features cocoa-backend --lib backend::macos_cocoa::tests` | in-development | `B-150`, `B-200`, `B-441`, `B-443`, `B-479`, `B-480` |
| CL-005 | Android and iOS are not supported backends today; planned v2+ program | `README.md`, `docs/mobile-platform-five-year-plan.md` | planned | `docs/mobile-platform-five-year-plan.md` | planned | `B-101` |
| CL-006 | Screenshot gallery covers every example with per-lane cells, pending cells marked | `README.md`, `docs/screenshot-gallery.md` | screenshot | `docs/screenshot-gallery.md`, `scripts/update_screenshot_gallery.py`, `scripts/capture_linux_xfce4_screenshots.sh` | partial | `B-438`, `B-447`, `B-449`, `B-450`, `B-473` |
| CL-007 | Portable ColorDialog: shared RGBA data, events, deterministic Mock injection | `README.md`, `docs/widget-reference.md` | mock-test | `src/pickers.rs`, `docs/widget-reference.md` | partial | `B-095` |
| CL-008 | Portable FontDialog: shared data, events, deterministic Mock injection | `README.md` | mock-test | `src/pickers.rs` | partial | `B-097` |
| CL-009 | Portable toolbar with stable ids and the native Win32 composition | `README.md`, `docs/widget-reference.md` | native-smoke | `src/toolbar.rs`, `examples/gui_widget_toolbar.rs` | partial | `B-391`, `B-392` |
| CL-010 | Desktop accessibility semantics across backends (CAP-001) | `docs/testing-matrix.md`, `docs/cookbook.md` | runtime-at | `src/access.rs`, `docs/testing-matrix.md`, `docs/accessibility/gtk-atspi-2026-09-19.txt` | partial | `B-207` |
| CL-011 | Theming and art provider with native application (CAP-004) | `docs/cookbook.md`, `docs/testing-matrix.md` | screenshot | `src/theme.rs`, `docs/screenshots/windows/widgets/gui_widget_theme.png` | partial | `B-230`, `B-231` |
| CL-012 | Focus, tab order, and keyboard input contract (CAP-002) | `docs/cookbook.md`, `docs/widget-reference.md` | native-smoke | `src/focus.rs`, `examples/gui_taborder.rs` | partial | `B-224`, `B-225` |
| CL-013 | Display and monitor metrics (CAP-005) | `docs/widget-reference.md` | native-smoke | `src/displays.rs` | partial | `B-516` |
| CL-014 | Advanced controls program (PropertyGrid, StyledText, optional WebView) | `docs/advanced-controls-five-year-plan.md` | planned | `src/advanced.rs`, `docs/advanced-controls-five-year-plan.md` | planned | `B-071`, `B-077`, `B-084` |
| CL-015 | Footprint measured at 0.7 MB binary / 16 MB RSS, no browser runtime | `README.md` | measured | `docs/benchmark-results.md` | partial | `B-343` |
| CL-016 | VulkanCanvas provides a native GPU host surface beside ordinary controls | `README.md` | native-smoke | `src/widgets.rs`, `examples/gui_vulkan_paint.rs` | partial | `B-436` |
| CL-017 | App-style example pairs ship for file manager, paint, photo gallery, and WYSIWYG | `README.md`, `docs/example-gallery.md` | screenshot | `examples/gui_file_manager.rs`, `docs/screenshots/windows/apps/gui_file_manager.png` | partial | `B-338`, `B-448` |
| CL-018 | *The Native Contract* documents the shared contract and its maintenance | `book/README.md`, `docs/README.md` | measured | `book/SUMMARY.md`, `scripts/check_book.py` | partial | `B-377` |
| CL-019 | The composed showcase application demonstrates the portable surface in one window (thirteen pages) | `README.md` example table, `docs/testing-matrix.md`, `docs/showcase-app-design.md` | screenshot | `examples/gui_showcase.rs`, `examples/mock_showcase.rs`, `docs/screenshots/linux-xfce4/apps/gui_showcase.png` | partial | `B-507`, `B-508` |
| CL-020 | Checkable and radio menu items with per-lane rendering (CAP-027) | `docs/widget-reference.md`, `docs/widget-expansion-roadmap.md` | native-smoke | `src/menus.rs`, `src/ui.rs`, `tests/functional_flow.rs`, `src/backend/linux_gtk.rs` | partial | `B-538` |

## Maintenance

- Add a row whenever a new public claim lands (README, docs index, testing
  matrix, gallery copy, release notes); the row is part of the change, not a
  follow-up.
- Move a row to `supported` only when its evidence level is runtime-backed and
  the open items are closed and delisted.
- The guard checks structure and resolvable artifacts; wording is reviewed
  manually via the claim-evidence step in `docs/release-checklist.md`.
