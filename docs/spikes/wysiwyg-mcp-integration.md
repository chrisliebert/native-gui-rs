# WYSIWYG Builder MCP Integration Research (MCP-007)

Status: research complete — proposals filed as MCP-008/MCP-009 in `docs/backlog.md`
(B-486/B-487); the prerequisite model move is B-484 (MCP-006).
Date: 2026-09-19 · Backlog: **B-485** · Related: [WYSIWYG Editor Design](../wysiwyg-editor-design.md)
(GH-035/M16), [WYSIWYG Builder Five-Year Plan](../wysiwyg-builder-five-year-plan.md) (PLAN-001),
[MCP Guide](../mcp.md) (the `ngrs-mcp` server), [MCP Development Acceleration](mcp-development-acceleration.md)
(DX-010), [WYSIWYG Coverage Ledger](../wysiwyg-coverage.md), [Claim Evidence Ledger](../claim-evidence-ledger.md) (RBE-004).

## 1. Executive summary

**Question.** Should the WYSIWYG visual designer have "MCP capabilities", and where would
that add value rather than scope creep?

**Current state.** The builder is a working local application with an unusually clean
agent-facing substrate. The backend-agnostic core in `examples/common/wysiwyg_editor/`
holds a pure design model (`DesignDocument`), a reversible command model
(`EditorCommand` with exactly mirrored `apply`/`invert`), a versioned JSON format with
path-addressed validation errors (`nodes[3].props.range`), a preview lowering to an
ordered `PreviewOp` list shared by the native preview and the Mock assertions, and a
drift-tested coverage ledger over 30 widget kinds. The core carries 49 unit tests and is
exercised by a 16-step scripted walkthrough in `examples/mock_wysiwyg_editor.rs` — all
without a display.

On the tooling side, the repository already runs an MCP campaign: `ngrs-mcp` (`tools/mcp/`)
serves widget knowledge, backlog coordination, verification lanes, and authoring tools
(`widget_props`, `ui_snippet`, …), with a hand-rolled stdio core, a documented safety
model, and a 59-check stdio smoke (`docs/mcp.md`, MCP-001…005). MCP-004 (B-284) deferred
`design_validate`/`design_to_rust` precisely to avoid a second source of truth, and the
design-model move plus those tools are filed as B-484 (MCP-006, open).

What the builder's own strategy documents do **not** have is any agent story: neither the
design doc (r5) nor the five-year plan mentions MCP, agents, or LLM tooling. This spike
fills that gap.

**Findings.** MCP fits the builder because the builder was accidentally designed as an
MCP-grade substrate (section 2). Four value tiers exist, ordered by leverage per unit of
cost:

- **V1 — Agent-to-builder handoff (file tier):** agents compose, validate, audit, and
  convert `.ngrs-design.json`; humans open the same file in the editor to refine it. This
  is B-484's scope plus B-486's audits, and it makes the editor the human endpoint of an
  agent workflow instead of a competitor to code.
- **V2 — Builder-aware maintenance (audits and coverage gaps):** deterministic checks
  over design files (overlap, snap drift, contrast, accessibility names, budgets) and a
  coverage-gap query make the five-year plan's one-quarter ingestion SLA and quality
  program machine-checkable.
- **V3 — Live sessions (pair-designing):** the running editor exposes its session so agent
  edits land in the same document, undo history, and preview the human sees. This is the
  differentiator, and it is cheap now: the shell already runs a 16 ms poll loop draining a
  `pending` action queue, and the library ships a sendable `UiProxy` task channel.
- **V4 — Adopter packaging:** the design toolset works for any adopter's agent because
  validation and conversion need the schema, not the repository.
- **V5 — Positioning:** "the only native toolkit whose visual builder is agent-addressable
  because its edit model is deterministic" is a defensible, evidence-backed claim.

**Recommendation.** Yes — but as a thin, gated extension of the existing MCP campaign, not
a product: run it strictly after (and as a consumer of) B-484's model move; keep code
generation behind the five-year plan's Bet 4 gate; prototype the live session
research-first (B-487) before committing to GUI attachment; and do **not** build an AI pane
inside the editor (the editor-as-MCP-client shape) — the agent lives in the host, and the
editor stays a deterministic native app (section 4, option E).

