# Chapter 28 — Advanced Controls: The Frontier

Property grids, code editors, embedded web content — the "everything apps" of the
desktop world. These are the features every mature toolkit has and every young one
lacks, and this project is building them deliberately: feature-gated, capability-
reported, Mock-first, and refused by name where a lane cannot host them. This chapter
covers the program's architecture, its current state, and what "supported" means when
a family is optional.

**In this chapter:**

- The three families: PropertyGrid, StyledText, WebView — and the five-year plan.
- The advanced-controls architecture: extension traits, typed facades, independent
  features.
- Runtime capability records: `EngineInfo`, `AdvancedHostCapabilities`.
- `OperationId`, `DecisionToken`, and the default-deny policy model.
- The landed pieces: property model, its mutation/validation contract, and the
  Mock+Win32 hosting spike.
- Reading the honesty labels: gated features, engine versions, kill criteria.

## The three families

`docs/advanced-controls-five-year-plan.md` sequences a 2026–2031 program around three
portable equivalents:

| Family | Equivalent of | Manifest scope | Status |
|---|---|---|---|
| PropertyGrid | wxPropertyGrid | P1–P10: typed model, editors, columns, filtering, virtualization, accessibility | Model + mutation/validation contract landed (`src/properties.rs`, PG-001/PG-002); hosting proven Mock + Win32 |
| StyledText | wxStyledTextCtrl / Scintilla | S1–S18: documents, ranges, lexing, folding, diagnostics, completion, IME, large files | Substrate spike planned (provider/packaging, `ST-001`) |
| WebView | wxWebView | W1–W12: system-engine hosting (WebView2/WebKitGTK/WKWebView), async lifecycle, policies, messaging | Placeholder; explicitly *embedded content*, not an app shell |

The plan's framing is worth quoting for its discipline: capabilities are "portable
only when the same scenario passes on Mock, GTK, Win32, and Cocoa," unsupported
optional behavior must return `GuiError::UnsupportedCapability` — "never silently
succeed" — and each family has explicit **kill criteria** (for example, StyledText's
provider spike fails out to "publish an external adapter" if reproducible builds or
credible IME/accessibility paths fail). A roadmap with exit conditions is a strategy;
one without is a wish list.

## The architecture: features, extensions, facades

The program's RFC (`docs/spikes/advanced-control-architecture-rfc.md`) makes three
load-bearing choices:

**1. Independent Cargo features.** `property-grid`, `styled-text`, and `webview`
gate their families separately, with `advanced-controls` as the aggregate. The base
`Backend` trait stays stable — the RFC's stated goal — except for the minimum
hosting hook.

**2. One hosting hook on the base trait, everything else in extension traits.**

```rust
fn host_advanced_control(&mut self, host: WidgetId, family: AdvancedFamily)
    -> GuiResult<AdvancedHostCapabilities>
{
    Err(GuiError::UnsupportedCapability("advanced_control".to_owned()))   // default
}
```

The default refuses — a lane never silently pretends to host a family. A lane that
supports one enables its feature and overrides the hook; the record it returns
carries what really exists (see capabilities below).

**3. Typed facades at the `Ui` level.** Applications talk to typed interfaces
(`PropertyGridBackend` re-exported under the feature) rather than raw trait objects;
the facade validates widget kinds, allocates operation ids, and forwards. Non-portable
native extension traits are *explicitly permitted to differ* between lanes — the RFC
names them as non-portable so the portable surface can stay small and honest.

## Capability records: the truth channel

Two record families make "supported" precise:

- **`AdvancedHostCapabilities`** — returned from a successful host call: what the
  family can do *on this lane, right now*, including **`EngineInfo`** (engine and
  version reporting — the Scintilla/WebView engine identity will matter enormously to
  adopters, and the model exists before the engines do).
- **Family-specific capability types** (for the landed property grid:
  `PropertyGridCapabilities`) — typed flags for the family's optional behaviors.

The design pattern from Part II generalizes here: **queries answer honestly,
setters refuse loudly, and versions travel in the record.** When an adopter asks
"can I ship a code editor on this lane, and what engine will run it?", the answer is
a struct, not a promise.

## Async semantics: `OperationId`, `DecisionToken`

Advanced families bring two interaction shapes the base widgets never needed:

**Correlated async operations.** Hosting, navigation, and script evaluation complete
later. `OperationId` (allocated by the facade, tracked in `Ui.pending_operations`)
lets completions correlate to requests — the same mechanism as dialog tokens
(Chapter 11) and task ids (Chapter 15), lifted into the advanced layer for the same
reason: **answer comes later** must never mean "guess which request it belongs to."

**Policy decisions with a safe default.** Web content and host commands raise policy
questions (may this navigation happen? may this script run?). `DecisionToken` and
`DecisionOutcome` model a **default-deny** flow: a policy hook may answer; if nothing
answers in time, the decision defaults to denial — the safe outcome. `DecisionCounters`
track outcomes for diagnostics. The security posture is in the architecture, not
bolted onto the API later.

**Batching.** Bulk property updates coalesce (`BatchScope`, `BatchReport`) so a
10,000-property grid does not emit 10,000 round trips — the performance envelope is
part of the contract, not an optimization pass.

## What has actually landed

The honesty ledger at the tracked version:

