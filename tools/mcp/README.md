# `ngrs-mcp` — MCP stdio server for native-gui-rs tooling

A small Model Context Protocol server that lets agent tooling inspect
native-gui-rs repository knowledge and coordinate through the shared backlog
over newline-delimited JSON-RPC 2.0 on stdio — the MCP stdio transport —
without shelling out to ad-hoc commands. Knowledge tools are read-only;
the backlog coordination tools write to `docs/backlog.md` under an advisory
lock with verify-after-write semantics.

Backlog items: **B-281 (MCP-001)** protocol core and **B-282 (MCP-002)**
serialized backlog coordination, from
`docs/spikes/mcp-development-acceleration.md`. The protocol core was proven by
the `examples/mcp_stdio_prototype.rs` spike (B-280); this crate is its
production home.

## Quickstart

```console
# Serve MCP over stdio (what editors launch).
cargo run -p ngrs-mcp

# Call one tool for a human-readable smoke, no editor needed.
cargo run -p ngrs-mcp -- --tool backlog_query '{"status":"open","limit":5}'

# Claim a row (serialized write; one winner per row).
cargo run -p ngrs-mcp -- --tool backlog_claim '{"id":"B-123","agent":"backlog-dev 2026-09-13 04:00 UTC"}'

# CI-style structural check of the table.
cargo run -p ngrs-mcp -- --tool backlog_validate

# Read repository data from another checkout.
cargo run -p ngrs-mcp -- --repo-root /path/to/native-gui-rs --tool widget_catalog

# Unit tests (protocol, tools, parsing, concurrency).
cargo test -p ngrs-mcp

# End-to-end stdio smoke (scripted session against the real binary).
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
| `backlog_query` | `id`, `status` (`open`/`claimed`/`done`), `priority` (`P0`–`P3`), `limit` (1–200) | `matched`, `returned`, `limit`, `malformed_rows`, `rows` (id, priority, item, status, claimed_by). |
| `backlog_validate` | none | `rows`, `issue_count`/`issues`, `warning_count`/`warnings` — cell count, id shape, duplicate ids, vocabulary, claimants on claimed rows, done rows without a result note (warning). |
| `backlog_claim` | `id`, `agent`, optional `plan`, optional `expected_status` (default `open`) | `claimed`, `id`, `claimed_by`, `line` — open rows only; a lost race is a typed `conflict`. |
| `backlog_update` | `id`, plus any of `status`, `claimed_by`, `plan`, `notes` (replace), `append_notes` (append after a space) | `updated`, `changes`, `status`, `claimed_by`. |
| `backlog_append` | `priority`, `item`, `source`, optional `plan`, `notes`, `status` (default `open`), `claimed_by` (required with `claimed`) | `appended`, allocated `id`, `line`, `row` summary. |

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
