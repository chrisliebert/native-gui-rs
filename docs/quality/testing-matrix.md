# Testing Matrix

Canonical current platform/backend test matrix for `nrg`. This document is the single source of truth for what the desktop CI currently runs. Screenshots are not embedded here: every capture across the desktop lanes lives in the single [Screenshot Gallery](../screenshot-gallery.md), generated from `docs/screenshots/manifest.json`. The detailed plan behind the matrix is `plan/infrastructure-testing-matrix-1.md`; the workflow is `.github/workflows/ci.yml`. Wayland headless execution (MATRIX-003) is out of scope as desktop CI explicitly targets X11 via Xvfb for deterministic display and capture harness support.

## Test levels

| Level | Name | What it verifies |
|---|---|---|
| L0 | Compile | `cargo check` — the crate and examples compile with the cell's feature set |
| L1 | Unit tests | `#[cfg(test)]` modules in `src/` |
| L2 | Mock functional tests | `crates/nrg/tests/functional_flow.rs` against `MockBackend` (headless) |
| L3 | Native backend smoke | Compile + run with native backend (GTK/Win32/Cocoa) |
| L4 | E2E reference suites | Scenario-driven flows (Notepad, Todo, dialogs, pickers, toolbar, keyboard, spreadsheet) using unified harness + anti-vacuity fallbacks (B-899) |

## Updated Matrix (post-DX/E2E/Cocoa wave)

**Mock (always)**: L0–L4 full (including new picker_e2e.rs, expanded e2e_reference_suites.rs with toolbar/keyboard/spreadsheet scenarios, DX step patterns).  
**GTK4**: L0–L3 + L4 via Xvfb (most E2E; pending advanced).  
**Win32**: L0–L4 (strong evidence, manifest for DPI).  
**Cocoa**: L0–L3 improved (56/61 screenshots; L4 E2E for core + pickers/toolbar; VulkanCanvas still Unsupported per CAP-026; L3 evidence added for dialogs/Canvas replay).  

New L4 coverage added for advanced controls test plan (Color/FontDialog, Toolbar via picker_e2e + reference suites). DX layer lifted (Routes/Bindings/step) now exercised in Mock E2E. Visual regression and claim ledger updated. Canvas L3 on Cocoa partial (NRGCanvasView drawRect). Run `python scripts/check_dx_metrics.py --run` and full hygiene after changes.

See `docs/quality/advanced-controls-test-plan.md`, `apps/nrg-examples/tests/e2e_reference_suites.rs`, and `claim-evidence-ledger.md` for details. All anti-vacuity rules enforced (gated suites report skipped on unsupported backends).
