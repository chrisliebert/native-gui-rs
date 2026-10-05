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
- `cargo check -p nrg-builder --all-targets` — type-check the builder app, which is a workspace member but **not** in `default-members`, so `cargo test`, `cargo nextest run` and `cargo clippy --all-targets` skip it (B-887; CI now runs this step on the Mock cells).
- `python3 scripts/check_safety_comments.py` — require an adjacent `// SAFETY:` comment for every `unsafe {` block and `unsafe impl` in the Cocoa backend; `--self-test` runs checker fixtures.
- `python scripts/check_backlog.py` — validate backlog table hygiene (8 cells per row, unique ids, valid status/priority, one contiguous data table, claims younger than 24 h, resolved id references) after editing `docs/backlog.md`; `--fix` repairs malformed rows and table-splitting blank lines in place. `python scripts/check_backlog_test.py` runs the checker's fixture tests.
- `python scripts/check_mojibake.py` — UTF-8 hygiene guard for the docs reading path (root Markdown, `docs/**`, `book/**`); fails on code-page damage, `--fix` reverses it in place, `--scan-all` widens the sweep to every text file, `--self-test` runs its fixtures. Documents that deliberately quote damaged sequences are skipped.
- `python scripts/check_corruption.py` — placeholder-content corruption guard: fails when a tracked text file's body has been replaced by a "summary" that merely promises the real content is still there (for example a bracketed note that the full original content survives, an ellipsis-only `// ...` comment, or a claim that previous rows were retained), or with an ellipsis placeholder left in Rust source. A finding is a **P0**; repair by reading the good bytes from the revision that predates the corrupting commit (`git log --numstat --format='%h %s' -40`, then `git show <rev>:<path>`) and writing the file back — never patch the stub, and never use a destructive git command (`git restore`/`checkout`/`reset`). `--self-test` runs its fixtures. Run at `dev-cycle` Phase 0 and after every wave.
- `python scripts/check_content_shrink.py` — content-mass shrink guard (B-888). The signature guard above cannot see a file whose body was replaced by plausible prose; this one scans the newest commit (or `--scan-last N`) for tracked text files that lost more than half their lines with no rename/copy and no matching rewrite, still present in the tree. Incidents already triaged and repaired are listed in `scripts/content-shrink-allowlist.txt` and reported as `known` so only new damage fails. `--self-test` runs its fixtures.
- `python scripts/check_claims.py` — validate `docs/quality/claim-evidence-ledger.md` (RBE-004): seven-cell rows, evidence-level/status vocabulary, existing evidence paths, resolvable `B-nnn` references, and the policy that `supported` rows use runtime-backed evidence with no open items; `--self-test` runs its fixtures. Add a ledger row whenever a public support/parity claim lands or changes.
- `python scripts/check_skill_parity.py` — enforce that the two skill trees (`.agents/skills/`, the runtime-discovered copy, and `.github/skills/`, the mirror) stay byte-identical and that every `SKILL.md` has valid frontmatter (`name` == folder, non-empty `description`, no tabs); `--fix` syncs the mirror from `.agents`, `--self-test` runs its fixtures. `python scripts/check_skill_parity_test.py` runs the fixture suite.
- `python scripts/check_all.py` — run the fast documentation/customization hygiene set (backlog, book, mojibake, corruption, claims, example coverage, skill parity, customization lint, SAFETY comments, plus their fixture suites) from one table; `--list`, `--only ID`, `--self-test`, `--json`. CI keeps the per-checker steps for failure attribution; this is the local/agent entry point (also the `hygiene_all` MCP lane).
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
- `bash scripts/capture_gui_widget_screenshots.sh` — GTK screenshots + manifest (needs `libgtk-4-dev`, `xvfb`, `imagemagick`); then `bash scripts/verify_screenshot_manifest.sh`.

Full CI matrix: `.github/workflows/ci.yml`.

## Conventions

