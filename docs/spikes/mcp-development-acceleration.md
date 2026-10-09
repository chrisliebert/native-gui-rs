# MCP Development-Acceleration Research (DX-010)

Status: research complete — proposals filed as MCP-001 … MCP-005 in `docs/backlog.md`.
Date: 2026-09-13 · Backlog: **B-280** · Prototype: `apps/native-gui-examples/examples/mcp_stdio_prototype.rs`

Related: `docs/spikes/app-authoring-dx-research.md` (DX-001),
`docs/quality/testing-matrix.md` (MATRIX/L levels),
`.github/skills/add-widget/SKILL.md`, `.github/skills/test-matrix/SKILL.md`,
`.github/skills/gallery-review/SKILL.md`, `.vscode/mcp.json`, `docs/design/wysiwyg-editor-design.md`,
`docs/roadmaps/wysiwyg-builder-five-year-plan.md` (PLAN-001).

## 1. Executive summary

**Question.** How can MCP (Model Context Protocol) tooling be built into `native-gui` so
that development — the project's own, and that of adopters building apps with the library — gets
meaningfully faster?

**Current state.** The repository already consumes one MCP server: `.vscode/mcp.json` runs
`rust-analyzer-mcp` (symbols, diagnostics) pointed at a Linux home path. It provides **code
intelligence**, but nothing about this project's own knowledge and workflows: the widget model,
the 40-file docs set, the 278-row backlog, the 37 example pairs, and 14 verification scripts are
all still navigated by reading files and grepping.

**Where the time actually goes (measured 2026-09-13):**

| Surface | Size | Observed friction |
|---|---|---|
| `docs/backlog.md` | 314 lines, **278 B-rows** (163 open, 5 claimed, 104 done) | Multi-agent coordination by raw markdown edits; **28 rows (≈10%) have column corruption** from raw `|` inside cells; anchor drift/lost-update risk on every append |
| Example grid | 48 `gui_*`, 40 `mock_*`, 37 pairs, 11 gui-only, 3 mock-only | Parity gaps are discovered by scripts/greps, not by a queryable model |
| Widget model | **27 portable kinds** (`abstractable_widget_types()`) | Agents learn the catalog from docs; no machine-readable "what can this kind do" surface |
| Docs | 40 files + spikes; 5 skills; 14 scripts | The same facts live in several docs (widget reference, roadmap, test plan, matrix); freshness is managed by convention |
| Verification | cargo lanes + 14 scripts (mock/examples/GTK/Xvfb/screenshots/cocoa cross) | "Which lane do I run for this change?" is learned from skills and matrix docs by hand |

**Findings.** MCP is a good fit for exactly these gaps, in two tiers:

1. **Repo/agent tier (internal acceleration).** Typed tools over project knowledge and workflows:
   query the backlog and claim rows atomically; look up widget capability metadata; compute
   example parity; route changed paths to verification lanes and run them; generate `ui!`/`Node`
   snippets; scaffold example pairs with the runner/doc checklist attached.
2. **Adopter tier (product acceleration).** The same core, packaged for app developers' agents:
   `widget_catalog`-style knowledge, design-document validation, and code generation on top of
   the DX-002…DX-009 authoring APIs — making "build an app with Native GUI via your AI tool"
   a first-class workflow. The WYSIWYG builder plan (B-279) and the DX program (B-256…B-263)
   make this cheaper: every ergonomic API added there is also a codegen target.

**Recommendation.** Prototype now (done, section 6), then land five bounded items
(section 7): protocol core in a new `tools/mcp` workspace crate (MCP-001) → backlog coordination
+ repair of the 28 corrupted rows (MCP-002) → verification-lane tools with an exec safety model
(MCP-003) → authoring/scaffolding tools (MCP-004) → portable integration for VS Code/CI/adopters
(MCP-005). MCP-002 is the highest-leverage item because concurrent agents — this repo's actual
development model — pay the coordination cost on every single unit of work.

**Prototype evidence (in-tree).** `apps/native-gui-examples/examples/mcp_stdio_prototype.rs` implements the MCP stdio
handshake (`initialize`, `ping`, `tools/list`, `tools/call`, notification semantics) and three
read-only tools with **zero new dependencies**; 8 protocol tests pass, and live stdio runs report
27 widget kinds, the 37/11/3 example-pair split, and the backlog's 163/5 counts with 28 malformed
rows flagged.

## 2. What MCP is, and why it fits this repository

