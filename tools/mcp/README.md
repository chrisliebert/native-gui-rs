# `ngrs-mcp` — MCP stdio server for native-gui-rs tooling

A small, **read-only** Model Context Protocol server that lets agent tooling
inspect native-gui-rs repository knowledge over newline-delimited JSON-RPC 2.0
on stdio — the MCP stdio transport — without shelling out to ad-hoc commands.

Backlog item: **B-281 (MCP-001)**, from
`docs/spikes/mcp-development-acceleration.md`. The protocol core was proven by
the `examples/mcp_stdio_prototype.rs` spike (B-280); this crate is its
production home.

## Quickstart

```console
# Serve MCP over stdio (what editors launch).
cargo run -p ngrs-mcp

# Call one tool for a human-readable smoke, no editor needed.
cargo run -p ngrs-mcp -- --tool backlog_query '{"status":"open","limit":5}'

# Read repository data from another checkout.
cargo run -p ngrs-mcp -- --repo-root /path/to/native-gui-rs --tool widget_catalog

# Unit tests (protocol, tools, parsing).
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

All tools are read-only and answer from an explicit repository root
(`--repo-root`, defaulting to the checkout that contains this crate).

| Tool | Arguments | Returns |
| --- | --- | --- |
| `widget_catalog` | none | `count` + `kinds` — the portable widget kinds, read from `native_gui_rs::abstractable_widget_types`. |
| `example_parity` | none | `gui_count`, `mock_count`, `pair_count`, `pairs`, `gui_only`, `mock_only` — `examples/` twin coverage. |
| `backlog_query` | `id`, `status` (`open`/`claimed`/`done`), `priority` (`P0`–`P3`), `limit` (1–200) | `matched`, `returned`, `limit`, `malformed_rows`, `rows` (id, priority, item, status, claimed_by). |

`backlog_query` splits table rows on unescaped pipes with the same cell
semantics as `scripts/check_backlog.py::split_row_cells` (`\|` stays in-cell
content, cells are trimmed, well-formed rows have exactly eight cells);
structurally broken rows are counted in `malformed_rows` instead of being
misread.

Protocol surface: `initialize`, `ping`, `tools/list`, `tools/call`
(protocol revision `2025-06-18`). Notifications get no response. Failures use
MCP tool errors (`isError: true`) whose text is
`{ "error": { "kind", "message" } }` with kinds `unknown_tool`,
`invalid_arguments`, and `io`. stdout carries protocol messages only;
diagnostics go to stderr.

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
  JSON schemas, the three tools, `serve_stdio`, unit tests.
- `src/main.rs` — binary CLI (`--repo-root`, `--tool`, `--help`, stdio default).
- `tests` live in the library's `#[cfg(test)]` module; the end-to-end stdio
  lane is `scripts/mcp_stdio_smoke.py`, wired into CI as the `mcp` job.

## Verification lanes

- `cargo test -p ngrs-mcp` — protocol, registry parity canary, tools, parsing,
  custom-repo-root fixtures.
- `python3 scripts/mcp_stdio_smoke.py` — scripted stdio session against the
  built binary (initialize → initialized → ping → tools/list → tools/call).
- Every existing lane stays untouched: the root package remains the default
  `cargo test` target, `cargo check --examples` uses default features, and
  backend features continue to gate only their own targets.