**Falsification.** This research is wrong if, after Phase 1 lands, agents demonstrably
cannot produce better designs through these tools than through existing code-level tools
(`ui_snippet` + `widget_props` + `cargo check`), or if audit rules find nothing that the
editor's own quality lanes would not have caught. Phase 2's kill criterion encodes this.

## 2. Why the builder is an unusual MCP substrate

Most GUI design tools expose a lossy markup-and-pixels surface; agent integrations end up
driving a UI through screenshots and synthetic clicks. This editor is the opposite:

| Property | Evidence | Why it matters to an agent |
|---|---|---|
| Edits are pure functions | `EditorCommand::apply`/`invert` mirror exactly (`commands.rs`); command history is 200 entries with gesture coalescing | Tool calls are deterministic, replayable, unit-testable; an agent can dry-run, diff, and invert any batch without a display |
| Headless by construction | 49 core unit tests plus the 16-step walkthrough in `mock_wysiwyg_editor.rs`; the preview op list is asserted on `Ui<MockBackend>` | Every MCP tool call has a Mock-side oracle; CI can prove tools without screenshots |
| The document is a checked contract | Versioned schema, forward migrations, path-addressed errors like `nodes[3].props.range` (`json.rs`, design §4.6) | Agents get typed failures, not silent corruption; schema knowledge is machine-readable |
| One model, many projections | Scene, preview, JSON, and the coverage ledger are all projections of `DesignDocument` (design §2 principle 3) | An MCP surface is one more projection, not a second truth; B-284's deferral decision demanded exactly this |
| Cross-thread machinery exists | `UiProxy` + typed `TaskCommand` channel: bounded (256), FIFO, closed-on-drop, rejected-on-removed-widget (`async_ui.rs`, ASYNC-001) | A live session's listener thread can post into the UI thread with existing primitives |
| The shell already polls | `gui_wysiwyg_editor` runs a 16 ms loop and drains a `pending` action queue each tick | A session inbox drained in that loop needs no new wake primitive |
| Coverage is already tracked | `docs/wysiwyg-coverage.md` — 30 kinds, drift-tested by `coverage.rs` | Coverage gaps are a query away; the ingestion SLA can be agent-audited |

The repository-level MCP conventions also transfer directly: tool classes (read / allowlisted
exec / lock-guarded mutate), annotations, repository confinement, and "never open interactive
windows" (`docs/mcp.md`). Section 4 shows how each proposed tier stays inside them.

## 3. Value analysis

### V1 — Agent-to-builder handoff (file tier)

**Today:** an agent can produce widget-level code (`ui_snippet`, `widget_props`) but cannot
touch the visual artifact; the editor cannot be reached by an agent at all. **Added:**
`design_validate`, `design_scaffold`, `design_audit` (B-484 + B-486) let an agent create a
valid `.ngrs-design.json`, check it, and hand it to a human who opens it in the editor —
the same file, the same model, no translation. Conversion (`design_to_rust`) closes the
loop back to code.

**Value:** this is the highest-leverage tier because it is mostly unblocked (B-484 is
filed), cheap (pure functions over an existing parser), and it positions the builder as
the *human-refinement endpoint* of agent workflows rather than a parallel universe. It
also strengthens the adoption funnel: "your agent drafts, you polish, the library
compiles" is a story webview-based stacks tell poorly and this stack can tell honestly.

**Caveats:** `design_to_rust` is code generation — the five-year plan's Bet 4 owns that
capability and its gates; MCP must be a delivery channel, never a waiver (section 7).
Until then, `design_validate` alone is pure hygiene with no product commitment.

### V2 — Builder-aware maintenance and audits

**Today:** the coverage ledger is regenerated by hand
(`cargo run --example mock_wysiwyg_editor -- --coverage`) and drift is caught by a Mock
test; design quality (alignment, overlap, contrast, accessible names) is judged by eye on
screenshots — historically the weakest lane (B-252/B-354 regressions, B-411 remediation).
**Added:** a coverage-gap query and a deterministic audit rule set over design files
(B-486), each rule returning findings with JSON paths.

**Value:** the five-year plan's promises ("one-quarter ingestion SLA", "quality is a
release gate") stop being prose and become checkable: an agent can diff the palette
against the library's kinds, audit every committed design fixture in CI, and file
evidence-backed findings. Audit rules also seed the editor's own future lint surface —
MCP is simply the cheaper way to define and validate the rules first.