MCP is a JSON-RPC 2.0 protocol (over stdio, SSE, or streamable HTTP) through which a host (an
IDE agent, a chat client, a CLI) discovers and calls **tools**, reads **resources**, and fetches
**prompts** from a local server. For a repository like this one, the important properties are:

- **Typed calls instead of prose lookups.** "Give me every widget kind with a checked state" is a
  function call returning JSON, not a grep-and-read exercise.
- **Single source of truth.** Tools read the same `src/` metadata, `docs/backlog.md`, and scripts
  that humans use, so answers cannot go stale in a separate index.
- **Write-side discipline.** For coordination artifacts (the backlog), a server can validate,
  lock, and serialize writes that raw file edits cannot.
- **Reuse of existing automation.** Scripts and cargo lanes already exist; tools are thin,
  structured wrappers, not a new build system.

The repo is already MCP-shaped in three ways: it consumes an MCP server (`rust-analyzer-mcp`), it
ships skills that encode workflows (`add-widget`, `test-matrix`, `gallery-review`), and it has a
large, structured, machine-readable public model (`WidgetKind`, `WidgetSpec`, `UiEvent`,
`DesignDocument`). What is missing is a server that exposes **this project's** knowledge and
actions, as opposed to the language server's.

### 2.1 One real defect found while writing this

`.vscode/mcp.json` points at `"command": "/home/chris/.cargo/bin/rust-analyzer-mcp"` — a Linux
home path. On this Windows workstation (and on any host but that one user account) the configured
server cannot start. MCP integration therefore also needs a portability pass (platform-conditional
commands or a documented per-host override), which MCP-005 owns.

## 3. Integration opportunities

Each row: what is painful today → the tool surface that removes the pain → data source.

### T1 — Widget and API knowledge (read-only)

Today agents read `docs/reference/widget-reference.md` + `crates/native-gui-core/src/widgets.rs` and still ask "does this kind
support a checked state / value / selection / drag?".

Tools:

- `widget_catalog` — the 27 kinds with display names (prototype implements the basic form).
- `widget_props(kind)` — settable properties, events emitted, per-backend support, from
  `WidgetSpec` + per-backend guards.
- `parity_matrix()` — widget × {Mock, GTK, Win32, Cocoa} implemented/typed-error status
  (derivable from backend match arms and the docs).
- `docs_lookup(topic)` — the canonical section for a term (widget reference, roadmap, test plan),
  returning file + heading + excerpt, so answers cite sources.

