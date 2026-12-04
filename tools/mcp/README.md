# `native-gui-mcp` — MCP stdio server for Native GUI tooling

A small Model Context Protocol server that lets agent tooling inspect
Native GUI repository knowledge, coordinate through the shared backlog,
route/run verification lanes, and generate authoring snippets over
newline-delimited JSON-RPC 2.0 on stdio — the MCP stdio transport — without
shelling out to ad-hoc commands. Knowledge tools are read-only; the backlog
coordination tools write to the internal backlog under an advisory lock with
verify-after-write semantics; the verification tools are exec-class with a
fixed command allowlist; the authoring tools (MCP-004) are pure generators
and validators that return text for the caller to apply.

Backlog items: **B-281 (MCP-001)** protocol core, **B-282 (MCP-002)**
serialized backlog coordination, **B-283 (MCP-003)** verification routing
and execution, and **B-284 (MCP-004)** authoring and scaffolding, from
the internal `mcp-development-acceleration` doc. The protocol core was proven
by the `apps/native-gui-examples/examples/mcp_stdio_prototype.rs` spike (B-280); this crate is its
production home.

## Quickstart

```console
# Serve MCP over stdio (what editors launch).
cargo run -p native-gui-mcp

# Call one tool for a human-readable smoke, no editor needed.
cargo run -p native-gui-mcp -- --tool backlog_query '{"status":"open","limit":5}'

# Shell quoting mangles JSON on PowerShell/cmd.exe — read arguments from a file.
cargo run -p native-gui-mcp -- --tool verification_plan --args-file plan.json

# Claim a row (serialized write; one winner per row).
cargo run -p native-gui-mcp -- --tool backlog_claim '{"id":"B-123","agent":"backlog-dev 2026-09-13 04:00 UTC"}'

# Which lanes does this change set need? (pure; no side effects)
cargo run -p native-gui-mcp -- --tool verification_plan --args-file plan.json

# Run one allowlisted lane with a pinned cwd, timeout, and capped output.
cargo run -p native-gui-mcp -- --tool run_lane --args-file lane.json

# Run a headless mock walkthrough and read its PASS/FAIL summary.
cargo run -p native-gui-mcp -- --tool example_run --args-file example.json

# Run an E2E test headlessly (suite: lib or reference; scenario is a cargo test-name filter).
cargo run -p native-gui-mcp -- --tool e2e_run '{"scenario":"e2e_tests","suite":"lib"}'
cargo run -p native-gui-mcp -- --tool e2e_run '{"scenario":"e2e_reference_notepad_suite","suite":"reference"}'

# Discover runnable test names, then inspect a failure bundle.
cargo run -p native-gui-mcp -- --tool e2e_scenarios
cargo run -p native-gui-mcp -- --tool e2e_screenshot '{"scenario":"notepad_save"}'
cargo run -p native-gui-mcp -- --tool e2e_tree '{"scenario":"notepad_save"}'
cargo run -p native-gui-mcp -- --tool e2e_artifacts '{"scenario":"notepad_save"}'

# CI-style structural check of the table.
cargo run -p native-gui-mcp -- --tool backlog_validate

# Property applicability for one widget kind.
cargo run -p native-gui-mcp -- --tool widget_props '{"kind":"DataGrid"}'

# Validate a design file and generate Rust for it.
cargo run -p native-gui-mcp -- --tool design_validate --args-file design.json
cargo run -p native-gui-mcp -- --tool design_to_rust --args-file design.json

# Scaffold an example pair (returns skeletons + the runner/doc checklist).
cargo run -p native-gui-mcp -- --tool new_example_pair '{"name":"download_manager"}'

# Read repository data from another checkout.
cargo run -p native-gui-mcp -- --repo-root /path/to/native-gui-rs --tool widget_catalog

# Unit tests (protocol, tools, parsing, concurrency) and the stdio smoke.
cargo test -p native-gui-mcp
python3 scripts/mcp_stdio_smoke.py
```

### Editor wiring and portability (MCP-005, B-285)

The repository's committed `.vscode/mcp.json` is host-portable: it starts
`rust-analyzer-mcp` by name and starts the workspace server from the checkout.

| Server | Command | Serves |
| --- | --- | --- |
| `rustAnalyzer` | `rust-analyzer-mcp` (install once: `cargo install rust-analyzer-mcp`) | The language server's Rust analysis tools. |
| `native-gui` | `cargo run --quiet -p native-gui-mcp` | This server's tools (below). |