**Caveats:** audits must be deterministic and conservative (no false positives on golden
designs, seeded defects must all be found); design taste beyond the rule set remains
human — the tools must never "fix" silently.

### V3 — Live sessions (pair-designing)

**Today:** the document is a file; concurrent human+agent editing is merge-noisy.
**Added (B-487 design, then prototype):** a session façade over the editor core —
document + history + selection + preview — whose first client stays the existing shell and
whose second client is a local agent bridge. Two rungs:

1. **Headless session** (mock backend): an agent drives a full design session with no
   window; everything is CI-able and the exec safety model is untouched.
2. **Attached GUI session:** the human starts `gui_wysiwyg_editor` with an explicit
   opt-in flag; the editor opens a loopback control channel (127.0.0.1 + token, never a
   network bind); `ngrs-mcp` bridges MCP tool calls to it. Agent edits appear live in the
   same document, undo history, and preview — one history entry per agent batch, visibly
   labeled.

**Value:** this is the differentiator and the best dogfood — it exercises the event loop,
background tasks, and the command model from a second direction. It also demos the
library's async capability (ASYNC-001) doing real work.

**Caveats:** the novel risk is *semantics*, not protocol: staleness (commands against a
changed document must be rejected, never silently rebased), interleaving with human
gestures (queue between gestures, never mid-drag), undo grouping, and privacy (designs
contain user text). All of that is design work, which is why B-487 is research-first and
carries a kill criterion against the file tier's demonstrated value.

### V4 — Adopter packaging

**Today:** `ngrs-mcp`'s widget tools work against any checkout, but design tools do not
exist yet. **Added:** once the model lives in the library (B-484), validation, auditing,
and conversion are repository-independent — an adopter's agent can work with design files
with no native-gui-rs checkout beyond the crate itself.

**Value:** converts the builder from a repo demo into an adopter-facing workflow, riding
MCP-005's distribution decision (`cargo install` now, crates.io deferred) and the Bet 4
disconfirming check that governs whether code export (hence `design_to_rust` as a product
surface) proceeds at all.

**Caveats:** this is where marketing claims appear; every capability statement needs a
`docs/claim-evidence-ledger.md` row and README wording review per `AGENTS.md`.

### V5 — Positioning and evidence

The honest positioning is narrow and strong: *deterministic, testable, native designs that
agents and humans co-edit*. It should appear only where evidence exists: README example
table (after Phase 1), `docs/mcp.md` (tool rows), blog/business material (only after
Phase 2 evidence), and the book (`book/`) where the builder chapters are updated — all
gated by the ledger discipline, mirroring how the XFCE4 lane and MCP pass were documented.

### What this does NOT buy (anti-value)

- **No editor polish.** MCP cannot fix capture defects, missing inspector fields, or the
  PropertyGrid migration; those remain the plan's Bets 1–3, and they stay first.
- **No codegen shortcut.** `design_to_rust` is Bet 4 scope in a different wrapper.
- **No editor-side AI.** An in-editor assistant pane (MCP client) adds async, network,
  model-config, and privacy surfaces to a flagship example for a demo effect; rejected in
  section 4, option E.
- **No hosted service.** Everything stays local, per `docs/mcp.md`'s non-goals.
- **No autonomous mutation.** Tools only ever change the document the human is editing,
  visibly, undoably — never files on disk unless the human invokes a write path.

## 4. Architecture options

| Option | Shape | Pros | Cons | Verdict |
|---|---|---|---|---|
| A. File-tier tools in `ngrs-mcp` | Design tools operating on `.ngrs-design.json` through the library-owned schema (B-484, B-486) | Pure, deterministic, no UI, no transport; matches existing tool classes and CI patterns; resolves B-284's second-source-of-truth objection | Needs the model move (B-484) first; codegen half gated by Bet 4 | **Recommended, Phase 1** |
| B. Headless live session | A mock-backend session driven by an agent over the session API; no windows (may be spawned by an exec lane like other `mock_*` runs) | Full interactive semantics (history, coalescing, preview op lists) with CI-able determinism; no new transport/security surface | Value must be measured against A (risk: file tools suffice) | **Recommended prototype, Phase 2** |
| C. Attached GUI session | Human-launched editor + loopback control channel (127.0.0.1, token) + `ngrs-mcp` bridge | Pair-designing; live preview; exercises async/event loop; strongest demo | Human-started by definition (exec tools must never open windows); needs staleness/undo/concurrency design and a security review | **Phase 3, after B and a security design** |
| D. Editor speaks MCP itself (editor as server) | The GUI app implements MCP over stdio/socket | No bridge; direct | Second host-facing surface to configure and version; protocol maintenance inside an example; contradicts "one front door" | Rejected |
| E. Editor as MCP client (in-editor AI pane) | Editor connects to model/tool servers; sampling UI | "AI in the app" demo | Async/network/model-config/privacy surface in a flagship example; duplicates what the agent host does; no repo-culture precedent | Rejected for v1; revisit only on adopter demand |

