# Backlog

Single shared backlog for all development work in `native-gui-rs`. Multiple agents may work from this file concurrently — see the claiming rules at the bottom. Keep rows additive; never delete history rows.

## Status legend

- `open` — available to claim
- `claimed` — an agent is working it (do not touch)
- `done` — completed and verified

## Priority order

- **P0** — blocks build/tests right now
- **P1** — next up
- **P2** — planned

## Items

| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |
|----|----------|------|--------|--------|------------|------|----------------|
| B-001 | P0 | Fix `examples/gui_vulkan_paint.rs`: gate the `vulkan_cube::create_cube_renderer` call (~line 1359) behind `#[cfg(feature = "vulkan-demo")]`; `vulkan_cube` is already feature-gated at line 28, and a `#[cfg(not(feature = "vulkan-demo"))]` fallback exists right below the call | test-matrix run 2026-09-07 (E0433 in `cargo check --examples --features gtk-backend`) | done | backlog-dev 2026-09-07 20:46 UTC | Gate the renderer-init statement with `#[cfg(feature = "vulkan-demo")]` | DONE 2026-09-07 20:50 UTC. Added the gate in `examples/gui_vulkan_paint.rs`. Verified: `cargo check --example gui_vulkan_paint` PASS, `--features gtk-backend` PASS, `cargo test --lib` 37/37 PASS, `cargo test --test functional_flow` 3/3 PASS. Full `cargo check --examples` now fails only on B-002's three examples. Third planned combo (`gtk-backend,vulkan-demo`) still fails on a pre-existing issue (un-gated `windows` imports in `mod vulkan_cube`) → tracked as B-008 |
| B-002 | P0 | Fix `examples/common/platform_backend.rs`: provide `NativeBackend` + `make_backend` when no backend feature is active so `gui_notepad`, `gui_calculator`, `gui_declarative_demo` compile under default `cargo check --examples` | test-matrix run 2026-09-07 (E0425/E0432, default features) | done | backlog-dev 2026-09-07 20:52 UTC | Apply the codebase's backend-feature gating pattern to the 3 examples (cfg-gate `mod platform_backend`, imports, and backend-dependent items; add the no-backend fallback `fn main`) | DONE 2026-09-07 21:00 UTC. `gui_notepad`/`gui_declarative_demo`: cfg-gated imports + module + `main`, added fallback `main` (removed dead `use platform_backend::NativeBackend`). `gui_calculator`: cfg-gated module/imports/`add_button_row`/`CalculatorState`/`button_color` (its mains were already gated). Verified: `cargo check --examples` PASS (0 warnings), `--features gtk-backend` PASS, `cargo test` PASS, `cargo test --no-default-features --features gtk-backend` PASS. Remaining gui_calculator warnings are pre-existing (main-loop lints) |
| B-003 | P1 | TASK-001: create `docs/testing-matrix.md` — canonical matrix table (`MATRIX-001`…`MATRIX-007`), L0–L4 taxonomy, per-feature screenshot gallery | `plan/infrastructure-testing-matrix-1.md` | open | | | |
| B-004 | P1 | TASK-018: add `.config/nextest.toml` with `ci` profile (`fail-fast = false`, `retries = 1`, JUnit path `junit.xml`) | `plan/infrastructure-testing-matrix-1.md` | open | | | |
| B-005 | P1 | TASK-013: create `scripts/run_widget_examples_headless.sh` — run each `gui_*` example under `xvfb-run` with a 20s per-example timeout; timeout exit is success | `plan/infrastructure-testing-matrix-1.md` | open | | | Needs `xvfb` locally (not installed yet) |
| B-006 | P2 | TASK-014/TASK-015: emit `docs/screenshots/widgets/manifest.json` from the capture script; add `scripts/verify_screenshot_manifest.sh` (example ⇄ screenshot ⇄ gallery checks) | `plan/infrastructure-testing-matrix-1.md` | open | | | Needs ImageMagick locally (not installed yet) |
| B-007 | P2 | Widget roadmap: implement the next unfinished tier item from `docs/widget-expansion-roadmap.md` via the `add-widget` skill | `docs/widget-expansion-roadmap.md` | open | | | |
| B-008 | P1 | Fix `examples/gui_vulkan_paint.rs` `mod vulkan_cube` for Linux `vulkan-demo`: gate the four `use windows::...` imports (lines 35–38) and the Win32 mouse-input block in `draw_frame` (GetAsyncKeyState/GetCursorPos/ScreenToClient) behind `#[cfg(target_os = "windows")]`; decide the non-Win32 input strategy | B-001 verification 2026-09-07 (`cargo check --example gui_vulkan_paint --features gtk-backend,vulkan-demo` → E0433 `windows` crate on Linux) | claimed | backlog-dev 2026-09-07 20:56 UTC | Gate the `windows` imports + Win32 mouse block with `#[cfg(all(target_os = "windows", feature = "windows-backend"))]`; make `hwnd` extraction non-panicking (`_ => 0`); non-Win32 = cube renders without mouse input. Verify: `cargo check --example gui_vulkan_paint --features gtk-backend,vulkan-demo` + the existing gates | Also the `hwnd` match in `main` panics on non-Win32 handles at runtime |

## Claiming rules

1. Only claim rows with `Status: open`.
2. **Re-read this file immediately before claiming.** Set `Status` to `claimed`, put your agent name + UTC timestamp in `Claimed by`, and a short plan in `Plan`. Verify your edit is present before starting any work.
3. Work exactly one item at a time. Set `Status: done` (with result summary in `Notes / Result`) before claiming the next.
4. Never edit another agent's `claimed` row. A `claimed` row with no update for 24 hours may be taken over — note the reassignment in `Notes / Result`.
5. New items: assign the next free `B-xxx` ID and set `Source` to the document or failing run that justifies the item.