- **Mock first, then parity.** New behavior must work in `mock.rs` + at least one native backend. `CONTRIBUTING.md` expects Mock + GTK + Win32 parity before a widget is considered done.
- **`Ui::set_*` pattern.** Look up the `WidgetSpec`, validate the widget kind, update the field, then forward to `self.backend.set_*(...)`. Backend methods repeat the kind guard and return `GuiError::UnsupportedWidget`.
- **Additive changes.** Keep the public API small and backend-agnostic; prefer new `WidgetKind` variants + `WidgetSpec` metadata over per-backend APIs.
- **Native examples + headless tests.** One native example per capability (`apps/nrg-examples/examples/gui_widget_<name>.rs`); headless coverage lives in `#[cfg(test)]` modules and `crates/nrg/tests/functional_flow.rs` (Mock backend) — no `mock_*` example binaries.
- **Platform work lives in the library, never in examples.** Example code may only use the shared `Ui`/`Backend` API. If an app needs behavior the API doesn't provide (Win32 message handling, GTK CSS, layout-on-resize, …), build it into the library with Mock + GTK + Win32 parity first, then consume it from the example. No `#[cfg(target_os = ...)]` workarounds inside examples.
- **App examples share a backend-agnostic core in `apps/nrg-examples/examples/common/`.** Put state, layout, rendering, and persistence in a shared module (e.g. `common/todo_board.rs`), with thin native (`gui_*`) and headless (`mock_*`) entry points — the same pattern as `common/platform_backend.rs`. This separates infrastructure/native concerns from application concerns.
- **Examples must compile with default features.** CI runs `cargo check --examples` with no features enabled; fully `#[cfg]`-gate native code behind backend features and keep a fallback `fn main()`.
- **Time discipline.** Never block on long blind `sleep`s (at most ~60 s per wait). When waiting on agents, captures, or builds, run them in the background, rely on completion notifications, and do independent work (gate finished rows, draft next steps, review diffs) between short status checks.
- **Improvement loop.** Treat every example/doc edit as an API audit: whenever you notice a parity gap or missing capability, prefer fixing it in the library, file a `docs/backlog.md` item for anything deferred, and surface these suggestions to the user proactively.
- **The book.** `book/` is *The Native Contract*, the project's technical book (plain Markdown, mdBook-compatible, ~500-page first-edition target). Treat it as a first-class deliverable: any user-visible change (new widget, API/behavior change, capability landing, example rework, roadmap shift) must update the chapters that own the affected files (`book/meta/SOURCES.md`), refresh status/page counts in `book/meta/OUTLINE.md`, and append a maintenance entry to `book/meta/polish-log.md` — follow the `book-update` skill and `book/meta/STYLE.md`. Never overstate capability status; mirror `docs/quality/testing-matrix.md` and the backlog.
- **Release and product messaging.** Keep `CHANGELOG.md` current with meaningful implementation, documentation, testing, and tooling work; when capabilities or positioning change, review `README.md` so its marketing messaging remains accurate, clear, and compelling without overstating support.
- **Tests.** Mock tests in `#[cfg(test)]` modules (`crates/nrg-core/src/widgets.rs`, `crates/nrg-core/src/ui.rs`) and `crates/nrg/tests/functional_flow.rs` (`MockBackend::default()`, `Ui::new`, `create`/`attach`/`show`, assert via `widget_count()`, `widget(...)`, `backend().shown`). `crates/nrg/tests/functional_flow.rs::functional_all_widget_kinds_create_attach_show` must enumerate every `WidgetKind` variant.
- **Doc-first.** For new widgets/APIs update `docs/roadmaps/widget-expansion-roadmap.md` before writing code; keep `docs/reference/widget-reference.md` and the README widget table in sync.
- **Skills live in both trees.** `.agents/skills/<name>/SKILL.md` is the runtime-discovered copy (canonical) and `.github/skills/<name>/` is the mirror; every skill edit must update both, and `python scripts/check_skill_parity.py --fix` syncs the mirror if you forget. Never let the two diverge — agents load `.agents`, so a stale mirror hides defects (B-849).
- **Editor & working tree cleanliness (zero dirty buffers).** Agents and subagents must never leave files open with uncommitted or unsaved local changes that prompt the user with "Do you want to save..." dialogs. Every edit must be written cleanly to disk and verified. When a session, task, or wave concludes (or fails/aborts), the working tree must be cleanly finalized (`git status` clean) — either cleanly committed if accepted, or immediately cleaned up/restored (`git restore`) if aborted or conflicting. Never leave broken fragments or uncommitted clash debris on disk.