Recommended combination: **A → B → C**, all through `ngrs-mcp` as the single host-facing
front door. The editor itself grows only a small, private session control surface (its own
command JSON dialect), never an MCP implementation.

```mermaid
flowchart LR
    H[Agent host] -->|MCP stdio| M[ngrs-mcp]
    M -->|file tier: validate, audit, scaffold, convert| F[.ngrs-design.json]
    M -->|session bridge: commands, queries| S[Editor session façade]
    S --> E[gui_wysiwyg_editor - human-started]
    S --> K[mock session - headless]
    F --> E
    E -->|same document, same undo history| U[Human]
```

### 4.1 What the live session already has

- `EditorCommand` as the wire vocabulary (apply/invert, coalescing, 200-entry history) —
  no new command protocol needs inventing, only a JSON dialect of the existing enum.
- The shell's 16 ms poll loop with a `pending` drain (`gui_wysiwyg_editor.rs`) — an inbox
  needs no wake primitive; latency is bounded by the frame tick.
- `UiProxy` for any UI-thread work a session command triggers (scene rebuild, preview
  refresh), with bounded queue semantics already documented.
- `PreviewOp` lowering — the preview side of a session command is an existing op list.
- The mock walkthrough — the template for a scripted two-client session test.

### 4.2 What it needs (design work for B-487)

- A session façade (`Session` type) owning document + history + selection, so the GUI
  shell, the mock runner, and the agent bridge are all clients of one API.
- Staleness: every command carries a document version/hash; mismatches are typed
  rejections, never silent rebases.
- Undo grouping: one agent batch becomes one labeled history entry (interacts with the
  existing coalescing rules).
- Interleaving: document commands queue between human gestures; never applied mid-drag.
- Transport for the attached rung: loopback TCP with a per-session token (works on Linux,
  Windows, and macOS with `std` alone), opt-in launch flag, logs alongside the existing
  `target/mcp-exec/` convention.
- Privacy: designs may embed user text; no whole-document dumps in logs, no network
  egress, session dies with the app.

### 4.3 Constraints inherited from the existing safety model

- Exec tools never open interactive windows (`docs/mcp.md`) — hence the GUI rung is
  human-started; the headless rung is the only server-spawnable form.
- Mutations are visible and undoable in the editor the human is using; tools never write
  design files unless the user invokes a write path.
- One front door: hosts configure `ngrs-mcp` only.

## 5. Tool sketch

File tier (Phase 1 — B-484 + B-486):

| Tool | Class | Answers | Notes |
|---|---|---|---|
| `design_validate` | read | Schema + structural validation with path-addressed errors | B-484; the MCP-004 acceptance item restored against a single source of truth |
| `design_scaffold` | read | A valid empty/parameterized document as JSON text | Writes nothing; agents compose from a valid seed |
| `design_audit` | read | Deterministic findings for a rule set (overlap, out-of-bounds, snap drift, minimum sizes, duplicate sibling z, contrast, missing accessible names, node budget) | New (B-486); rules table grows with the quality program |
| `builder_coverage` | read | Palette/scene/inspector/preview support per kind; gaps vs `abstractable_widget_types()` | Reads the drift-tested ledger/table (source decision in B-486) |
| `design_to_rust` | read | App skeleton (`Ui`/`ui!`) from a design file | Gated: Bet 4 owns codegen; ship only when the plan's gate allows |

Session tier (Phase 2/3 — B-487; names provisional):