Keep `${...}` out of `command`. The Copilot agent host resolves configuration
variables only partially, so a path expression such as
`${userHome}/.cargo/bin/rust-analyzer-mcp` can reach the process spawner
unexpanded and fail on Windows with `os error 123` ("The filename, directory
name, or volume label syntax is incorrect"). A bare executable name is
resolved through `PATH` - the same mechanism that resolves `cargo` for the
workspace server - so both entries work when Cargo's bin directory is on the
editor's `PATH`, which `cargo install` sets up by default. Run
`python scripts/setup_mcp.py` (or `python scripts/setup_mcp.py --install`) on
any platform to verify or install missing language server components.

If Cargo's bin directory is not on the editor's `PATH` (custom `CARGO_HOME`, or
an editor launched with a minimal environment), replace the command with the
absolute path to the executable for your platform - for example
`C:\\Users\\<you>\\.cargo\\bin\\rust-analyzer-mcp.exe` on Windows - and keep it
out of shared commits.

Any editor that speaks MCP can use the same stanza:

```json
{
  "servers": {
    "native-gui": {
      "type": "stdio",
      "command": "cargo",
      "args": ["run", "--quiet", "-p", "native-gui-mcp"]
    }
  }
}
```

**Per-platform backend feature (documented override).** `rust-analyzer-mcp`
skips code behind Cargo features that are not enabled, and the backend
features are platform-gated - `windows-backend` on Windows, `gtk-backend` on
Linux, never both. The committed configuration omits the flag so it starts on
every host; to keep full backend analysis, add the matching argument to the
`rustAnalyzer` entry locally (a per-user change - leave it out of shared
commits, or keep it in your editor profile):

```text
"args": ["--features", "windows-backend"]   // Windows hosts
"args": ["--features", "gtk-backend"]       // Linux hosts
```

## Tools

Every tool answers from an explicit repository root (`--repo-root`, defaulting
to the checkout that contains this crate). The first three are read-only; the
`backlog_*` mutations use the serialized write protocol below.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `widget_catalog` | none | `count` + `kinds` — the portable widget kinds, read from `native_gui::abstractable_widget_types`. |
| `example_parity` | none | `gui_count`, `mock_count`, `pair_count`, `pairs`, `gui_only`, `mock_only` — `apps/native-gui-examples/examples/` twin coverage. A missing directory is an I/O error, not empty coverage. |
| `backlog_query` | `id`, `status` (`open`/`claimed`/`done`), `priority` (`P0`–`P3`), `limit` (1–200) | `matched`, `returned`, `limit`, `malformed_rows`, `rows` (id, priority, item, status, claimed_by). |
| `backlog_validate` | none | `rows`, `issue_count`/`issues`, `warning_count`/`warnings` — cell count, id shape, duplicate ids, vocabulary, claimants on claimed rows, done rows without a result note (warning). |
| `backlog_claim` | `id`, `agent`, optional `plan`, optional `expected_status` (default `open`) | `claimed`, `id`, `claimed_by`, `line` — open rows only; a lost race is a typed `conflict`. |
| `backlog_update` | `id`, plus any of `status`, `claimed_by`, `plan`, `notes` (replace), `append_notes` (append after a space) | `updated`, `changes`, `status`, `claimed_by`. |
| `backlog_append` | `priority`, `item`, `source`, optional `plan`, `notes`, `status` (default `open`), `claimed_by` (required with `claimed`) | `appended`, allocated `id`, `line`, `row` summary. |
| `verification_plan` | `changed_paths` (1–200 repository-relative paths) | `host`, `lane_count`, `lanes` (id, reason, description, command, platforms, `available_on_this_host`, `unavailable_reason`, `exit_criteria`), `runnable_on_this_host`, `known_lanes`, `paths_without_lanes`, `notes`. Pure. |
| `run_lane` | `lane` (id from the plan), optional `timeout` (1–1800 s), `tail_lines` (1–400) | `status` (`passed`/`failed`/`timeout`/`spawn_error`), `exit_code`, `duration_ms`, `summary_lines`, `failing_tests`, `first_error`, `tail`, `log_path`. Exec. |
| `gallery_verify` | optional `timeout`, `tail_lines` | Same shape as `run_lane` for the `gallery_verify` lane. Exec, effectively read-only. |
| `example_run` | `name` (`mock_*`), optional `args` (≤16 simple tokens), `timeout`, `tail_lines` | Same shape as `run_lane`, plus the walkthrough's `[pass]`/`[fail]` summary lines. Exec. |
| `e2e_run` | optional `scenario` (cargo test-name filter), optional `backend` (`mock`/`gtk`/`win32`/`cocoa`), optional `suite` (`lib` default, or `reference`), `timeout`, `tail_lines` | `lib` runs `cargo test -p native-gui-mock --features e2e --lib`; `reference` runs `cargo test -p native-gui-examples --features e2e --test e2e_reference_suites` (`apps/native-gui-examples/tests/e2e_reference_suites.rs`). Backend selection uses `NATIVE_GUI_E2E_BACKEND`; returns suite, status, failing tests, artifacts existence, and `no_tests_matched` with a `hint`. Exec. |
| `e2e_screenshot` | `scenario`, optional `timeout`, `tail_lines` | Inspects or executes an E2E scenario screenshot artifact (`<artifacts-root>/<scenario>/screenshot.png`); returns existence, relative path, and byte count. Exec. |
| `e2e_tree` | `scenario`, optional `timeout`, `tail_lines` | Inspects or executes an E2E scenario widget hierarchy artifact (`<artifacts-root>/<scenario>/widget_tree.txt`); returns existence, relative path, and tree text. Exec. |
| `e2e_artifacts` | `scenario`, optional `timeout`, `tail_lines` | Lists a scenario's artifact bundle (`files` with name/bytes, `has_screenshot`, `has_widget_tree`) and previews `error.txt` plus the last `tail_lines` of `events.log`; runs the scenario first when no bundle exists. Exec. |
| `e2e_scenarios` | none | `count`, `tests` (cargo filter names), `suites` (suite, path, package, run_suite, `scenarios` registry names, `tests` filter names). Scans `crates/native-gui-mock/src/e2e.rs`, its `e2e/{harness,dialog,gallery,remote,visual}.rs` modules, and `apps/native-gui-examples/tests/e2e_reference_suites.rs`. `run_suite` selects `lib` or `reference` for `e2e_run`. Missing sources are I/O errors. Read-only. |
| `widget_props` | optional `kind` (exact `WidgetKind` name), optional `property` (exact `WidgetProperty` name) | The property applicability matrix: `properties` (name, `operation`, supported `kinds`), `universal` operations, and — with `kind` — the `applicable`/`applicable_operations` lists. Read-only. |
| `ui_snippet` | `style` (`ui`/`node`), `title`, `root` (Window node tree: `id`, `kind`, `text`, `attrs`, `children`), optional `bindings` | `code` (compiling `ui!` / `Node` / `Bindings` Rust), `ids`, `notes`. Attributes are validated against the `WidgetProperty` table. Pure. |
| `design_validate` | `path` (repository-relative) or `design` (inline object/string) | `valid`, `error_count`, path-addressed `errors`, and a `summary` (schema/version/title/dims/node count/kind histogram). Read-only. |
| `design_to_rust` | `path` or `design` | `generated`, `node_count`, `widgets`, `warnings`, and `code` — a statement block mirroring the WYSIWYG preview pipeline (`create` → `set_*` → `attach` → `show`). Pure; invalid designs are refused with the first validation error. |
| `new_example_pair` | `name` (snake_case), optional `title` | `files` (gui/mock skeletons), `existing` (already on disk), `runner_checklist`, `doc_checklist`, `verification` commands, `notes`. Pure; never writes files. |

### Verification lanes (MCP-003)

The lane table in `src/verify.rs` encodes the `screenshot-review` skill's matrix rules as
data — `mock_tests`, `nextest_ci`, `check_examples`, `lib_tests_win32`,
`check_examples_win32`, `check_tests_win32`, `e2e_lib_tests`,
`e2e_reference_suites`, `e2e_examples_check`, `gtk_lib_check`,
`gtk_examples_check`, `gtk_e2e_contract`, `cocoa_cross_check`, `clippy`,
`fmt_check`, `mcp_tests`, `mcp_stdio_smoke`,
`backlog_check`, `example_coverage`, `dx_metrics`, `hygiene_all`, and `gallery_verify` — plus
two dynamic families that are validated against the checkout before they
resolve: `example_run:<mock_name>` (the example file must exist) and
`script_test:<checker>` (`scripts/<checker>_test.py` must exist).

Cargo dispatch is package-aware: the shared lanes explicitly include
`native-gui-core` (which is not a workspace default member), native library lanes
include the backend crate as well as the facade, and example commands select
`native-gui-examples`. These are the exact workspace Cargo commands:

| Lane | Command | Default timeout (s) |
| --- | --- | --- |
| `mock_tests` | `cargo test -p native-gui-core -p native-gui-mock -p native-gui -p native-gui-examples` | 1200 |
| `nextest_ci` | `cargo nextest run -p native-gui-core -p native-gui-mock -p native-gui -p native-gui-examples --profile ci` | 1200 |
| `check_examples` | `cargo check -p native-gui-examples --examples` | 900 |
| `lib_tests_win32` | `cargo test -p native-gui-win32 -p native-gui --features native-gui/windows-backend --lib` | 1800 |
| `check_examples_win32` | `cargo check -p native-gui-examples --examples --features windows-backend` | 900 |
| `check_tests_win32` | `cargo check -p native-gui-core -p native-gui-mock -p native-gui-win32 -p native-gui -p native-gui-examples --target x86_64-pc-windows-msvc --features native-gui/windows-backend,native-gui-examples/windows-backend --tests` | 900 |
| `e2e_lib_tests` | `cargo test -p native-gui-mock --features e2e --lib` | 1800 |
| `e2e_reference_suites` | `cargo test -p native-gui-examples --features e2e --test e2e_reference_suites` | 900 |
| `e2e_examples_check` | `cargo check -p native-gui-examples --examples --features e2e` | 900 |
| `gtk_lib_check` | `cargo check -p native-gui-gtk -p native-gui --features native-gui/gtk-backend --lib` | 900 |
| `gtk_examples_check` | `cargo check -p native-gui-examples --examples --features gtk-backend` | 900 |
| `gtk_e2e_contract` | `xvfb-run -a cargo test -p native-gui --features gtk-backend,e2e --test gtk_contracts -- --nocapture` | 1800 |
| `cocoa_cross_check` | `cargo check -p native-gui-cocoa -p native-gui --target aarch64-apple-darwin --lib --features native-gui/cocoa-backend` | 1200 |
| `clippy` | `cargo clippy -p native-gui-core -p native-gui-mock -p native-gui -p native-gui-examples --all-targets -- -D warnings` | 1200 |
| `example_run:<mock_name>` | `cargo run -p native-gui-examples --example <mock_name>` | 600 |

`e2e_run` uses the same resolved E2E commands, with its existing 300-second
tool default. Other lane/tool timeouts, output caps and input guards are
unchanged. Scaffolds suggest `cargo check -p native-gui-examples --examples` and
`cargo run -p native-gui-examples --example mock_<name>`; a human can run the native
twin with `cargo run -p native-gui-examples --features gtk --example gui_<name>`
(Linux), `--features win32` (Windows), or `--features cocoa` (macOS).
`example_run` still refuses all `gui_*` names.

`verification_plan` maps actual workspace paths to lanes: `crates/native-gui-core/`,
`crates/native-gui/`, and the individual `crates/native-gui-{mock,gtk,win32,cocoa}/` crates
add `mock_tests` + `check_examples` + `clippy`; E2E driver paths
(`crates/native-gui-mock/src/e2e.rs`, `crates/native-gui-mock/src/e2e/**`)
also add the opt-in `e2e_lib_tests` + `e2e_examples_check` lanes.
`apps/native-gui-examples/tests/e2e_reference_suites.rs` adds `e2e_reference_suites`
(and the shared `apps/native-gui-examples/examples/common/text_editor_core.rs` it
imports adds the e2e lanes plus the shared-core lanes).
`crates/native-gui/tests/gtk_contracts.rs` adds the Linux-only
`gtk_e2e_contract`; a backend file adds its platform lane
(`lib_tests_win32`/`check_examples_win32` on Windows, the GTK checks on Linux,
`cocoa_cross_check` from any host). All `apps/native-gui-examples/` sources, tests
and manifests add the shared Mock/check/Clippy lanes; its `examples/gui_*`
and `examples/mock_*` add the coverage checker and, for `mock_*`, their own
runnable lane. Shared example cores and facade/app integration tests also
add `check_tests_win32`. Retired repository-root `src/`, `examples/` and
`tests/` paths do not dispatch crate/app lanes or act as fallback resources.
Changes to the internal backlog add `backlog_check`; `docs/screenshots/` adds `gallery_verify`; `tools/mcp/` adds `mcp_tests` + `mcp_stdio_smoke` (the protocol-level
stdio smoke test); the skill trees
(`.agents/skills/`, `.github/skills/`) add the `script_test:check_skill_parity`
lane; `AGENTS.md` and `.github/agents/`/`.github/instructions/` add
`script_test:check_agent_customization`; build/CI configuration adds the default lanes. Lanes that need another host report
`available_on_this_host: false` with the reason instead of failing at spawn time, and prose-only paths
are reported as needing no lanes.

Exec safety (research doc §5): commands come from the tables above, never from
tool input; `example_run` accepts only `mock_*` names (a `gui_*` request is a
typed refusal — the tier never opens interactive windows unattended) and
validates its extra arguments against `[A-Za-z0-9_-./:=]` before passing them
after `--`; every run pins the repository root as its working directory, kills
on timeout, and writes its full log to `target/mcp-exec/<lane>-<stamp>.log`
while returning only a capped summary (`tail_lines`, default 60).

`backlog_query` splits table rows on unescaped pipes with the same cell
semantics as `scripts/check_backlog.py::split_row_cells` (`\|` stays in-cell
content, cells are trimmed, well-formed rows have exactly eight cells);
structurally broken rows are counted in `malformed_rows` instead of being
misread.

Protocol surface: `initialize`, `ping`, `tools/list`, `tools/call`
(protocol revision `2025-06-18`). Notifications get no response. Failures use
MCP tool errors (`isError: true`) whose text is
`{ "error": { "kind", "message" } }` with kinds `unknown_tool`,
`invalid_arguments`, `conflict`, `locked`, and `io`. stdout carries protocol
messages only; diagnostics go to stderr.

## Backlog coordination: markdown stays the source of truth (MCP-002)

Decision: the internal backlog remains the single shared medium instead of a JSON
index with generated markdown. Humans and concurrent agents already review and
diff the file in PRs; the tools add serialization and schema checks around it.
The kill criterion (fall back to JSON index plus generated markdown) applies
only if in-tree writes prove unreliable across platforms — the tests below
cover Windows locally and Linux in CI.

Write protocol, identical for `backlog_claim`, `backlog_update`, and
`backlog_append`:

1. **Advisory lock** — a create-new lock file in the platform temp directory,
   keyed by the canonical repository root, so independent local processes and
   threads contend on one file. Locks abandoned by crashed writers are taken
   over after 30 s; waiting gives up after 5 s with a typed `locked` error.
2. **Re-read under the lock** — the row is located again from disk; claims
   reject anything that is no longer `open` (or not the caller's
   `expected_status`), including the current claimant in the message.
3. **Schema-checked edit** — exactly eight cells per row; caller text must not
   contain raw pipes (escape as `\|`) or line breaks; ids must match `B-nnn`.
   Untouched lines are byte-identical, including CRLF terminators.
4. **Atomic write** — temporary file plus `rename` replaces the table.
5. **Verify after write** — the file is re-read and the edited row compared;
   a mismatch from a writer that ignored the lock surfaces as a typed
   `conflict` instead of a phantom success.
6. **Next-free id allocation** happens under the same lock, so concurrent
   appends cannot collide.

Evidence (B-282): unit tests cover validation, claim/update/append, cell
rejection, CRLF preservation, and a threaded 8-way claim race with exactly one
winner per row; `tests/concurrency.rs` proves the same across *processes* by
racing six real binaries (one claim winner, five typed conflicts; five appends
allocate five distinct ids); `scripts/mcp_stdio_smoke.py` drives
validate → claim → competing claim → update through the stdio session; and the
`mcp` CI job runs `backlog_validate` as the hook that fails when a new
malformed row appears.

## Security and consent model (MCP-005, B-285)

Three tool classes, each with enforced defaults (design source:
the internal `mcp-development-acceleration` doc section 5):

1. **Read tools** - `widget_catalog`, `example_parity`, `backlog_query`,
   `verification_plan`, `e2e_scenarios`: no side effects, always enabled, every
   answer computed from the checkout passed as `--repo-root`. The authoring
   tools (`widget_props`, `ui_snippet`, `design_validate`, `design_to_rust`,
   `new_example_pair`) belong to the same class: pure generators and
   read-only validators that return text and never write files.
2. **Mutate tools** - `backlog_claim`, `backlog_update`, `backlog_append`:
   confined to the internal backlog, serialized under an advisory lock (re-read
   under the lock, verify-after-write, never delete), and every write returns
   the row's diff. `backlog_validate` is the read-only view of the same rules.
3. **Exec tools** - `run_lane`, `gallery_verify`, `example_run`,
   `e2e_run`, `e2e_screenshot`, `e2e_tree`, `e2e_artifacts`: commands
   come from the fixed allowlist in `src/verify.rs`, never from tool input;
   the repository root is pinned as the working directory; runs get a timeout
   with kill, capped output, and a full log under `target/mcp-exec/`.
   `example_run` accepts `mock_*` walkthroughs only - a `gui_*` request is a
   typed refusal because the tier never opens interactive windows unattended;
   the `e2e_*` tools run the opt-in `e2e` suites headlessly and only read
   (never delete) artifacts under the harness artifacts root.

Non-negotiables: stdio transport only (the server is a child process of your
editor session and stops with it), no network access, nothing read outside
the repository root, and no secrets in tool input or output.

**Consent.** Two explicit levels: the editor starts the server only because it
is listed in its `mcp.json`, and the editor's tool-approval UI gates each call
(approve once / always / deny). Every exec or mutate call carries the caller's
identity (`agent` on claims), so the audit trail mirrors the backlog's
`Claimed by` convention. CI runs the scripted smoke (`mcp` job) so a
regression in the refusal paths fails the build.

## Adopter guide: use Native GUI from your agent (MCP-005, B-285)

Application developers get the same server that maintains this repository's
knowledge tools: point an MCP-capable agent at a checkout and let it answer
widget/parity questions and run the verification lanes CI uses.

1. Install the server from the checkout (distribution decision below - no
   registry publication yet):

   ```bash
   cargo install --path tools/mcp      # installs `native-gui-mcp` (release build)
   ```

2. Wire it into your editor with the portable stanza above (use the installed
   binary's name `native-gui-mcp` as `command` if you prefer it over `cargo run`).

3. Run the example session - exactly what CI drives:

   - `initialize` -> protocol `2025-06-18`, tools capability
   - `widget_catalog` -> the portable widget kinds you can target
   - `example_parity` -> which `gui_*`/`mock_*` sample pairs exist today
   - `verification_plan` with your changed paths -> the lanes your change needs
   - `run_lane` / `example_run` -> run one allowlisted lane, capped output

   From a shell:
   `python3 scripts/mcp_stdio_smoke.py --binary "$(command -v native-gui-mcp)"`.

4. **Distribution decision (recorded in B-285):** install from the workspace
   with `cargo install --path tools/mcp` (or run it with `cargo run` inside a
   checkout). The crate stays `publish = false` - no crates.io publication and
   no separate distribution repository - until the tool schemas get a
   stability pass (the MCP-004 authoring tools have landed); revisit then.

## Design decision: hand-rolled JSON-RPC instead of `rmcp`

The official Rust SDK `rmcp` (3.3.0 at the time of this decision) requires
**Rust 1.88**, while this repository's MSRV was **1.81** at decision time
(CI `msrv` job previously checked the library with `dtolnay/rust-toolchain@1.81`;
the MSRV moved to 1.88 under TOOL-003/B-503 — unblocking the SDK — and now
stands at Rust 1.92 in `Cargo.toml`), and its default features pull an async/tokio stack
(`tokio` io-util/codec, `schemars`, `uuid`, `pastey`) a synchronous read-only
dev tool does not need. Such dependencies would also require a
reproducibility/resolution review beyond this item's scope.

The hand-rolled core adds **no new workspace dependencies** — the member uses
`serde_json`, already pinned by the root crate — and keeps the server
synchronous, testable, and reproducible. Revisit the SDK now that the MSRV
meets its floor, or when the server grows transport features the SDK provides
(cancellation, resources/prompts, structured output); the tool registry and
dispatcher in `src/lib.rs` are shaped so that swap stays local.

## Layout

- `src/lib.rs` — protocol core (`Server::handle_message`), tool registry with
  JSON schemas, knowledge tools, `serve_stdio`, dispatch tests.
- `src/backlog.rs` — backlog parsing (shared with `scripts/check_backlog.py`
  semantics), validation, the advisory lock, atomic writes, and the
  `backlog_*` tools, with their unit tests.
- `src/verify.rs` — verification lane routing and the allowlisted exec
  substrate (`run_lane`, `gallery_verify`, `example_run`).
- `src/authoring.rs` — `widget_props`, `ui_snippet` (the `ui!`/`Node`/
  `Bindings` generator), and `new_example_pair`.
- `src/design.rs` — the `.native-gui-design.json` schema mirror with
  `design_validate` and `design_to_rust`.
- `src/main.rs` — binary CLI (`--repo-root`, `--tool`, `--help`, stdio default).
- `tests/concurrency.rs` — cross-process single-winner and id-allocation
  proofs driving the real binary.
- `tests/authoring.rs` + `tests/fixtures/` — the MCP-004 acceptance proof:
  harness fixtures embed the exact tool output between markers, the equality
  tests pin generator behavior, and the harnesses are compiled and run by the
  test crate (generated code must compile unmodified).
- End-to-end lane: `scripts/mcp_stdio_smoke.py`, wired into CI as the `mcp`
  job along with the `backlog_validate` malformed-row hook.

## Authoring and scaffolding (MCP-004, B-284)

Five read-only tools cover the authoring loop; all answer from library
metadata and the checkout, and all return text the caller applies:

- **`widget_props`** serves the `native_gui::WidgetProperty` table — the
  single source of truth behind every `Ui::set_*` kind guard — with the
  per-kind view that an editor or reviewer needs.
- **`ui_snippet`** generates `ui!` (DX-006 attributes), `Node` (dynamic
  trees; DX-003/DX-009 style rendering), and `Bindings` (DX-005 change-only
  writers) code. Attribute/kind mismatches (`checked` on a `Label`, `gap` on
  a `Leaf`) are rejected up front through the same property table, and ids
  are validated as usable Rust identifiers.
- **`design_validate`** / **`design_to_rust`** read `.native-gui-design.json`
  documents. Generation mirrors `apps/native-gui-builder/src/wysiwyg/preview.rs`
  operation for operation (`create` → property `set_*` calls → `attach` →
  `show`), so the emitted block behaves like the designer's own preview.
- **`new_example_pair`** returns `apps/native-gui-examples/examples/gui_<name>.rs` /
  `apps/native-gui-examples/examples/mock_<name>.rs` skeletons plus
  the runner and doc checklist that `scripts/check_example_coverage.py`
  enforces; nothing is written to disk.

**Design-schema home (decision recorded in B-284).** The executable design
model stays in `apps/native-gui-builder/src/wysiwyg/` (`document.rs` + `json.rs`):
that crate is editor application state (document-local `NodeId`s, editor
caps, inspector rules), not a GUI contract the library must carry, and
the MCP tool mirrors that application's on-disk schema without linking the
builder application. `src/design.rs`
mirrors the *on-disk contract* instead, with two drift guards: kind names are
resolved from `native_gui::abstractable_widget_types()` (a new portable
kind is accepted without editing the mirror), and the golden fixtures under
`tests/fixtures/` pin the remaining rules. If the schema ever moves into the
library, `src/design.rs` is replaced by direct calls.

**Generated code must compile.** The acceptance proof is
`tests/authoring.rs`: each harness fixture embeds the tool output verbatim
between `>>>`/`<<<` markers, the equality tests compare it against fresh
tool output, and the harnesses are compiled and executed by the test crate.
Generated blocks assume `ui` is a `&mut Ui<B>` (for example `App::build`'s
parameter).

## Verification lanes

- `cargo test -p native-gui-mcp` — protocol, registry parity canary, knowledge tools,
  custom-repo-root fixtures, backlog validation and serialized writes,
  threaded claim/append races, the cross-process integration tests, and the
  authoring acceptance proof (fixture equality plus compiled-and-run
  generated snippets).
- `python3 scripts/mcp_stdio_smoke.py` — scripted stdio session against the
  built binary (initialize → initialized → ping → tools/list → tools/call),
  plus the scratch-repo backlog round trip (validate → claim → conflict →
  update) and clean EOF shutdown.
- Every existing lane stays untouched: the root package remains the default
  `cargo test` target, `cargo check --examples` uses default features, and
  backend features continue to gate only their own targets.