- Win32 `set_background_color` paints child controls via `WM_CTLCOLOR*` brush props (GTK paints via CSS) — keep example styling tolerant of per-backend differences.
## Gotchas

- Backend features are off by default, so code behind `gtk`/`win32`/`vulkan-demo` is not analyzed unless the feature is passed. `.vscode/mcp.json` is host-portable and starts two servers: `rust-analyzer-mcp` (resolved from `PATH`; install with `cargo install rust-analyzer-mcp`) and the workspace's own `ngrs-mcp` (`cargo run --quiet -p ngrs-mcp`; tools, security model, and the adopter guide live in `tools/mcp/README.md`). To keep backend code analyzed, add the matching backend feature to the `rustAnalyzer` args locally — `win32` on Windows, `gtk` on Linux (never both; see the wiring section in `tools/mcp/README.md`).
- `gtk` is Linux-only and `win32` is Windows-only via the `cfg(target_os = ...)` gates in the backend crates — never enable both on one OS.
- Use the `rust_analyzer_*` MCP tools for hover, definition, references, and diagnostics instead of guessing.
- **macOS lane limits.** Cross-check with `cargo check --target aarch64-apple-darwin --lib/--examples/--tests --features cocoa` (all work off-Mac since B-452 moved Criterion behind the optional `bench` feature; run benchmarks with `cargo bench --features bench`). Cocoa runtime behavior and screenshots are Mac-only — start from `docs/platforms/macos.md` section 6 and the `macos-verify` skill.

## Key docs

- `prd.md` — canonical v1.0 product requirements (`GH-001`–`GH-019` user stories); source of truth for scope decisions.
- `docs/roadmaps/widget-expansion-roadmap.md` — source of truth for new widget design.
- `docs/platforms/macos.md` — the single macOS/Cocoa document: requirements, detailed design + AppKit mapping, test plan, contributor runbook (session checklist, capture/re-capture loop), and bounty. Pair it with the `cocoa-backend` and `macos-verify` skills before any macOS session.
- `docs/reference/widget-reference.md` — per-widget API reference.
- `docs/quality/test-plan.md` — test conventions.
- `plan/infrastructure-testing-matrix-1.md` — platform/backend test matrix (`MATRIX-001`…`MATRIX-007`) and test levels `L0`–`L4`. Use the `test-matrix` skill to detect the platform, run the applicable cells, and decide the next step.
- `docs/quality/testing-matrix.md` — canonical live matrix and capture workflow (no images; every screenshot lives in `docs/screenshot-gallery.md`, the single generated visual gallery).
- `tools/mcp/README.md` — the `ngrs-mcp` MCP stdio server: `backlog_query`/`backlog_claim`/`backlog_update`/`backlog_append`/`backlog_validate`, `verification_plan`/`run_lane`/`example_run`/`gallery_verify`, and `widget_catalog`/`example_parity`; per-platform editor wiring, security and consent model, and the adopter guide. The `add-widget`, `test-matrix`, and `gallery-review` skills name the tools they pair with.
- `book/` — *The Native Contract*, the maintained technical book (`book/README.md`; `book/meta/SOURCES.md` maps every chapter to the sources it documents; update it via the `book-update` skill).
- `docs/defense/` — adversarial doctoral dissertation defense archive (`docs/defense/README.md`); simulated AI multi-perspective reviews driven by the `phd-review` skill. All committee members, professors, and universities are synthetic evaluation personas, not real people.
- `dev-cycle` skill (`.github/skills/dev-cycle/SKILL.md`) — the composite loop: preflight baseline → `phd-review` → serialized screenshot collection → `gallery-review` → backlog triage → repeated `dispatch-wave` cycles with between-wave gates until only gated rows remain → re-capture, book/claims/changelog closeout. Maintainer guide: `docs/guides/dev-cycle.md`.
- `CONTRIBUTING.md` — workflow and PR checklist.
- `docs/README.md` — the documentation hub; the 2026-09-25 organization passes (B-587/B-588) grouped the former flat `docs/` root into topical subfolders (`guides/`, `reference/`, `quality/`, `roadmaps/`, `platforms/`, `design/`, `prds/`, `audits/`, `benchmarks/`, `decisions/`, `archive/`).
