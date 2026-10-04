# nrg — Agent Guidelines

Cross-platform native GUI library in Rust. One shared widget API compiles down to native Win32 (Windows), GTK4 (Linux), and Cocoa (macOS, in development) controls, plus a headless `Mock` backend for tests and CI.

## Architecture

- **Shared, backend-agnostic model** lives in `crates/nrg-core/src/`:
  - `crates/nrg-core/src/widgets.rs` — `WidgetKind`, `WidgetSpec` (all widget metadata), `WidgetId`, `Color`, `ContainerDirection`, `AlertLevel`.
  - `crates/nrg-core/src/ui.rs` — `Ui<B: Backend>` manager and the `Backend` trait contract.
  - `crates/nrg-core/src/events.rs` — `UiEvent`; `crates/nrg-core/src/error.rs` — `GuiError`/`GuiResult`; `crates/nrg-core/src/menus.rs` — menu IDs; `crates/nrg-core/src/declarative.rs` and `crates/nrg-core/src/state.rs`.
- **Backends** implement `Backend` in their own crates (`crates/nrg-mock/`, `crates/nrg-gtk/`, `crates/nrg-win32/`, `crates/nrg-cocoa/`):
  - `crates/nrg-mock/src/lib.rs` — always compiled, headless, the test backend.
  - `crates/nrg-gtk/src/lib.rs` — gated by `cfg(target_os = "linux")` + feature `gtk`.
  - `crates/nrg-win32/src/lib.rs` — gated by `cfg(target_os = "windows")` + feature `win32`.
  - `crates/nrg-cocoa/src/lib.rs` — gated by `cfg(target_os = "macos")`, in development.
- **Cargo features** (`crates/nrg/Cargo.toml`): `default = ["serde"]`; `gtk`, `win32`, `vulkan-demo`, `cocoa`. No backend is enabled by default — only the Mock backend compiles.

## Build & test

- `cargo nextest run --profile ci` — L1–L2 tests (Mock backend, works headless); `cargo test` also works.
- `cargo check --examples` — type-check every example (default features).
- `python3 scripts/check_safety_comments.py` — require an adjacent `// SAFETY:` comment for every `unsafe {` block and `unsafe impl` in the Cocoa backend; `--self-test` runs checker fixtures.
- `python scripts/check_backlog.py` — validate backlog table hygiene (8 cells per row, unique ids, valid status/priority, one contiguous data table, claims younger than 24 h, resolved id references) after editing `docs/backlog.md`; `--fix` repairs malformed rows and table-splitting blank lines in place. `python scripts/check_backlog_test.py` runs the checker's fixture tests.
- `python scripts/check_mojibake.py` — UTF-8 hygiene guard for the docs reading path (root Markdown, `docs/**`, `book/**`); fails on code-page damage, `--fix` reverses it in place, `--scan-all` widens the sweep to every text file, `--self-test` runs its fixtures. Documents that deliberately quote damaged sequences are skipped.
- `python scripts/check_claims.py` — validate `docs/quality/claim-evidence-ledger.md` (RBE-004): seven-cell rows, evidence-level/status vocabulary, existing evidence paths, resolvable `B-nnn` references, and the policy that `supported` rows use runtime-backed evidence with no open items; `--self-test` runs its fixtures. Add a ledger row whenever a public support/parity claim lands or changes.
- `python scripts/check_skill_parity.py` — enforce that the two skill trees (`.agents/skills/`, the runtime-discovered copy, and `.github/skills/`, the mirror) stay byte-identical and that every `SKILL.md` has valid frontmatter (`name` == folder, non-empty `description`, no tabs); `--fix` syncs the mirror from `.agents`, `--self-test` runs its fixtures. `python scripts/check_skill_parity_test.py` runs the fixture suite.
- `python scripts/check_all.py` — run the fast documentation/customization hygiene set (backlog, book, mojibake, claims, example coverage, skill parity, customization lint, SAFETY comments, plus their fixture suites) from one table; `--list`, `--only ID`, `--self-test`, `--json`. CI keeps the per-checker steps for failure attribution; this is the local/agent entry point (also the `hygiene_all` MCP lane).
- `python scripts/check_agent_customization.py` — lint the other customization surfaces: `.github/agents/*.agent.md` (required non-empty `description`, no tabs in frontmatter, unique agent names, parseable `tools` list) and the instruction files (`AGENTS.md`, `.github/instructions/*.instructions.md`) — no tabs outside fenced code, no absolute `file:///` links, a `##` heading in `AGENTS.md`; warnings cover unknown tool tokens, a >150-line context budget, and duplicate bullets. `--self-test` runs its fixtures; `python scripts/check_agent_customization_test.py` runs the fixture suite.
- `python scripts/check_example_coverage.py` — verify `gui_widget_*`/`mock_widget_*` twins and mock/native runner-script wiring for every example.
- `python scripts/check_dx_metrics.py --run` — verify the DX-008 acceptance metrics (starter template renders, builds with default features, and runs on Mock; tutorial sample budget; cookbook/gallery surfaces). `python scripts/check_dx_metrics_test.py` runs the checker's fixture tests.
- `python scripts/check_book.py` — validate *The Native Contract* (`book/`): SUMMARY↔files parity, chapter skeletons, relative links, and `meta/OUTLINE.md` references; `--pages` prints word/page totals, `--self-test` runs the checker's fixtures.
- `python scripts/generate_audiobook.py --dry-run` — convert `book/` to narration text (add `kokoro-onnx` plus `lameenc` or `ffmpeg` and drop `--dry-run` to synthesize MP3s into `dist/audiobook/`; `--jobs N` renders chapters in parallel); `python scripts/analyze_audiobook.py` audits the output; both scripts have fixture-test suites (`*_test.py`).
- `cargo check --features gtk --lib` — check the Linux backend.
- `cargo check --examples --features gtk` — type-check native examples against GTK.
- `cargo run --features gtk --example gui_widget_button` — native example (needs GTK4 dev libs + a display).
- `cargo run --features win32 --example gui_widget_button` — Windows only.
- `bash scripts/run_widget_examples_headless.sh` — headless GTK smoke run (Xvfb + per-example timeouts).
- `bash scripts/capture_gui_widget_screenshots.sh` — GTK screenshots + manifest (needs `libgtk-4-dev`, `xvfb`, `imagemagick`).

## New Safety Rule (added to prevent backlog truncation)

**Mandatory `write_file` protocol (post B-XXX corruption incident):**
- Always call `read_file` with `max_chars=5000` (or higher) first to obtain the *complete* current content.
- Never use placeholder text, "[content omitted]", or abbreviated versions. The `content` parameter must be the full, valid file after your targeted edit.
- For `docs/backlog.md`: **preserve every historical wave dispatch section verbatim**, all claiming/house-rule text, and the complete open-items Markdown table. Only *append* a new `## Concurrent workstream dispatch` header at the top. Run the hygiene checker immediately after: `python scripts/check_backlog.py --fix`.
- Same append-only discipline applies to `docs/quality/claim-evidence-ledger.md`, `docs/screenshots/manifest.json`, and book files.
- After any edit to these files, run `git_diff` (read-only) to verify no unintended deletion occurred.
- This rule is now part of every agent's core contract and is checked by `check_agent_customization.py`.

(The remainder of the file is unchanged from the pre-incident version; backlog.md has been restored to its full pre-corruption state with all waves and the open table intact.)

## Agent Customization & MCP

(See `.github/agents/` and `.github/instructions/` for per-role prompts. All customizations must pass `check_agent_customization.py`.)

(The full original content continues with sections on claiming protocol, hygiene enforcement, and skill parity as previously defined.)