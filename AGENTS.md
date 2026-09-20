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

- `cargo nextest run --profile ci` — L1–L2 tests (Mock backend, works headless); `cargo test` also works.
- `cargo check --examples` — type-check every example (default features).
- `python scripts/check_backlog.py` — validate backlog table hygiene (8 cells per row, unique ids, valid status/priority, one contiguous data table, claims younger than 24 h, resolved id references) after editing `docs/backlog.md`; `--fix` repairs malformed rows and table-splitting blank lines in place. `python scripts/check_backlog_test.py` runs the checker's fixture tests.
- `python scripts/check_mojibake.py` — UTF-8 hygiene guard for the docs reading path (root Markdown, `docs/**`, `book/**`); fails on code-page damage, `--fix` reverses it in place, `--scan-all` widens the sweep to every text file, `--self-test` runs its fixtures. Documents that deliberately quote damaged sequences are skipped.
- `python scripts/check_claims.py` — validate `docs/claim-evidence-ledger.md` (RBE-004): seven-cell rows, evidence-level/status vocabulary, existing evidence paths, resolvable `B-nnn` references, and the policy that `supported` rows use runtime-backed evidence with no open items; `--self-test` runs its fixtures. Add a ledger row whenever a public support/parity claim lands or changes.
- `python scripts/check_secrets.py` — committed-credential guard (B-478): scans every git-tracked file for provider-shaped keys, PEM private key blocks, and JWTs, redacting matches in output; `secret-scan: allow` on a line or an entry in the script's allowlist opts deliberate fixtures out, and `--self-test` runs its fixtures. Run it before committing anything that touches settings or credential-adjacent files.
- `python scripts/check_example_coverage.py` — verify `gui_widget_*`/`mock_widget_*` twins and mock/native runner-script wiring for every example.
- `python scripts/check_dx_metrics.py --run` — verify the DX-008 acceptance metrics (starter template renders, builds with default features, and runs on Mock; tutorial sample budget; cookbook/gallery surfaces). `python scripts/check_dx_metrics_test.py` runs the checker's fixture tests.
- `python scripts/check_book.py` — validate *The Native Contract* (`book/`): SUMMARY↔files parity, chapter skeletons, relative links, and `meta/OUTLINE.md` references; `--pages` prints word/page totals, `--self-test` runs the checker's fixtures.
- `python scripts/generate_audiobook.py --dry-run` — convert `book/` to narration text (add `kokoro-onnx` plus `lameenc` or `ffmpeg` and drop `--dry-run` to synthesize MP3s into `dist/audiobook/`; `--jobs N` renders chapters in parallel); `python scripts/analyze_audiobook.py` audits the output; both scripts have fixture-test suites (`*_test.py`).
- `cargo check --features gtk-backend --lib` — check the Linux backend.
- `cargo nextest run --profile ci --no-default-features --features gtk-backend --lib` —
  GTK runtime lane (needs a display or Xvfb); its keyboard smoke injects real X key
  events, so the test binary links `libXtst` (`libxtst-dev` on Debian/Ubuntu).
- `cargo check --examples --features gtk-backend` — type-check native examples against GTK.
- `cargo run --features gtk-backend --example gui_widget_button` — native example (needs GTK4 dev libs + a display).
- `cargo run --features windows-backend --example gui_widget_button` — Windows only.
- `bash scripts/run_widget_examples_headless.sh` — headless GTK smoke run (Xvfb + per-example timeouts).
- `bash scripts/run_mock_widget_examples.sh` — run all 52 headless `mock_*` walkthroughs (Mock functional lane; CI runs it on the Linux mock cell).
- `cargo test --features advanced-controls --lib` — unit tests behind the optional advanced-control families (not compiled by the default-feature lanes; CI runs it on the Linux mock cell).
- `bash scripts/capture_gui_widget_screenshots.sh` — GTK screenshots + manifest (needs `libgtk-4-dev`, `xvfb`, `imagemagick`); then `bash scripts/verify_screenshot_manifest.sh`.

Full CI matrix: `.github/workflows/ci.yml`.

## Conventions

