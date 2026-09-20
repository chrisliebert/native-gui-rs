# `ngrs-mcp` — MCP stdio server for native-gui-rs tooling

A small Model Context Protocol server that lets agent tooling inspect
native-gui-rs repository knowledge, coordinate through the shared backlog, and
route/run verification lanes over newline-delimited JSON-RPC 2.0 on stdio —
the MCP stdio transport — without shelling out to ad-hoc commands. It also
publishes repository files as MCP **resources**, the `.github/skills/`
workflows as MCP **prompts**, tool annotations for host-side approval UX, and
server `instructions` for agent context.

**The user-facing guide is `docs/mcp.md`** (editor/CLI/adopter setup, the
backlog coordination protocol, security/consent model, troubleshooting). This
file documents the crate itself: implementation, guarantees, and layout.

Knowledge tools are read-only; the backlog coordination tools write to
`docs/backlog.md` under an advisory lock with verify-after-write semantics; the
verification tools are exec-class with a fixed command allowlist; the
scaffolding tool writes only new files under `examples/`.

Backlog items: **B-281 (MCP-001)** protocol core, **B-282 (MCP-002)**
serialized backlog coordination, **B-283 (MCP-003)** verification routing and
execution, **B-284 (MCP-004)** authoring/scaffolding tools, and **B-285
(MCP-005)** integration — from `docs/spikes/mcp-development-acceleration.md`.
The protocol core was proven by the `examples/mcp_stdio_prototype.rs` spike
(B-280); this crate is its production home.

## Quickstart

```console
# Serve MCP over stdio (what editors launch).
cargo run -p ngrs-mcp

# Call one tool for a human-readable smoke, no editor needed.
cargo run -p ngrs-mcp -- --tool backlog_query '{"status":"open","limit":5}'

# Who is holding what right now? (WIP, stale claims, ready rows, next id)
cargo run -p ngrs-mcp -- --tool backlog_board '{"ready_limit":5}'

# My own claims / search before appending (avoid duplicate work).
cargo run -p ngrs-mcp -- --tool backlog_query '{"claimed_by":"backlog-dev","status":"claimed"}'
cargo run -p ngrs-mcp -- --tool backlog_query '{"text":"toolbar"}'

# Shell quoting mangles JSON on PowerShell/cmd.exe — read arguments from a file.
cargo run -p ngrs-mcp -- --tool verification_plan --args-file plan.json

# Claim a row (serialized write; one winner per row).
cargo run -p ngrs-mcp -- --tool backlog_claim '{"id":"B-123","agent":"backlog-dev 2026-09-13 04:00 UTC"}'

# Which lanes does this change set need? (pure; no side effects)
cargo run -p ngrs-mcp -- --tool verification_plan --args-file plan.json

# Run one allowlisted lane with a pinned cwd, timeout, and capped output.
cargo run -p ngrs-mcp -- --tool run_lane --args-file lane.json

# Run a headless mock walkthrough and read its PASS/FAIL summary.
cargo run -p ngrs-mcp -- --tool example_run --args-file example.json

# Authoring: the property table, a ui! snippet, a scaffold, or a docs search.
cargo run -p ngrs-mcp -- --tool widget_props '{"kind":"Checkbox"}'
cargo run -p ngrs-mcp -- --tool ui_snippet --args-file spec.json
cargo run -p ngrs-mcp -- --tool new_widget_scaffold '{"kind":"Timeline"}'
cargo run -p ngrs-mcp -- --tool docs_lookup '{"topic":"backlog","limit":5}'

# Design authoring: validate a document, then render its app skeleton. The
# arguments carry the `.ngrs-design.json` text in the `json` field, so the
# args file looks like {"json": "{...document text...}"}.
cargo run -p ngrs-mcp -- --tool design_validate --args-file design.json
cargo run -p ngrs-mcp -- --tool design_scaffold --args-file scaffold.json
cargo run -p ngrs-mcp -- --tool design_audit --args-file design.json
cargo run -p ngrs-mcp -- --tool design_to_rust --args-file design.json

# CI-style structural check of the table.
cargo run -p ngrs-mcp -- --tool backlog_validate

# Read repository data from another checkout.
cargo run -p ngrs-mcp -- --repo-root /path/to/native-gui-rs --tool widget_catalog

# Unit tests (protocol, tools, parsing, concurrency) and the stdio smoke.
cargo test -p ngrs-mcp
python3 scripts/mcp_stdio_smoke.py
```