| Tool | Class | Answers |
|---|---|---|
| `editor_session_info` | read | Attached/headless, document name, dirty state, selection, history depth |
| `editor_document_get` | read | Current document (or subtree) as JSON |
| `editor_apply_commands` | mutate | Atomic batch of `EditorCommand`s; returns diff, validation, new version |
| `editor_preview_refresh` | exec | Re-lowers and applies the preview op list (mock or live) |
| `editor_watch` (notifications) | read | Document-changed events so an agent can react to human edits |

Optional (cheap reuse): a design-review **prompt** over the existing prompt surface, and
design files exposed through the existing `ngrs://repo/{path}` resource template.

Safety model (unchanged, inherited): read tools are side-effect free; the session mutate
tool is confined to the live session (never disk), lock-free but serialized on the UI
thread, version-checked, and logged; exec stays allowlisted.

## 6. Evidence requirements and success metrics

Every tool follows the existing MCP evidence pattern: unit + fixture tests in `tools/mcp`,
extension of `scripts/mcp_stdio_smoke.py`, a `docs/mcp.md` catalog row, and a CHANGELOG
entry. Design-specific evidence:

- Golden-valid and seeded-defect design fixtures; the audit must find exactly the seeded
  set and nothing on the golden set.
- `design_to_rust` output must compile unmodified in an example (MCP-004's own acceptance
  wording) before it is advertised.
- The session prototype needs a scripted two-client Mock scenario: determinism, staleness
  rejection, one-entry undo grouping, and clean shutdown.
- Any public capability claim (README, blog, book) gets a `docs/claim-evidence-ledger.md`
  row; the ledger's "supported requires runtime evidence" rule applies unchanged.

Success metrics for the program:

1. A design file round-trips validate → edit → audit → convert without hand-editing
   (Phase 1 exit).
2. The coverage-gap query agrees with the drift test on every kind (no divergence).
3. At least one real builder defect is found by an agent-run audit that the manual lanes
   missed (first demonstrated value; else Phase 2 kill triggers).
4. The session prototype shows a measurable workflow win over the file tier in a scripted
   comparison (else Phase 2 kill triggers; attached GUI work does not start).
5. Zero new malformed backlog rows, zero claims without ledger rows (program hygiene).

## 7. Phased plan, gates, and kill criteria

- **Phase 0 — model move (B-484, MCP-006, open).** Move the design model into the library
  (`native_gui_rs::design`), keep both editor examples passing via the re-export shim, add
  `design_validate`/`design_to_rust` against the single source of truth. Everything below
  is blocked on this; no tool may grow its own schema parser.