Data sources: `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `docs/reference/widget-reference.md`,
`docs/roadmaps/widget-expansion-roadmap.md`, `docs/quality/testing-matrix.md`.

### T2 — Backlog coordination (read + mutate, serialized)

Today: 278 rows in one markdown table, edited concurrently by several agents; **28 rows are
column-shifted** because a raw `|` slipped into a cell; claims are racy (re-read → edit → hope);
IDs are allocated by regexing for the max, and duplicates/deviations have happened repeatedly
(B-030 renumbering, B-154→B-178 collisions, B-233-style drift during concurrent additions).

Tools:

- `backlog_query(id/status/priority/label, limit)` — read side (prototype implements it and
  **counts malformed rows**, which is how the 28 were found).
- `backlog_claim(id, agent, timestamp_utc)` — atomic: lock file → re-read → verify `open` →
  write `claimed` → verify → release; rejects rows that changed since the caller last read.
- `backlog_update(id, status, notes, result)` — append-only result recording with schema checks.
- `backlog_append(priority, item, source, plan)` — allocates the next free ID under the same lock
  and validates the row shape (exactly the 8 table columns, no raw `|` in cells).
- `backlog_validate()` — CI-friendly check: malformed rows, missing IDs, duplicate IDs, status
  vocabulary, claimed-without-agent rows.

Design decision to make in MCP-002: keep `docs/backlog.md` as the source of truth with
server-serialized writes (recommended: preserves the human-readable history and existing habits),
or maintain a JSON index and generate the markdown. Either way the validator must run in CI.

### T3 — Verification routing and execution (exec class)

Today each agent re-derives which lanes apply (Mock tests; `cargo check --examples`;
`--features windows-backend`; GTK lib/example checks; cocoa cross-target; mock walkthroughs;
screenshot/gallery verification) from the `test-matrix` skill and `docs/quality/testing-matrix.md`.

Tools:

- `verification_plan(changed_paths)` — returns the applicable lanes with exact commands and
  expected exit criteria (encodes the test-matrix skill as data).
- `run_lane(lane, timeout)` — allowlisted execution with structured results: pass/fail, failing
  test names, first error block, duration. Read-only consumers get compact output instead of
  multi-thousand-line logs.
- `gallery_verify()` — wraps `python scripts/update_screenshot_gallery.py --verify`.
- `example_run(name, args)` — runs `mock_*` examples headlessly and returns their PASS/FAIL
  summary (never launches interactive GUI windows unattended).

Safety: explicit command allowlist, absolute working directory pinned to the repo root, timeout
with kill, output caps, no network by default, audit lines on stderr.

### T4 — Authoring and design tools (read + pure functions)

Today code generation is done from examples by imitation; the WYSIWYG document model
(`DesignDocument`, B-055) and the DX authoring plan are not connected to agents.

Tools:

- `ui_snippet(widgets, layout)` — emit `ui!`/`Node`/`Bindings` code for a widget set; consumes the
  DX-002…DX-009 APIs as they land (this is where the two research programs compound).
- `widget_props(kind)` (shared with T1) feeding correct setter calls.
- `design_validate(json)` — run the `DesignDocument` invariants (schema version, ids, parentage,
  per-kind prop guards) and return path-addressed errors; reuse the validation code from
  `apps/native-gui-examples/examples/common/wysiwyg_editor/`, which should move into the library if the tool is to be
  product-grade.
- `design_to_rust(json)` — app skeleton (window, layouts, ids, event routes) from a design file;
  the reverse direction (`rust_to_design`) is a stretch that requires parsing or instrumentation.

### T5 — Example and test scaffolding (read + write, confined)

Today the `add-widget` skill prescribes: Mock first → GTK → Win32 → example pair → runner scripts
→ docs (widget reference, roadmap, README table, testing matrix) — and reviewers repeatedly catch
missed entries.

Tools:

- `new_widget_scaffold(kind, options)` — creates the `WidgetKind`/`WidgetSpec` stubs and the
  required test/doc checklist items, returning the remaining manual steps.
- `new_example_pair(name)` — creates `apps/native-gui-examples/examples/common/<name>_core.rs` (backend-agnostic core),
  `apps/native-gui-examples/examples/gui_<name>.rs`, `apps/native-gui-examples/examples/mock_<name>.rs`, and returns the runner-script and docs
  entries to add (validated by `example_parity`).

Writes are path-confined, refuse to overwrite, and always return a checklist instead of silently
touching many files.

### T6 — Integration, portability, and CI

- Fix `.vscode/mcp.json` portability (per-platform command, documented override) and add a
  headless CI smoke that drives the server over stdio with a scripted session (initialize →
  tools/list → one tool call → assert).
- Cross-link skills to tool names (skills stay the prose explanation; tools are the executable
  path), keeping the `agent-customization` conventions.
- Adopter tier: document "use Native GUI from your agent" and decide distribution (cargo
  install, GitHub releases, or the library repo's `tools/` directory) — gated on MCP-001..004
  proving useful internally first.

## 4. Architecture options

| Option | Shape | Pros | Cons | Verdict |
|---|---|---|---|---|
| A. In-crate feature + bin | `src/mcp/` module and a `[[bin]]` with `required-features = ["mcp-server"]` | Single crate; tools can call library internals directly | Grows the feature matrix; pulls server deps into the library's dependency graph; violates "default features empty" spirit | Fallback |
| B. Workspace `tools/mcp` crate | New workspace member, path-depends on the library (default features for metadata; optional backend features for parity tools) | Clean separation; own dependency set (for example `rmcp` + `schemars`); can ship as `cargo install` binary; CI can build it in its own lane | Introduces a workspace (`[workspace] members`); one more manifest to maintain | **Recommended** (MCP-001) |
| C. External repository | Server lives outside; depends on published crates | Maximum isolation; mirrors `rust-analyzer-mcp` | Cannot evolve in lockstep with the backlog/docs; PRs fragment | Not now; revisit for adopters |

Long-term; this repository already has structured metadata (`serde` + `serde_json` are core
dependencies), so schema generation reuses existing derives rather than adding a parallel model.

## 5. Safety and trust model

Three classes, each with defaults:

1. **Read tools** (catalog, queries, plan computation): no side effects; always enabled.
2. **Exec tools** (test/check/screenshot lanes): allowlisted commands only; pinned working
   directory; timeout + kill; capped output; `--dry-run` support; never launch interactive GUI
   windows unattended; screenshot capture declared as writing to `docs/screenshots/` (opt-in).
3. **Mutate tools** (backlog claim/update/append, scaffolding): confined to repository paths;
   advisory file lock; verify-after-write; refuse to overwrite; never delete; every write returns
   the diff of what changed.

Non-negotiables: no secrets in tool input/output, no network access by default, tools do not read
outside the repository, and every exec/mutate call is logged with agent-provided identity so the
audit trail mirrors the backlog's `Claimed by` convention.

## 6. Prototype evidence (`apps/native-gui-examples/examples/mcp_stdio_prototype.rs`)

Zero-new-dependency prototype (serde_json only), structured as a pure `handle_message(&str) ->
Option<String>` core plus a stdio server and a `--tool` CLI. Implements `initialize`, `ping`,
`tools/list`, `tools/call`, notifications (no response), JSON-RPC errors (`-32700`, `-32601`),
and three read-only tools.

Observed results (2026-09-13):

- `cargo test --example mcp_stdio_prototype` → **8 passed, 0 failed**.
- Live stdio smoke: `initialize` returns `protocolVersion: "2025-06-18"`, tool capability, and
  server info; exit 0.
- `widget_catalog` → **27** portable kinds.
- `example_parity` → `gui=48`, `mock=40`, **`pairs=37`**, `gui_only=[declarative_demo,
  event_dispatch, menu_example, multi_widget, spin_control, vulkan_paint,
  widget_background_colors, widget_container_directions, widget_container_scroll,
  widget_file_chooser_dialog, widget_theme]`, `mock_only=[demo, i18n, ui_macro]`.
- `backlog_query {status:"open"}` → `matched=163`, `returned=50` (limit), `malformed_rows=28`;
  `{status:"claimed"}` → `matched=5`. The malformed count is the strict-parser result: 28 rows
  contain raw `|` characters in cells, shifting columns for every naive parser.

What it proves:

1. The MCP stdio handshake and tool-call envelope are implementable in ~400 lines with no new
   dependencies and full unit-testability (no daemon, no network).
2. Repository knowledge tools return immediately and deterministically; all three tools answer
   questions that currently take several file reads.
3. The strict backlog parser quantifies table corruption — direct evidence for MCP-002's
   validator and repair pass.

What it does not prove (limits):

- It is not production MCP: no SDK, no schema negotiation, no cancellation/progress, no HTTP
  transport, and a pinned protocol revision.
- No exec or mutate tools are prototyped; their safety model is design-only here.
- `example_parity` only compares file-name prefixes, not capability parity inside examples.
- The parser is hand-rolled and line-based; MCP-002 should decide between a real markdown table
  parser and generated-markdown-from-index.

## 7. Phased plan (MCP-001 … MCP-005)

### MCP-001 — `tools/mcp` workspace crate and protocol core

**Outcome.** New workspace member with the MCP server: transport (stdio), tool registry with
schemas, structured errors, read-only tier (lift `widget_catalog`, `example_parity`,
`backlog_query` from the prototype), configurable repository root, and a CI lane
(`cargo check -p native-gui-mcp`, unit tests, stdio smoke). Decision recorded: `rmcp` + `schemars`
(recommended) versus hand-rolled JSON-RPC (prototype precedent).
**Acceptance.** `cargo run -p native-gui-mcp` serves a scripted session; default-feature workspace build
and every existing lane unaffected.
**Kill criterion.** If workspace introduction destabilizes existing build/CI lanes or the SDK
cannot pin reproducibly, fall back to option A behind a non-default feature.

### MCP-002 — Backlog coordination tools and table repair

**Outcome.** `backlog_query/claim/update/append/validate` with locking, ID allocation, schema
validation (no raw pipes, exact column count), and a one-pass repair of the 28 corrupted rows.
Document the markdown-as-source-of-truth decision. Validate with a concurrency simulation.
**Acceptance.** N parallel claim attempts produce exactly one winner per row; validator reports
zero malformed rows after repair and fails CI when a new one appears; the current 163/5 counts
round-trip.
**Kill criterion.** If markdown writes cannot be made reliably atomic in-tree (locking
limitations on all supported platforms), switch to the JSON-index + generated-markdown model.

### MCP-003 — Verification routing and execution tools

**Outcome.** `verification_plan(changed_paths)`, `run_lane` (allowlisted), `gallery_verify`,
`example_run` with the exec safety class. Encode the `test-matrix` skill's lane rules as data and
keep the skill as prose pointing at the tool.
**Acceptance.** One call returns the applicable lanes for a sample change set (backend file, doc
file, example file) and runs the Mock lane end-to-end in CI; outputs are compact and structured.
**Kill criterion.** If exec tools cannot be made safe/portable enough for routine use, ship
`verification_plan` (pure) alone and let agents run the commands themselves.

### MCP-004 — Authoring and scaffolding tools

**Outcome.** `widget_props`, `ui_snippet`, `design_validate`, `design_to_rust`,
`new_example_pair`; consume the DX-002…DX-009 APIs and the design schema. Decide where the design
model lives (library versus `apps/native-gui-examples/examples/common/wysiwyg_editor/`) before codegen depends on it.
**Acceptance.** A design file round-trips validation; a generated snippet compiles unmodified in
an example; `new_example_pair` output passes `example_parity` and the runner-checklist validation.
**Kill criterion.** If codegen cannot keep up with DX API churn, restrict to `design_validate` +
`widget_props` (pure, low-maintenance) and defer generation.

### MCP-005 — Portable integration, CI smoke, and adopter packaging

**Outcome.** Fix `.vscode/mcp.json` host portability; add AGENTS.md and skill cross-references;
headless CI smoke for the server; security/consent documentation; publish the adopter-tier guide
("use Native GUI from your agent") and decide distribution.
**Acceptance.** A fresh clone can start the server per platform docs; CI drives a scripted
session; the adopter guide's example session works against a released build.

## 8. Success metrics for the program

1. **Zero lost-update/duplicate-ID incidents** in the backlog per quarter (baseline: repeated
   collisions and deliberate renumbering rows B-030/B-178/B-186; anchor drift observed twice
   during B-246 alone).
2. **Malformed backlog rows = 0** and enforced by the validator (baseline: 28).
3. **One-call verification planning**: agents stop re-deriving lanes; lane results arrive as
   structured JSON (baseline: manual skill reading + raw logs).
4. **Example parity is queryable**: the 11 gui-only / 3 mock-only gaps are visible without
   scripts, and new pairs are complete on first commit (0 missed runner/doc entries).
5. **Authoring round-trip**: design JSON → compilable snippet without hand-editing (gated on
   MCP-004 and the DX APIs).

## 9. Non-goals

- **Not a replacement for `rust-analyzer-mcp`.** Symbol-level intelligence stays there; this
  server covers project knowledge, coordination, verification, and authoring.
- **Not a context dump.** Tools return compact, purpose-built answers, never whole files or the
  entire backlog.
- **No autonomous mutation.** Mutate tools are lock-guarded, validated, and logged; nothing
  edits the repo on the agent's behalf without an explicit call.
- **No second build system.** Exec tools wrap the existing cargo lanes and scripts.
- **No hosted service.** Local stdio servers first; HTTP/hosted packaging is a separate decision
  with its own security review.

## 10. Open questions

1. **SDK vs hand-rolled.** `rmcp` brings schema generation and transports but pins the protocol
   revision and adds dependencies; the prototype shows the hand-rolled core is small. Decide in
   MCP-001 with a reproducibility check.
2. **Backlog storage.** Markdown-as-source with serialized writes, or JSON index with generated
   markdown? Affects diffs, review flow, and MCP-002's complexity.
3. **Exec tool trust.** Which lanes may run unattended on a developer machine, and what is the
   consent model for tools that write screenshots or take minutes?
4. **Adopter distribution.** Cargo install, releases, or vendored in `tools/`? Depends on MCP-004
   proving value.
5. **Protocol revision pinning.** The prototype pins `2025-06-18`; the server should negotiate
   through the SDK and document the supported range.

## Appendix A — prototype commands

```powershell
cargo test --example mcp_stdio_prototype                       # 8 protocol tests
cargo run --quiet --example mcp_stdio_prototype -- --tool widget_catalog
cargo run --quiet --example mcp_stdio_prototype -- --tool example_parity
# stdio handshake (PowerShell-friendly; argv JSON quoting is shell-dependent):
'{"jsonrpc":"2.0","id":1,"method":"initialize"}' | cargo run --quiet --example mcp_stdio_prototype
```

## Appendix B — protocol exchange (abridged)

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}
{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"native-gui-mcp-prototype","version":"0.1.1"}}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"backlog_query","arguments":{"status":"open","limit":3}}}
{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"{...rows...}"}],"isError":false}}
```