Example editor wiring (`mcp.json` style):

```json
{
  "servers": {
    "native-gui-rs": {
      "type": "stdio",
      "command": "cargo",
      "args": ["run", "--quiet", "-p", "ngrs-mcp"]
    }
  }
}
```

## Tools

Every tool answers from an explicit repository root (`--repo-root`, defaulting
to the checkout that contains this crate). The first three are read-only; the
`backlog_*` mutations use the serialized write protocol below.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `widget_catalog` | none | `count` + `kinds` — the portable widget kinds, read from `native_gui_rs::abstractable_widget_types`. |
| `example_parity` | none | `gui_count`, `mock_count`, `pair_count`, `pairs`, `gui_only`, `mock_only` — `examples/` twin coverage. |
| `backlog_query` | `id`, `status` (`open`/`claimed`/`done`), `priority` (`P0`–`P3`), `claimed_by` (substring), `text` (item substring), `limit` (1–200) | `matched`, `returned`, `limit`, `malformed_rows`, `rows` (id, priority, item, status, claimed_by). |
| `backlog_validate` | none | `rows`, `issue_count`/`issues`, `warning_count`/`warnings` — cell count, id shape, duplicate ids, vocabulary, claimants on claimed rows, done rows without a result note (warning). |
| `backlog_board` | optional `stale_hours` (1–720, default 24), `ready_limit` (1–50, default 10) | One-call coordination snapshot: `rows`, `malformed_rows`, `by_status`, `by_priority`, `work_in_progress` (oldest first, with `age_hours` and `takeover_eligible`), `stale_claims`, `ready`/`ready_total`, `duplicate_ids`, `next_free_id`. |
| `backlog_claim` | `id`, `agent`, optional `plan`, optional `expected_status` (default `open`) | `claimed`, `id`, `claimed_by`, `line` — open rows only; a lost race is a typed `conflict`. |
| `backlog_update` | `id`, plus any of `status`, `claimed_by`, `plan`, `notes` (replace), `append_notes` (append after a space) | `updated`, `changes`, `status`, `claimed_by`. |
| `backlog_append` | `priority`, `item`, `source`, optional `plan`, `notes`, `status` (default `open`), `claimed_by` (required with `claimed`) | `appended`, allocated `id`, `line`, `row` summary. |
| `verification_plan` | `changed_paths` (1–200 repository-relative paths) | `host`, `lane_count`, `lanes` (id, reason, description, command, platforms, `available_on_this_host`, `unavailable_reason`, `exit_criteria`), `runnable_on_this_host`, `known_lanes`, `paths_without_lanes`, `notes`. Pure. |
| `run_lane` | `lane` (id from the plan), optional `timeout` (1–1800 s), `tail_lines` (1–400) | `status` (`passed`/`failed`/`timeout`/`spawn_error`), `exit_code`, `duration_ms`, `summary_lines`, `failing_tests`, `first_error`, `tail`, `log_path`. Exec. |
| `gallery_verify` | optional `timeout`, `tail_lines` | Same shape as `run_lane` for the `gallery_verify` lane. Exec, effectively read-only. |
| `example_run` | `name` (`mock_*`), optional `args` (≤16 simple tokens), `timeout`, `tail_lines` | Same shape as `run_lane`, plus the walkthrough's `[pass]`/`[fail]` summary lines. Exec. |
| `widget_props` | `kind` (case-insensitive `WidgetKind` name) | That kind's `properties` (from `WidgetProperty`, with setter names and value shapes), `universal_properties`, `defaults`, `focusable_by_default`, doc pointers. |
| `ui_snippet` | `spec` (`{title, window_name?, window_size?, children}`) | `code` — a `ui!` block validated against the library's property guards, `widget_count`, `notes`. `examples/dx_ui_snippet.rs` is the generated golden sample. |
| `new_widget_scaffold` | `kind` (new CamelCase name) | The `add-widget` checklist as data: `files` with ready-to-paste stubs, `order`, `validate` commands, `example_pair` name. Writes nothing. |
| `new_example_pair` | `name` (bare lowercase), optional `title` | `created` (core + `gui_*` + `mock_*`), `twin`, `next`, `checklist` (runner scripts, tests, docs). Refuses to overwrite (typed `conflict`). |
| `docs_lookup` | `topic` (1–200 chars), optional `limit` (1–50) | Heading-first `matches` (file, line, heading, excerpt), `total_matches`, `scanned_files`, `truncated`. |