- **Phase 1 — file tier complete (B-486, MCP-008, filed).** `design_scaffold`,
  `design_audit` with fixtures, coverage-gap query, smoke + docs. **Gate:** the Bet 4
  gate for `design_to_rust` — implementation of the codegen half waits until the quality
  baseline holds (plan Bet 4: "code generation, templates, and components gated in only
  after the quality baseline holds"); validation/auditing are unaffected. **Kill:** if the
  audit rule set cannot beat the existing screenshot review for finding real defects,
  drop audits and keep `design_validate`.
- **Phase 2 — headless session (B-487, MCP-009, filed; research-first).** Session
  semantics design + mock prototype, measured against Phase 1. **Kill:** no demonstrated
  workflow benefit over file tools within one quarter → stop; attached GUI work never
  starts.
- **Phase 3 — attached GUI session (not yet filed; needs Phase 2 evidence + a security
  design).** Loopback bridge, live editing, notifications. Must not begin before the
  builder's quality baseline is green (plan Bet 3) — a flagship demo path shipping on top
  of open capture/accessibility debt inverts the plan's priorities.
- **Phase 4 — adopter packaging (not yet filed).** Rides MCP-005's distribution decision
  and Bet 4's disconfirming check; adds the adopter-guide section and ledger rows.
- **Global kill:** if maintaining the design toolset (tests, smoke, docs) exceeds ~10% of
  builder maintenance across two consecutive quarters, cut to `design_validate` +
  `design_audit` and record the reduction in the coverage ledger style this repo already
  uses for explicit non-adoption.

## 8. Risks and mitigations

| # | Risk | Mitigation |
|---|---|---|
| 1 | Scope creep against Bets 1–3 (M16 quality, PropertyGrid migration) | Phases gate behind B-484 and the quality baseline; global kill above; MCP work is a separate workstream and is not counted inside the plan's engineer-years |
| 2 | Second source of truth for the schema | Never ship a design tool before the B-484 move; the spike's Phase 0 is blocking |
| 3 | MCP as a back door around the Bet 4 codegen gate | Explicitly restate the Bet 4 gate in Phase 1; `design_to_rust` ships only when the gate allows, whatever the transport |
| 4 | Live-session security (loopback, tokens, user text) | Opt-in launch flag, 127.0.0.1-only bind, per-session token, no whole-document logging, session dies with the app; security design required before Phase 3 |
| 5 | Protocol/transport churn (hand-rolled stdio core, MSRV 1.81) | File tier needs no new transport; loopback TCP is `std`-only; no SSE/HTTP; pinned revisions stay the norm |
| 6 | Undo/history semantics for agent edits | One batch = one grouped, labeled history entry; document interplay with gesture coalescing in B-487 before code |
| 7 | Human+agent concurrency | Single-writer rule (UI thread), version-checked commands, typed staleness rejection, no silent rebases, no mid-gesture application |
| 8 | Ugly or overreaching generated designs | Audits + validation surface findings; tools never auto-fix; the human keeps final say |
| 9 | Maintenance burden of a new tool family | Bounded tool count (5 file-tier + 5 session-tier descriptors), reuse of smoke/fixture patterns, global kill |
| 10 | Marketing overstretch | Claim-evidence ledger rows + README wording review per `AGENTS.md` before any public claim |
| 11 | Design content privacy | Treat designs as user data; logging discipline mirrors `docs/mcp.md`; no network egress ever |
| 12 | Divergence from the plan's governance | This spike is registered and cross-linked; the plan's gates and kill criteria remain authoritative over this program |

## 9. Open questions

- **Where exactly does the design model move?** B-484's owner decides; criteria: library
  module (recommended — `serde`/`serde_json` are already core dependencies and the
  examples-compile-with-default-features rule forbids feature-gating what the editor
  needs) versus a workspace sub-crate.
- **Does the coverage table move with the model, or does the tool read the drift-tested
  ledger?** Decide in B-486; the tool must agree with the drift test either way.
- **Is `.ngrs-design.json` a documented public format?** Recommended: yes, with a written
  compatibility policy (version + sequential migrations, as the editor already enforces);
  V4 and tool stability depend on it. Needs a `docs/` decision record when Phase 1 lands.
- **Session transport: MCP over loopback, or a private dialect bridged by `ngrs-mcp`?**
  Recommended: private dialect + bridge (one front door, protocol versioning stays in one
  place).
- **Headless session surface:** mock backend only, by definition; confirm no native
  backend can host headless preview without a display.
- **Audits in the editor UI too?** Recommended: yes eventually — but after the rules are
  proven through MCP, and as builder-side rows with their own evidence.
- **Tool surface vs schema versioning:** tool capabilities should follow the design
  schema version (refuse newer versions exactly as the editor refuses to open them).

## 10. Non-goals

- Not a hosted service; not a second build system; not a replacement for
  `rust-analyzer-mcp`.
- No in-editor AI pane, no network egress, no autonomous disk writes, no windows spawned
  by tools.
- No silent "fixes" of designs, no schema forks, no codegen before the plan's gate.
- No new library widgets or backend behavior driven by this program; if a session needs a
  library capability (for example a generic wake post), that is a doc-first library row
  with Mock + GTK + Win32 parity, not an example workaround.

## 11. Recommendation and next actions

Proceed, in this order: **B-484** (model move + `design_validate`, gates everything) →
**B-486** (audits, scaffold, coverage gap; the cheap, provable half) → **B-487** (session
semantics + headless prototype; kill unless it clearly beats the file tier) → attached GUI
session and adopter packaging only once Phases 1–2 have evidence and the Bet 3/Bet 4 gates
allow. Keep `ngrs-mcp` the single front door; keep the editor deterministic, native, and
fully usable with every agent switched off.

Value, stated plainly: the builder gains an agent-facing API that costs a thin layer over
code that already exists, the MCP campaign gains its first *product-shaped* adopter, and
the project gains an honest differentiator — designs that agents can author and audit
deterministically, and humans can refine natively.
