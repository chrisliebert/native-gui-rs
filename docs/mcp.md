# MCP integration and the `ngrs-mcp` server

`ngrs-mcp` is this repository's own [Model Context Protocol](https://modelcontextprotocol.io)
server (MCP-001…MCP-005, backlog B-281…B-285). It speaks MCP over stdio and exposes
four things to an agent:

1. **Tools** — typed calls over project knowledge (widget model, docs, example
   parity), the shared backlog, verification lanes, and authoring/scaffolding.
2. **Resources** — the repository's guidance files, key docs, and workflow
   skills as readable MCP resources.
3. **Prompts** — the `.github/skills/` workflows and two protocol prompts as
   host-invokable prompts (slash commands in VS Code).
4. **Instructions** — a short "how to work here" block returned by
   `initialize`, so a host can seed the agent with the repository's workflows.

It is deliberately **not** a replacement for `rust-analyzer-mcp` (symbol-level
intelligence stays there), not a second build system (exec tools wrap the
existing cargo lanes and scripts), and not a hosted service (local stdio only).

The design record is `docs/spikes/mcp-development-acceleration.md`; the server
source is `tools/mcp/`.

## Quick start

### VS Code / Copilot

`.vscode/mcp.json` ships two servers:

| Server | Purpose |
| --- | --- |
| `rustAnalyzer` | `rust-analyzer-mcp` for hover/definition/references/diagnostics |
| `nativeGuiRs` | `ngrs-mcp`, launched as `cargo run --quiet -p ngrs-mcp` from the workspace root |

The committed configuration is **host-neutral**: `rust-analyzer-mcp` is launched
by full path (`${userHome}/.cargo/bin/rust-analyzer-mcp`, where
`cargo install` puts it on Linux, macOS, and Windows alike) and no backend
feature flag is passed. To analyze backend-gated code (`gtk-backend`,
`windows-backend`), add your host's feature to the `rustAnalyzer` entry
locally — `["--features", "gtk-backend"]` on Linux, `["--features",
"windows-backend"]` on Windows — but do not commit it: a committed
host-specific flag is a spawn failure on every other host (the
`spawn rust-analyzer-mcp ENOENT` incident, B-285).

### CLI (no editor)

```console
cargo run --quiet -p ngrs-mcp                       # serve MCP over stdio
cargo run --quiet -p ngrs-mcp -- --tool backlog_board '{"ready_limit":5}'
cargo run --quiet -p ngrs-mcp -- --tool verification_plan --args-file plan.json
python3 scripts/mcp_stdio_smoke.py                  # scripted end-to-end session
```

`--repo-root PATH` points the server at another checkout; `--args-file PATH`
avoids shell JSON quoting (PowerShell/cmd.exe mangle inline JSON).

### Adopters (using native-gui-rs from your own agent)

```console
cargo install --path tools/mcp          # installs the `ngrs-mcp` binary
ngrs-mcp --repo-root /path/to/native-gui-rs
```

Point an MCP-capable host at the binary and the library checkout:

```json
{
  "servers": {
    "nativeGuiRs": {
      "type": "stdio",
      "command": "ngrs-mcp",
      "args": ["--repo-root", "/path/to/native-gui-rs"]
    }
  }
}
```

`widget_catalog`, `widget_props`, `ui_snippet`, `new_widget_scaffold`,
`design_validate`, `design_scaffold`, `design_audit`, and `design_to_rust` work against the library build itself; the backlog, docs, and
verification tools need a native-gui-rs checkout (they read `docs/backlog.md`, `docs/`,
`book/`,
and the repository scripts). Distribution decision (MCP-005): path-install
(`cargo install --path`) now, crates.io publication deferred until the
protocol surface and tool schemas stop moving; `publish = false` stays until
then.

## Tools

Read class tools have no side effects. Exec tools run allowlisted commands
only. Mutate tools write inside the checkout through the serialized paths
described below. Every descriptor carries MCP tool annotations
(`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint: false`),
so hosts can auto-approve reads and gate the rest.