### Resources and prompts

`resources/list` publishes a curated, existence-filtered set (root guidance
files, key docs, one resource per skill), `resources/read` accepts any curated
URI or `ngrs://repo/{path}`, and `resources/templates/list` publishes that
template. Reads are repository-confined (no absolute paths, no `..`, canonical
check against the real root, so symlinks cannot escape), capped at 2 MiB, and
UTF-8 only.

`prompts/list` serves one prompt per skill (`add-widget`, `book-update`,
`cocoa-backend`, `gallery-review`, `macos-verify`, `test-matrix`) plus
`verify-changes` and `claim-backlog-item`. Skill prompts read their `SKILL.md`
at call time (the file stays the source of truth) and take an optional `task`
argument.

Every tool descriptor also carries MCP annotations (`title`, `readOnlyHint`,
`destructiveHint`, `idempotentHint`, `openWorldHint: false`), so hosts can
auto-approve read-class calls and gate the rest.

### Verification lanes (MCP-003)

The lane table in `src/verify.rs` encodes the `test-matrix` skill's rules as
data — `mock_tests`, `nextest_ci`, `check_examples`, `lib_tests_win32`,
`check_examples_win32`, `gtk_lib_check`, `gtk_examples_check`,
`cocoa_cross_check`, `clippy`, `fmt_check`, `mcp_tests`, `mcp_smoke`,
`book_check`, `book_samples_check`, `backlog_check`, `mojibake_check`,
`example_coverage`, `dx_metrics`, and `gallery_verify` — plus two dynamic
families that are validated against the checkout before they resolve:
`example_run:<mock_name>` (the example file must exist) and
`script_test:<checker>` (`scripts/<checker>_test.py` must exist).

`verification_plan` maps paths to lanes: library sources add `mock_tests` +
`check_examples` + `clippy`; a backend file adds its platform lane
(`lib_tests_win32`/`check_examples_win32` on Windows, the GTK checks on Linux,
`cocoa_cross_check` from any host); examples add the coverage checker and,
for `mock_*`, their own runnable lane; `docs/backlog.md` adds
`backlog_check`; `docs/screenshots/` adds `gallery_verify`; `book/` adds
`book_check`; `tools/mcp/` adds `mcp_tests`; build/CI configuration adds the
default lanes. Lanes that need another host report `available_on_this_host:
false` with the reason instead of failing at spawn time, and prose-only paths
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

Protocol surface: `initialize` (with protocol-revision negotiation over
`2024-11-05`…`2025-06-18`, capabilities for tools + resources + prompts, and
server `instructions`), `ping`, `tools/list`, `tools/call`, `resources/list`,
`resources/read`, `resources/templates/list`, `prompts/list`, `prompts/get`.
Notifications get no response. Failures use MCP tool errors (`isError: true`)
whose text is `{ "error": { "kind", "message" } }` with kinds
`unknown_tool`, `invalid_arguments`, `conflict`, `locked`, and `io`;
`resources/read` failures use the protocol error `-32002` and `prompts/get`
failures use `-32602`. stdout carries protocol messages only; diagnostics go to
stderr.