- **Property model (`src/properties.rs`, PG-001/P1–P2).** Stable never-reused
  `PropertyId`s; `PropertyValue` kinds (Text, Bool, Int, Uint, Float, Enum, Flags,
  Color, Date, Path, Aggregate); `PropertyEditor` compatibility rejection (an
  incompatible editor is refused, and a failed set leaves the stored value
  untouched); nested children, category nodes, expansion state, and
  categorized/category-free projections (`PropertyRow`); serde round trips; invariant
  tests including stable ids across expansion/projection changes. This is the
  substrate the PropertyGrid UI will render — **table-stakes model work, done
  first.**
- **Mutation, validation, and event contract (`PG-002/P4–P5, B-073`).** The model
  also owns the interaction surface a grid needs: `insert_property`/`clear` (ids are
  retired, never reused), per-node `enabled`/`hidden`/`read_only` state, a `modified`
  dirty marker, an application-facing validation message, one validated `selected`
  id, `activate`, and `ensure_visible` (ancestors expand root-most first; a hidden
  node — or a node under a hidden ancestor — is the typed `Hidden` error). Edits take
  one of two documented paths: the programmatic `set_value` (one `Changed` per real
  change, silent and non-dirtying for a no-op, blocked only by read-only) and the
  **two-phase user edit**: `request_change` stages a `PendingChange` and emits
  `Changing`; exactly one decision follows — `commit_change` applies and emits
  `Changed`, while `deny_change`, `timeout_change`, `resolve_change`, supersede, or
  withdrawal emit `ChangeDenied` with a reason (`Vetoed`, `TimedOut`,
  `DefaultDenied`, `Superseded`, `Withdrawn`). That vocabulary is deliberately the
  same default-deny shape as `DecisionToken`: an unanswered or stale `ChangeToken`
  can never allow the change, and a denied proposal never touches the stored value.
  Every transition lands in an ordered `PropertyEvent` log (`events`/
  `drain_events`) whose ordering rules are frozen — `Changing` before `Changed`,
  rejected operations silent, dependent resolutions before structural
  `Removed`/`Cleared` events — and 18 tests named `pg_p4_*`/`pg_p5_*` pin the
  matrix, because event order *is* the contract renderers build on.
- **Hosting spike (`B-359`).** The RFC's pattern proven in Mock and on Win32:
  hosting hook, capability record, `OperationId` correlation, default-deny decisions,
  batch coalescing. The one outstanding proof named in the backlog is **real GTK
  hosting** — the GTK lane currently carries the typed pending default, and the
  parent row (`B-069`) closes when the Linux lane catches up. That sentence is the
  honesty system at its best: the gap is a tracked, named row.
- **Method semantics (`PG-003`+).** Native editors and their commit/cancel focus
  behavior, selection/columns/filtering, extensibility, virtualization — designed and
  sequenced in the backlog rows (`B-074`…`B-076` for PropertyGrid alone). The
  P4/P5 model contract they build on landed as `PG-002`.

## Reading the labels

When the book or docs describe an advanced family, three labels carry all the
precision:

1. **Gated**: behind an independent feature; a default build carries none of it
   (the base dependency set stays `serde`, `serde_json`, `taffy`).
2. **Lane matrix**: which lanes have passed the family's manifest scenarios — Mock
   and Win32 for the hosting spike today; GTK pending; Cocoa per its own lane.
3. **Engine identity**: `EngineInfo` — null until an engine exists, and reported per
   lane once it does (system WebViews differ per OS *by design*; the plan calls this
   out and makes it observable rather than surprising).

## Summary

- The advanced program targets portable equivalents of PropertyGrid, StyledText, and
  WebView, with manifests, quarterly gates, and kill criteria (`B-067`…`B-090`).
- Architecture: independent features, one hosting hook on the base trait
  (refusal-by-default), typed facades, explicitly non-portable native extensions.
- Capability records (`AdvancedHostCapabilities`, `EngineInfo`, family capability
  types) make "supported" a struct, not a slogan; async operations correlate by
  `OperationId`; policy is default-deny via `DecisionToken`.
- Landed: the typed property model and its mutation/validation/event contract, and
  a hosting spike proven in Mock and Win32; GTK hosting is the named outstanding
  proof.
- Gated/lane/engine labels carry all the precision you need to read any claim in
  this space.

## Try it

1. Run `cargo test --features property-grid` mentally against the base suite: which
   tests compile only with the feature? Find the gated re-exports in `src/lib.rs`
   and trace one facade to its trait.
2. Read the RFC's §14 (spike results) and list the five interaction shapes it proves.
   Then find the GTK pending default in the source and the backlog row that will
   retire it.
3. Open `docs/advanced-controls-five-year-plan.md` and find one kill criterion.
   Write, in two sentences, what the project does instead if it triggers — the plan
   already says.

*Sources:* `src/advanced*`, `src/properties.rs`, `src/ui.rs` (`host_advanced_control`,
`pending_operations`), `docs/advanced-controls-five-year-plan.md`,
`docs/advanced-controls-test-plan.md`, `docs/spikes/advanced-control-architecture-rfc.md`,
`docs/backlog.md` (`B-067`…`B-090`, `B-358`, `B-359`).

**Next:** [Part V — Case Studies](../part-5-case-studies/00-part-intro.md) →