| Tool | Class | What it answers |
| --- | --- | --- |
| `widget_catalog` | read | The portable `WidgetKind`s, from `abstractable_widget_types()`. |
| `widget_props` | read | One kind's settable properties (the same `WidgetProperty` table every `Ui::set_*` guard consults), universal setters, per-kind defaults, doc pointers. |
| `example_parity` | read | `gui_*`/`mock_*` twin coverage and the gaps. |
| `docs_lookup` | read | Heading-first search over `docs/`, `book/`, and the skills: file, line, heading, excerpt. |
| `design_validate` | read | One `.ngrs-design.json` validated through the library design model: `valid` plus path-addressed errors, or a summary (schema, version, title, node count, kind histogram). |
| `design_scaffold` | read | A valid, empty `.ngrs-design.json` as text, seeded through the library serializer so it passes `design_validate` by construction; `title`, `width`/`height` (1..=16384, default 640×480), and `background` (`#RRGGBB`/`#RGB`) parameterize it. |
| `design_audit` | read | The deterministic builder rules over one `.ngrs-design.json`: out-of-bounds, sibling overlap, 8 px snap drift, minimum sizes (24×24 for interactive kinds per WCAG 2.2 SC 2.5.8, one grid cell otherwise), duplicate sibling z, backgrounds where neither black nor white text reaches 7:1, interactive kinds without a label, and the node budget. Findings are path-addressed with severities; the tool never refuses a document (malformed JSON and loader errors come back as data), and the raw-JSON rules also cover documents the loader rejects. Seeded in `tools/mcp/tests/fixtures/design_audit_{clean,defects,duplicate_z}.json`. |
| `design_to_rust` | read | A valid `.ngrs-design.json` rendered as a compiling app skeleton (window, layout containers, widget calls, id variables, event-route stub); invalid documents are refused with `design_validate`'s path-addressed errors, and props outside the covered subset are reported instead of dropped. The golden sample is `examples/dx_design_skeleton.rs`. |
| `ui_snippet` | read | A JSON widget tree rendered as a `ui!` block, validated against the library's property guards. |
| `new_widget_scaffold` | read | The `add-widget` checklist as data: ordered files with ready-to-paste stubs. Writes nothing. |
| `new_example_pair` | mutate | Creates `examples/common/<name>_core.rs` + `gui_<name>.rs` + `mock_<name>.rs` (never overwrites) and returns the runner/docs checklist. |
| `backlog_query` | read | Backlog rows by id/status/priority/claimant/item text. |
| `backlog_board` | read | Coordination snapshot (see below). |
| `backlog_validate` | read | Structural table checks with line-numbered issues. |
| `backlog_claim` | mutate | Takes an open row; exactly one winner. |
| `backlog_update` | mutate | Status/claimant/plan/notes edits under the same lock. |
| `backlog_append` | mutate | Appends a row with the next free `B-nnn` id. |
| `verification_plan` | read | Maps changed paths to the test-matrix lanes, with exact commands, exit criteria, and host availability. |
| `run_lane` | exec | Runs one allowlisted lane with pinned cwd, timeout + kill, capped output. |
| `example_run` | exec | Runs a `mock_*` walkthrough headlessly and reads its PASS/FAIL summary; refuses `gui_*`. |
| `gallery_verify` | exec | Wraps `scripts/update_screenshot_gallery.py --verify`. |

### Resources

`resources/list` publishes a curated, existence-filtered set: the root
guidance files (`README.md`, `AGENTS.md`, `CONTRIBUTING.md`), the key docs
(`docs/backlog.md`, this file, widget reference, roadmap, testing matrix, test
plan), and one resource per skill (`ngrs://skill/add-widget`, …).
`resources/templates/list` publishes `ngrs://repo/{path}` for any other text
file. Reads are repository-confined (no absolute paths, no `..`, canonicalized
against the real root, so symlinks cannot escape), capped at 2 MiB, UTF-8 only.

### Prompts

`prompts/list` serves one prompt per skill (`add-widget`, `book-update`,
`cocoa-backend`, `gallery-review`, `macos-verify`, `test-matrix`) plus
`verify-changes` and `claim-backlog-item`. Skill prompts read their
`SKILL.md` at call time — the file stays the source of truth — and accept an
optional `task` argument, which is spliced into the message so a host command
like `/mcp.native-guiRs.add-widget Timeline` arrives pre-scoped.

## The backlog interface (coordination for concurrent agents)

`docs/backlog.md` remains the single shared medium: humans and agents read and
diff the same table, and the tools add serialization and schema checks around
it. The write path is identical for `backlog_claim`, `backlog_update`, and
`backlog_append`:

1. **Advisory lock** — a create-new lock file in the platform temp directory,
   keyed by the canonical repository root, shared by independent processes and
   threads; a lock abandoned by a crashed writer is taken over after 30 s;
   waiting gives up after 5 s with a typed `locked` error.