## Backlog coordination: markdown stays the source of truth (MCP-002)

Decision: `docs/backlog.md` remains the single shared medium instead of a JSON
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

Coordination read side (B-284): `backlog_board` answers "what is everyone doing
right now" in one call — status/priority counts, WIP oldest-first with claim
ages, stale (`takeover_eligible`) claims, the next ready open rows, duplicate
ids, and the next free id. Claim ages use the hygiene checker's grammar
(`CLAIMED_AT_RE`; a date-only stamp ages from the end of that UTC day) and the
same 24 h staleness rule (`check_backlog.py::CLAIM_STALE_AFTER_HOURS`),
computed with no date dependency (Hinnant's `days_from_civil`). A takeover is a
normal `backlog_claim` with `expected_status: "claimed"`; the lock and
verify-after-write still give exactly one winner. `backlog_query` gained
`claimed_by` and `text` filters so an agent can list its own claims and search
for existing work before appending a duplicate row.

Evidence (B-282): unit tests cover validation, claim/update/append, cell
rejection, CRLF preservation, and a threaded 8-way claim race with exactly one
winner per row; `tests/concurrency.rs` proves the same across *processes* by
racing six real binaries (one claim winner, five typed conflicts; five appends
allocate five distinct ids); `scripts/mcp_stdio_smoke.py` drives
validate → claim → competing claim → update through the stdio session; and the
`mcp` CI job runs `backlog_validate` as the hook that fails when a new
malformed row appears.

## Design decision: hand-rolled JSON-RPC instead of `rmcp`

The official Rust SDK `rmcp` (3.3.0 at the time of this decision) requires
**Rust 1.88**, while this repository's MSRV is **1.81** (CI `msrv` job checks
the library with `dtolnay/rust-toolchain@1.81`), and its default features pull
an async/tokio stack (`tokio` io-util/codec, `schemars`, `uuid`, `pastey`) a
synchronous read-only dev tool does not need. Such dependencies would also
require a reproducibility/resolution review beyond this item's scope.

The hand-rolled core adds **no new workspace dependencies** — the member uses
`serde_json`, already pinned by the root crate — and keeps the server
synchronous, testable, and reproducible. Revisit the SDK when the MSRV moves
past 1.88 or the server grows transport features the SDK provides
(cancellation, resources/prompts, structured output); the tool registry and
dispatcher in `src/lib.rs` are shaped so that swap stays local.

## Layout

- `src/lib.rs` — protocol core (`Server::handle_message`), tool registry with
  JSON schemas, knowledge tools, `serve_stdio`, dispatch tests.
- `src/backlog.rs` — backlog parsing (shared with `scripts/check_backlog.py`
  semantics), validation, the advisory lock, atomic writes, and the
  `backlog_*` tools, with their unit tests.
- `src/main.rs` — binary CLI (`--repo-root`, `--tool`, `--help`, stdio default).
- `tests/concurrency.rs` — cross-process single-winner and id-allocation
  proofs driving the real binary.
- End-to-end lane: `scripts/mcp_stdio_smoke.py`, wired into CI as the `mcp`
  job along with the `backlog_validate` malformed-row hook.

## Verification lanes

- `cargo test -p ngrs-mcp` — protocol, registry parity canary, knowledge tools,
  custom-repo-root fixtures, backlog validation and serialized writes,
  threaded claim/append races, and the cross-process integration tests.
- `python3 scripts/mcp_stdio_smoke.py` — scripted stdio session against the
  built binary (initialize → initialized → ping → tools/list → tools/call),
  plus the scratch-repo backlog round trip (validate → claim → conflict →
  update) and clean EOF shutdown.
- Every existing lane stays untouched: the root package remains the default
  `cargo test` target, `cargo check --examples` uses default features, and
  backend features continue to gate only their own targets.