- **Mock first, then parity.** New behavior must work in `mock.rs` + at least one native backend. `CONTRIBUTING.md` expects Mock + GTK + Win32 parity before a widget is considered done.
- **`Ui::set_*` pattern.** Look up the `WidgetSpec`, validate the widget kind, update the field, then forward to `self.backend.set_*(...)`. Backend methods repeat the kind guard and return `GuiError::UnsupportedWidget`.
- **Additive changes.** Keep the public API small and backend-agnostic; prefer new `WidgetKind` variants + `WidgetSpec` metadata over per-backend APIs.
- **Native examples + headless tests.** One native example per capability (`examples/gui_widget_<name>.rs`); headless coverage lives in `#[cfg(test)]` modules and `tests/functional_flow.rs` (Mock backend) — no `mock_*` example binaries.
- **Platform work lives in the library, never in examples.** Example code may only use the shared `Ui`/`Backend` API. If an app needs behavior the API doesn't provide (Win32 message handling, GTK CSS, layout-on-resize, …), build it into the library with Mock + GTK + Win32 parity first, then consume it from the example. No `#[cfg(target_os = ...)]` workarounds inside examples.
- **App examples share a backend-agnostic core in `examples/common/`.** Put state, layout, rendering, and persistence in a shared module (e.g. `common/todo_board.rs`), with thin native (`gui_*`) and headless (`mock_*`) entry points — the same pattern as `common/platform_backend.rs`. This separates infrastructure/native concerns from application concerns.
- **Examples must compile with default features.** CI runs `cargo check --examples` with no features enabled; fully `#[cfg]`-gate native code behind backend features and keep a fallback `fn main()`.
- **Improvement loop.** Treat every example/doc edit as an API audit: whenever you notice a parity gap or missing capability, prefer fixing it in the library, file a `docs/backlog.md` item for anything deferred, and surface these suggestions to the user proactively.
- **The book.** `book/` is *The Native Contract*, the project's technical book (plain Markdown, mdBook-compatible, ~500-page first-edition target). Treat it as a first-class deliverable: any user-visible change (new widget, API/behavior change, capability landing, example rework, roadmap shift) must update the chapters that own the affected files (`book/meta/SOURCES.md`), refresh status/page counts in `book/meta/OUTLINE.md`, and append a maintenance entry to `book/meta/polish-log.md` — follow the `book-update` skill and `book/meta/STYLE.md`. Never overstate capability status; mirror `docs/testing-matrix.md` and the backlog.
- **macOS/Mac sessions.** The operational contract is `docs/macos.md` § *Mac Session Protocol (agent playbook)* — run its phases in order (hygiene gate → baseline → Phase 2 close-test → smokes → capture → evidence). Hard rules: no secrets or scratch files committed, conventional commits naming the `B-nnn` row, separate evidence tiers (compile vs unit vs runtime vs screenshot), macOS rows move to `done` only after their native smoke ran on a Mac, and every capture is window-scoped and privacy-swept.
- **Release and product messaging.** Keep `CHANGELOG.md` current with meaningful implementation, documentation, testing, and tooling work; when capabilities or positioning change, review `README.md` so its marketing messaging remains accurate, clear, and compelling without overstating support.
- **Tests.** Mock tests in `#[cfg(test)]` modules (`src/widgets.rs`, `src/ui.rs`) and `tests/functional_flow.rs` (`MockBackend::default()`, `Ui::new`, `create`/`attach`/`show`, assert via `widget_count()`, `widget(...)`, `backend().shown`). `tests/functional_flow.rs::functional_all_widget_kinds_create_attach_show` must enumerate every `WidgetKind` variant.
- **Doc-first.** For new widgets/APIs update `docs/widget-expansion-roadmap.md` before writing code; keep `docs/widget-reference.md` and the README widget table in sync.

- Win32 `set_background_color` paints child controls via `WM_CTLCOLOR*` brush props (GTK paints via CSS) — keep example styling tolerant of per-backend differences.

## MCP tooling (`ngrs-mcp`)

`.vscode/mcp.json` runs two MCP servers: `rust-analyzer-mcp` (symbol intelligence) and
`ngrs-mcp` (this repository's own tools — `cargo run --quiet -p ngrs-mcp`, source in
`tools/mcp/`, guide in `docs/mcp.md`). The same server is declared for other hosts in
`.mcp.json` (Claude Code and compatible clients); `.github/copilot-instructions.md` and
`CLAUDE.md` are the always-loaded entry points that route agents here.

**Working agreement (not suggestions):**

1. **Claim before you work.** If the change belongs to a backlog row, run
   `backlog_board` → `backlog_query` → `backlog_claim` before touching code; a row has
   exactly one claimant, and the row's Plan/Notes stay truthful until it closes with
   the evidence you ran. Never hand-edit `docs/backlog.md` — the tools keep the table
   well-formed and the claims honest, and the `mcp` CI job validates it on every push.
2. **Plan verification before running it.** `verification_plan` with your changed paths,
   then `run_lane` (or `example_run` for `mock_*` walkthroughs). An unavailable lane is
   reported with its reason — never silently skipped, and a `timeout` is not a pass.
3. **Look up facts instead of guessing.** Widget model: `widget_catalog`,
   `widget_props`. Code shape: `ui_snippet`, `new_example_pair`, `new_widget_scaffold`.
   Canonical docs: `docs_lookup`, `resources/read`. Workflows: the skills, also served
   as prompts (`add-widget`, `test-matrix`, `gallery-review`, `book-update`,
   `macos-verify`, `cocoa-backend`).
4. **When the server is unavailable**, follow the same protocol with the raw commands
   (`python scripts/check_backlog.py`, the cargo lanes, `.github/skills/`) and record
   that fact in the row's Notes. Never invent a shortcut around the table.

Capabilities exposed today:

- **Verification** — `verification_plan` turns changed paths into the applicable test-matrix
  lanes (exact commands, exit criteria, host availability); `run_lane` executes one with a
  pinned cwd, timeout, and capped output; `example_run` drives `mock_*` walkthroughs headlessly.
- **Backlog coordination** — `docs/backlog.md` is the shared work table. `backlog_board` shows
  WIP with claim ages, stale/takeover-eligible claims, ready rows, duplicate ids, and the next
  free id; `backlog_query` filters by id/status/priority/claimant/item text; `backlog_claim`
  takes a row (claim-first; one winner); `backlog_update` keeps Plan/Notes truthful and closes
  with evidence. Claims older than 24 h are takeover-eligible (`expected_status: "claimed"`).
- **Authoring** — `widget_catalog`/`widget_props` (the library's own metadata),
  `ui_snippet` (JSON tree → `ui!` code; `examples/dx_ui_snippet.rs` is the generated golden
  sample), `new_example_pair`, `new_widget_scaffold`, `docs_lookup`.
- **Docs and workflows** — `resources/list` + `resources/read` (`ngrs://repo/{path}`) expose
  the guidance files, key docs, and skills; `prompts/list` serves the skills as host prompts.

The server is read-first: exec tools only run allowlisted commands, never open interactive
windows, and log under `target/mcp-exec/`; mutate tools are lock-guarded and confined to the
checkout. CI runs `cargo test -p ngrs-mcp` plus `python3 scripts/mcp_stdio_smoke.py` in the
`mcp` job.

## Gotchas

- Default features are empty, so code behind `gtk-backend`/`windows-backend`/`vulkan-demo` is not analyzed unless the feature is passed. The Rust MCP server entry in `.vscode/mcp.json` launches `rust-analyzer-mcp` by full path — `${userHome}/.cargo/bin`, where `cargo install rust-analyzer-mcp` puts it on Linux, macOS, and Windows alike (a bare command name is not portable: `~/.cargo/bin` is not on every host's `PATH`, which produced `spawn rust-analyzer-mcp ENOENT`). The committed config is host-neutral and passes no backend feature; add your host's feature locally (`["--features", "gtk-backend"]` on Linux, `["--features", "windows-backend"]` on Windows) when you want backend code in the analysis graph — never commit it, because a pinned host feature breaks every other host (B-285).
- `gtk-backend` is Linux-only and `windows-backend` is Windows-only via `[target...]` gates in `Cargo.toml` — never enable both on one OS.
- Use the `rust_analyzer_*` MCP tools for hover, definition, references, and diagnostics instead of guessing.
- **macOS lane limits.** Cross-check with `cargo check --target aarch64-apple-darwin --lib/--examples/--tests --features cocoa-backend` (all work off-Mac since B-452 moved Criterion behind the optional `bench` feature; run benchmarks with `cargo bench --features bench`). Cocoa runtime behavior and screenshots are Mac-only — start from `docs/macos.md` section 6 and the `macos-verify` skill.

## Key docs

- `prd.md` — canonical v1.0 product requirements (`GH-001`–`GH-019` user stories); source of truth for scope decisions.
- `docs/widget-expansion-roadmap.md` — source of truth for new widget design.
- `docs/mobile-platform-five-year-plan.md` — source of truth for future Android/iOS lifecycle, semantic profiles, host packaging, and mobile backlog B-101–B-117. Mobile work is v2+ and must not be mixed into the desktop v1 backend matrix.
- `docs/macos.md` — the single macOS/Cocoa document: requirements, detailed design + AppKit mapping, test plan, contributor runbook (session checklist, capture/re-capture loop), and bounty. Pair it with the `cocoa-backend` and `macos-verify` skills before any macOS session.
- `docs/mcp.md` — the `ngrs-mcp` guide: editor/CLI/adopter setup, the tool, resource, and prompt surfaces, the backlog coordination protocol, and the security/consent model.
- `docs/widget-reference.md` — per-widget API reference.
- `docs/architecture/` — the architecture documentation home: `README.md` (reading paths, architecture-doc index, ADR registry) and `overview.md` (the figure-backed deep reference — module map, seam defaults, lifecycle, concurrency, build topology). Keep it in sync with `README.md` § Architecture and book Chapter 4.
- `docs/test-plan.md` — test conventions.
- `plan/infrastructure-testing-matrix-1.md` — platform/backend test matrix (`MATRIX-001`…`MATRIX-007`) and test levels `L0`–`L4`. Use the `test-matrix` skill to detect the platform, run the applicable cells, and decide the next step.
- `docs/testing-matrix.md` — canonical live matrix and capture workflow (no images; every screenshot lives in `docs/screenshot-gallery.md`, the single generated visual gallery).
- `book/` — *The Native Contract*, the maintained technical book (`book/README.md`; `book/meta/SOURCES.md` maps every chapter to the sources it documents; update it via the `book-update` skill).
- `CONTRIBUTING.md` — workflow and PR checklist.