2. **Re-read under the lock** — the row is located from disk; claims reject
   anything that is not `open` (or not the caller's `expected_status`).
3. **Schema-checked edit** — exactly eight cells; caller text must not contain
   raw pipes (escape as `\|`) or line breaks; ids match `B-nnn`.
4. **Atomic write** — temporary file plus rename.
5. **Verify after write** — re-read and compare; a foreign writer that ignored
   the lock surfaces as a typed `conflict`, never a phantom success.
6. **Next-free id allocation** happens under the same lock.

Concurrency evidence: unit tests cover a threaded 8-way claim race with exactly
one winner; `tools/mcp/tests/concurrency.rs` races six real binaries (one claim
winner, five typed conflicts; five appends allocate five distinct ids); the
`mcp` CI job runs the stdio smoke and validates the shared table on every push.

### Claim-first protocol

1. `backlog_board` — read the room: status/priority counts, work in progress
   (oldest first), stale claims, next ready rows, duplicate ids, next free id.
2. `backlog_query` — search before you work (`text=` catches an existing row,
   `claimed_by=` lists your own claims) so two agents do not do the same thing
   twice.
3. `backlog_claim` `{id, agent, plan}` — `agent` is `name YYYY-MM-DD HH:MM UTC`.
   A lost race is a typed `conflict`; pick other work instead of retrying
   blindly.
4. `backlog_update` — keep Plan/Notes truthful while you work
   (`append_notes` accumulates progress).
5. Close with `backlog_update` `{status: "done"}` and put the evidence in
   Notes: commands run, artifacts, residual gaps filed as new rows.

### Stale claims and takeover

A claim older than **24 hours** is takeover-eligible — the same threshold and
timestamp grammar as `scripts/check_backlog.py` (`CLAIM_STALE_AFTER_HOURS`; a
date-only stamp ages from the end of that UTC day, so a same-day claim is never
treated as older than it can be). `backlog_board` reports each claim's age and
`takeover_eligible`, most-stale first.

Takeover uses the normal claim path with `expected_status: "claimed"`; the lock
and verify-after-write still make exactly one racer win. Do not *silently*
re-claim live work: if the claimant is not you, say so in the row's notes when
you take over (the hygiene checker warns on stale claims, it never reassigns
them).

### `backlog_board` fields

| Field | Meaning |
| --- | --- |
| `by_status`, `by_priority` | Counts over well-formed rows. |
| `work_in_progress` | Claimed rows, oldest first: `claimed_by`, `age_hours`, `takeover_eligible`. |
| `stale_after_hours`, `stale_claims` | The threshold in effect and the rows over it. |
| `ready`, `ready_total`, `ready_limit` | Open rows, P0→P3 then id; `ready_total` is the full count even when truncated. |
| `duplicate_ids` | ids appearing on more than one row, with line numbers. |
| `next_free_id` | The id `backlog_append` would allocate. |
| `malformed_rows`, `rows` | Table hygiene, matching `backlog_validate`. |

## Verification lanes

`verification_plan` encodes the `test-matrix` skill's rules as data and
`run_lane` executes them. Pass the repository-relative paths you changed; the
plan returns every applicable lane with its exact command, exit criteria, and
`available_on_this_host` (a lane that needs another host explains itself
instead of failing at spawn time). Lanes are allowlisted by construction —
commands never come from tool input — the working directory is pinned to the
repository root, timeouts kill the child, and full logs land under
`target/mcp-exec/` while the response carries only a capped summary (status,
failing tests, first error block, tail).

`example_run` runs `mock_*` walkthroughs headlessly; `gui_*` names are refused
because this tier never opens interactive windows unattended.

## Security and consent model

Three classes, each with explicit defaults:

1. **Read tools** — no side effects, always enabled, annotated `readOnlyHint`.
2. **Exec tools** — allowlisted commands only (the lane tables in
   `tools/mcp/src/verify.rs`); never a shell, never tool-supplied command
   text; pinned cwd; timeout with kill; output caps; logs under `target/`;
   no network use by the server itself.
3. **Mutate tools** — confined to the checkout (`docs/backlog.md` under the
   advisory lock; `examples/` for scaffolding), refuse to overwrite, never
   delete, and return what changed.

Additional rules: nothing reads outside the repository root; tool input and
output carry no secrets; every exec/mutate call names the artifact it touched
so an audit trail exists; and there is no autonomous mutation — every write
happens because a caller asked for it, in a call the host can gate.

**Consent guidance.** Auto-approve read tools. Gate exec tools if you care
about minutes: `mock_tests`, `clippy`, and `check_examples` are bounded and
headless, while `nextest_ci` and platform lanes are heavier. Gate
`new_example_pair` and the `backlog_*` mutations per your trust model — they
are confined and reversible (git), but they do write.

## Making agents use it

Availability is step one; the rest is making the tool path the path of least
resistance, then gating it. What this repository commits:

| Lever | Where | What it does |
| --- | --- | --- |
| Editor/CLI config | `.vscode/mcp.json`, `.mcp.json` | The server starts for VS Code/Copilot and Claude Code-compatible clients with no per-session setup. |
| Always-loaded instructions | `.github/copilot-instructions.md`, `CLAUDE.md`, `AGENTS.md` | Every session starts with "claim first, plan verification first" in context instead of buried in a doc. |
| Server instructions | `initialize.instructions` | Hosts that surface server instructions get the same workflow block without reading any file. |
| Skills as prompts | `prompts/list` | `add-widget`, `test-matrix`, … are invokable (for example `/mcp.nativeGuiRs.add-widget`) instead of remembered. |
| Visibility | `backlog_board` | WIP, claim ages, and stale claims are one call away, so claiming is visibly the norm rather than a rule to remember. |
| CI gates | the `mcp` job (`cargo test -p ngrs-mcp`, `scripts/mcp_stdio_smoke.py`, `backlog_validate`) plus the hygiene job's `check_backlog.py` | A malformed table or a broken protocol surface fails the push, whoever caused it. |
| Review gate | `.github/pull_request_template.md` | The PR records the claimed row, the lanes run, and the evidence tier. |

**Approvals.** VS Code asks the first time each tool runs — choose "Always allow"
for the read-class tools so planning calls never stall on a prompt. Server-level
gating lives in the `chat.mcp.*` settings (and managed policies);
`chat.tools.global.autoApprove` auto-approves *every* tool, so treat it as a
deliberate opt-in, not a default.

None of this can force an agent that ignores its instructions. The realistic
enforcement chain is: instructions make the right path cheap, the board makes
who-is-doing-what visible, CI catches protocol damage, and the PR checklist makes a
reviewer notice when a row was never claimed or a lane was never run.

### When the server is not available

Keep working — follow the same protocol by hand, and say so:

- **Backlog:** edit `docs/backlog.md` only around `scripts/check_backlog.py` (run it
  before and after), keep one claimant per row with a `name YYYY-MM-DD HH:MM UTC`
  stamp, and record the evidence in Notes.
- **Verification:** read `.github/skills/test-matrix/SKILL.md` and run the cargo and
  script commands it names.
- **Skills:** read `.github/skills/<name>/SKILL.md` directly — the prompts serve the
  same text.

Record "ngrs-mcp unavailable" in the row's Notes so the fallback is visible to the
next agent.

## Troubleshooting

| Symptom | First check |
| --- | --- |
| Server does not start in VS Code | `${userHome}/.cargo/bin/rust-analyzer-mcp` exists (`cargo install rust-analyzer-mcp`); the workspace has `tools/mcp`. |
| `spawn rust-analyzer-mcp ENOENT` | The command was changed to a bare name; `~/.cargo/bin` is not on every host's `PATH`. Restore the full path. |
| Backend code missing from hover/diagnostics | Add your host's `--features` flag locally (see Quick start); never commit it. |
| `tools/list` looks stale | The host caches capability lists; restart the server (`MCP: List Servers` → Restart). |
| A lane says `available_on_this_host: false` | Read its `unavailable_reason` — usually another platform or a missing script/toolchain. |
| `backlog_claim` returns `locked` | Another writer holds the advisory lock for 5 s; retry once. |
| `conflict` on claim/update | Re-read with `backlog_query`/`backlog_board`; the row moved. |

## Maintenance

- Source: `tools/mcp/src/` — `lib.rs` (protocol core, registry), `backlog.rs`,
  `verify.rs`, `authoring.rs`, `resources.rs`, `prompts.rs`.
- Tests: `cargo test -p ngrs-mcp` plus `python3 scripts/mcp_stdio_smoke.py`;
  the `mcp` job in `.github/workflows/ci.yml` runs both and validates the
  shared backlog through `backlog_validate`.
- The protocol layer is hand-rolled on `serde_json` only (no new workspace
  dependencies; MSRV-safe). Revisit the official `rmcp` SDK if the MSRV moves
  past 1.88 or the server grows transport features (HTTP, subscriptions).
- When a tool, resource, or prompt changes, update this file, the tool table in
  `tools/mcp/README.md`, the smoke script, and the `verification_plan` lane
  notes in the same change.
