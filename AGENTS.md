# native-gui-rs — Agent Guidelines

Cross-platform native GUI library in Rust. One shared widget API compiles down to native Win32 (Windows), GTK4 (Linux), and Cocoa (macOS, in development) controls, plus a headless `Mock` backend for tests and CI.

## Architecture

- **Shared, backend-agnostic model** lives in `src/`:
  - `src/widgets.rs` — `WidgetKind`, `WidgetSpec` (all widget metadata), `WidgetId`, `Color`, `ContainerDirection`, `AlertLevel`.
  - `src/ui.rs` — `Ui<B: Backend>` manager and the `Backend` trait contract.
  - `src/events.rs` — `UiEvent`; `src/error.rs` — `GuiError`/`GuiResult`; `src/menus.rs` — menu IDs; `src/declarative.rs` and `src/state.rs`.
- **Backends** implement `Backend` in `src/backend/`:
  - `mock.rs` — always compiled, headless, the test backend.
  - `linux_gtk.rs` — gated by `cfg(target_os = "linux")` + feature `gtk-backend`.
  - `windows_win32.rs` — gated by `cfg(target_os = "windows")` + feature `windows-backend`.
  - `macos_cocoa.rs` — gated by `cfg(target_os = "macos")`, in development.
- **Cargo features** (`Cargo.toml`): `default = []`; `gtk-backend`, `windows-backend`, `vulkan-demo`, `cocoa-backend`. No backend is enabled by default — only the Mock backend compiles.

## Build & test

- `cargo test` — run tests (Mock backend, works headless).
- `cargo check --examples` — type-check every example.
- `cargo check --features gtk-backend --lib` — check the Linux backend.
- `cargo run --example mock_demo` — headless demo.
- `cargo run --features gtk-backend --example gui_widget_button` — native example (needs GTK4 dev libs + a display).
- `cargo run --features windows-backend --example gui_widget_button` — Windows only.
- `bash scripts/run_mock_widget_examples.sh` — run all mock examples.
- `bash scripts/capture_gui_widget_screenshots.sh` — GTK screenshots (needs `libgtk-4-dev`, `xvfb`, `imagemagick`).

Full CI matrix: `.github/workflows/ci.yml`.

## Conventions

- **Mock first, then parity.** New behavior must work in `mock.rs` + at least one native backend. `CONTRIBUTING.md` expects Mock + GTK + Win32 parity before a widget is considered done.
- **`Ui::set_*` pattern.** Look up the `WidgetSpec`, validate the widget kind, update the field, then forward to `self.backend.set_*(...)`. Backend methods repeat the kind guard and return `GuiError::UnsupportedWidget`.
- **Additive changes.** Keep the public API small and backend-agnostic; prefer new `WidgetKind` variants + `WidgetSpec` metadata over per-backend APIs.
- **Examples come in pairs.** `examples/gui_widget_<name>.rs` (native) and `examples/mock_widget_<name>.rs` (headless), one capability per file.
- **Platform work lives in the library, never in examples.** Example code may only use the shared `Ui`/`Backend` API. If an app needs behavior the API doesn't provide (Win32 message handling, GTK CSS, layout-on-resize, …), build it into the library with Mock + GTK + Win32 parity first, then consume it from the example. No `#[cfg(target_os = ...)]` workarounds inside examples.
- **App examples share a backend-agnostic core in `examples/common/`.** Put state, layout, rendering, and persistence in a shared module (e.g. `common/todo_board.rs`), with thin native (`gui_*`) and headless (`mock_*`) entry points — the same pattern as `common/platform_backend.rs`. This separates infrastructure/native concerns from application concerns.
- **Examples must compile with default features.** CI runs `cargo check --examples` with no features enabled; fully `#[cfg]`-gate native code behind backend features and keep a fallback `fn main()`.
- **Improvement loop.** Treat every example/doc edit as an API audit: whenever you notice a parity gap or missing capability, prefer fixing it in the library, file a `docs/backlog.md` item for anything deferred, and surface these suggestions to the user proactively.
- **Tests.** Mock functional tests in `tests/functional_flow.rs` (`MockBackend::default()`, `Ui::new`, `create`/`attach`/`show`, assert via `widget_count()`, `widget(...)`, `backend().shown`).
- **Doc-first.** For new widgets/APIs update `docs/widget-expansion-roadmap.md` before writing code; keep `docs/widget-reference.md` and the README widget table in sync.

- Win32 `set_background_color` is currently stored but not painted on child controls (GTK paints via CSS) — visual parity is tracked in the backlog; keep example styling tolerant of both behaviors.
## Gotchas

- Default features are empty, so code behind `gtk-backend`/`windows-backend`/`vulkan-demo` is not analyzed unless the feature is passed. The Rust MCP server (`.vscode/mcp.json`) is configured with `--features gtk-backend` (Linux-specific).
- `gtk-backend` is Linux-only and `windows-backend` is Windows-only via `[target...]` gates in `Cargo.toml` — never enable both on one OS.
- Use the `rust_analyzer_*` MCP tools for hover, definition, references, and diagnostics instead of guessing.

## Key docs

- `prd.md` — canonical v1.0 product requirements (`GH-001`–`GH-019` user stories); source of truth for scope decisions.
- `docs/widget-expansion-roadmap.md` — source of truth for new widget design.
- `docs/widget-reference.md` — per-widget API reference.
- `docs/test-plan.md` — test conventions.
- `plan/infrastructure-testing-matrix-1.md` — platform/backend test matrix (`MATRIX-001`…`MATRIX-007`) and test levels `L0`–`L4`. Use the `test-matrix` skill to detect the platform, run the applicable cells, and decide the next step.
- `CONTRIBUTING.md` — workflow and PR checklist.
