# Advanced-control architecture RFC (ADV-002)

Status: **implemented skeleton** (RFC: B-358; spike: B-359, 2026-09-14) — Mock + Win32 are proven, GTK carries a typed default until the Linux lane verifies real hosting.
Source of intent: `docs/roadmaps/advanced-controls-five-year-plan.md` section 2 ("Shared architecture
target"), capability manifests P1–P10 / S1–S18 / W1–W12, and the conformance plan in
`docs/quality/advanced-controls-test-plan.md`.
Scope: PropertyGrid, StyledText, and WebView families. The shared widgets keep the existing
mandatory `Backend` trait; this RFC defines what may be added to it (exactly one minimal
hosting hook) and everything that must not.

## 1. Decision summary

1. Each family has its own **feature-gated extension trait**: `PropertyGridBackend`,
   `StyledTextBackend`, `WebViewBackend`. They depend on `Backend`, never the reverse.
2. Each family is behind an **independent Cargo feature** (`property-grid`, `styled-text`,
   `webview`). `advanced-controls` is a pure aggregate that enables all three, and default
   features stay empty.
3. The base `Backend` trait gains **one default method**, the minimum hosting hook
   `host_advanced_control`. It returns `GuiError::UnsupportedCapability` by default, so no
   existing implementor breaks and no lane silently pretends to host a family.
4. Runtime **capability records** report engine name/version and portable-vs-native support.
   Compile-time feature presence and runtime engine presence are separate facts and both are
   surfaced.
5. Asynchronous work is correlated by **`OperationId`**, allocated by the `Ui` facade (not the
   backend) so ids are unique per application instance.
6. Policy decisions (navigation, permissions, downloads, property-validation veto) are answered
   through **`DecisionToken`** one-shot handles with **default-deny** semantics: undecided,
   dropped, or timed-out tokens deny, and every outcome is recorded for diagnostics.
7. Batch updates run inside a **`BatchScope`** that suppresses intermediate redraws and event
   bursts while keeping the final state observable in one commit.
8. Raw engine access lives in an **explicitly non-portable native extension tier**:
   feature-gated, backend-specific traits that are never part of the portable prelude and never
   count as parity evidence.
9. Compatibility: everything in this RFC is additive. The library targets source compatibility
   for existing examples and third-party backends; the one base-trait addition is a default
   method.

## 2. Why not the obvious alternatives

- **Extend the mandatory `Backend` trait.** Rejected: every backend and every test double would
  pay for three engine families it does not use, and the shared trait would leak engine concepts
  (documents, navigation, script bridges) into portable code. The five-year plan already forbids
  this.
- **One `AdvancedBackend` trait with all three families.** Rejected: features would couple —
  enabling `webview` would drag `styled-text` shapes into scope, and independent features are a
  hard requirement for adopters and CI.
- **Trait objects (`&mut dyn PropertyGridApi`) in the public API.** Rejected for the facade
  layer: `Ui<B: Backend>` is generic today and handles are cheap to keep monomorphized. Engine
  objects are opaque types owned by the backend; the facade is the only borrowing entry point.
- **Per-family Crates.** Rejected for now: capability manifests, conformance hooks, and the
  `OperationId`/`DecisionToken` vocabulary are shared, and splitting crates would duplicate the
  contract. Revisit only if a family's dependency weight demands a separate crate (WebView is
  the candidate, decided in B-085).

## 3. Feature matrix

| Feature | Content | Default | Backend requirement |
|---|---|---|---|
| `property-grid` | `PropertyGridBackend`, typed `Ui` facade, Mock engine (always available) | off | none (portable tier works everywhere) |
| `styled-text` | `StyledTextBackend`, document core, bounded engine provider | off | engine may be absent at runtime → typed error |
| `webview` | `WebViewBackend`, async lifecycle | off | system engine required; absence is reported, never fatal |
| `advanced-controls` | Aggregate: enables all three | off | inherits the above |

Rules:

- Features are **independent and combinable**; CI covers `property-grid`, `styled-text`,
  `webview`, and the aggregate separately (B-070 conformance lanes).
- Default features remain free of engine dependencies. The PropertyGrid model
  (`crates/native-gui-core/src/properties.rs`, PG-001) is always compiled because it has no engine; the facade that
  drives a backend is feature-gated.
- The Mock backend implements every family behind the family's feature, so headless conformance
  never depends on a native engine.

## 4. Base `Backend` addition: the minimum hosting hook

Exactly one method is added to `Backend`, as a default method:

```rust
/// Hosts a family-backed advanced control inside `host`, returning the
/// runtime capability record for the family on this lane.
fn host_advanced_control(
    &mut self,
    host: WidgetId,
    family: AdvancedFamily,
) -> GuiResult<AdvancedHostCapabilities> {
    let _ = (host, family);
    Err(GuiError::UnsupportedCapability("advanced_control"))
}
```

Supporting types (always compiled):

```rust
pub enum AdvancedFamily { PropertyGrid, StyledText, WebView }

pub struct EngineInfo { pub name: String, pub version: String }

pub struct AdvancedHostCapabilities {
    /// The family can be hosted on this lane.
    pub supported: bool,
    /// The family runs from the Rust-owned model without a native engine.
    pub portable: bool,
    /// Native engine backing the family, when one is used.
    pub engine: Option<EngineInfo>,
}
```

Semantics:

- `host` must be an existing, attachable widget; unknown ids return
  `GuiError::WidgetNotFound`. Hosting is **idempotent** per `(host, family)` pair.
- A lane that cannot host the family returns the typed error and reports
  `supported: false` from the capability accessors — never a silent no-op.
- The hook exists so the base trait can carry the *minimum* lifecycle signal without absorbing
  family surface. Everything else is the extension traits' business.

## 5. Family extension traits and facades

Shape (PropertyGrid shown; StyledText and WebView mirror it in their rows):

```rust
#[cfg(feature = "property-grid")]
pub trait PropertyGridBackend: Backend {
    fn property_grid_capabilities(&self) -> PropertyGridCapabilities;
    /// Bind the Rust-owned model to the hosted control; returns the
    /// operation that reports the first full render.
    fn bind_property_model(
        &mut self,
        host: WidgetId,
        model: &PropertyModel,
    ) -> GuiResult<OperationId>;
    fn apply_property_value(&mut self, host: WidgetId, id: PropertyId) -> GuiResult<()>;
}

#[cfg(feature = "property-grid")]
impl<B: Backend + PropertyGridBackend> Ui<B> {
    pub fn property_grid_capabilities(&self) -> PropertyGridCapabilities { /* delegates */ }
    pub fn bind_property_model(&mut self, host: WidgetId, model: &PropertyModel)
        -> GuiResult<OperationId> { /* delegates + records */ }
}
```

Rules:

- Extension traits never widen `Ui`'s base API; the facade impl blocks are feature-gated and
  vanish with the feature.
- Facades validate widget kinds, record last-known state on `Ui` (mirroring the shared widget
  pattern), and forward — capability errors come from the backend.
- Facades are the only public entry points; engine handles stay private to each backend.
- `PropertyGridCapabilities` and siblings contain: `supported`, `portable`, `engine`, plus
  family booleans (for PropertyGrid: native editors, two-column layout, virtualization) that map
  1:1 to the capability manifest groups (B-070 owns the versioned manifest).

## 6. Capability reporting (compile time + runtime)

- **Compile time:** the Cargo feature decides whether a family's API exists at all.
- **Runtime:** `host_advanced_control` and the family capability accessors report what this
  lane can actually do *now* — engine missing, engine too old, compositor unavailable, and so on.
- Honesty rules: every operation is documented as either portable (guaranteed on Mock + all
  native lanes) or capability-gated (typed error with a **stable identifier string**, asserted
  by a test so the gap cannot regress into a silent fallback).
- `EngineInfo` is consumer-visible (diagnostics pages, bug reports); a version report is
  required whenever `engine` is `Some`.

## 7. `OperationId` correlation

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperationId(pub u64); // opaque outside the library
```

- Allocated by `Ui` (monotonic per instance), so two backends in one process cannot collide and
  apps never mint ids.
- Every asynchronous family operation returns its id **at request time**; completion is
  delivered as a family event carrying the id (or through the family's completion queue on the
  facade).
- Unknown or stale ids are ignored on completion — never an error, never a panic.
- Cancellation is id-scoped: `cancel_operation(id)` is best-effort and reports `false` for
  unknown/finished ids; a cancelled operation still completes exactly once with a `Cancelled`
  outcome.
- Timeouts are family-defined values (RFC-visible defaults per family row); a timeout produces
  the family's typed timeout outcome with the same id.

## 8. `DecisionToken` default-deny policy

```rust
pub struct DecisionToken { /* id + one-shot state */ }

impl DecisionToken {
    pub fn id(&self) -> OperationId;
    /// Resolves the decision exactly once; later calls report the first answer.
    pub fn decide(self, allowed: bool) -> Decision;
    /// The answer after timeout/drop rules; undecided resolves to `Denied`.
    pub fn resolve(self) -> Decision;
}

pub enum Decision { Allowed, Denied }
```

- **Default deny.** If the token is dropped without a decision, resolved after a timeout, or
  the host teardown occurs first, the outcome is `Denied`.
- One-shot by construction: `decide(self, ..)` consumes the token; duplicated answers are
  impossible, and a backend that never delivers a decision cannot leave a policy request open.
- Decisions execute on the UI thread inside the family event dispatch; backends must not block
  waiting for an answer. Background waits are expressed as pending operations with timeouts.
- Diagnostics counters (per family: requested / allowed / denied / timed-out) are part of the
  capability record so tests and apps can observe policy behavior without parsing logs.

## 9. Batching

```rust
pub struct BatchScope<'a, B: Backend> { /* private */ }
impl Ui<B> { pub fn begin_batch(&mut self) -> BatchScope<'_, B>; }
```

- While a scope is open, family mutations update the Rust-owned model and mark state dirty but
  do not re-render or emit per-change events.
- Committing the scope (drop or explicit `commit`) performs one refresh and emits one
  coalesced completion signal per affected family; the final state is always observable.
- Nested scopes collapse into the outermost commit; a scope that panics still commits nothing
  and leaves the last committed state observable (drop semantics documented).
- Reentrancy: family events fired during a commit may open new scopes; a second commit inside
  the same dispatch drains the queue after the current one (documented FIFO).

## 10. Non-portable native extension tier

- Backend-specific traits (for example `Win32PropertyGridExt`) are feature-gated under the
  family feature plus the platform feature, documented as **explicitly non-portable**.
- They are excluded from any prelude, from capability manifests, and from parity claims; a
  family is "portable" only when the same scenario passes on Mock, GTK, Win32, and Cocoa.
- Raw pointers and engine handles crossing this boundary must be `unsafe` or wrapped in opaque
  RAII types with documented lifetimes.

## 11. Lifecycle, threading, cancellation, reentrancy

- **Creation:** `host_advanced_control` runs on the UI thread; `Ui` rejects hosting before the
  host widget exists or after it is removed (`WidgetNotFound`).
- **Ownership:** the backend owns engine objects; the application owns Rust models and passes
  them by reference at bind time. The model outlives no operation: operations copy or borrow
  under the documented borrow rules of each facade.
- **Threading:** every facade call is UI-thread-only; cross-thread producers post through
  `UiProxy` (B-199 wake hooks on GTK/Cocoa) and are applied in FIFO order by the event pump.
- **Teardown:** removing a host cancels its pending operations (each completes exactly once
  with `Cancelled`), resolves outstanding `DecisionToken`s to `Denied`, and drops engine state.
- **Reentrancy:** family events may trigger facade calls (`apply_property_value` during an
  event is legal); creating or removing hosts while the family's event queue is being drained is
  queued, not executed inline — the pump drains to a fixed point before returning.
- **Unsupported semantics:** every capability-gated operation has a stable identifier string,
  a typed `GuiError::UnsupportedCapability`, and a conformance test asserting the error rather
  than a silent fallback.

## 12. Conformance hookup (B-070)

- B-070 owns the versioned capability manifests and the reusable backend contract suites. Each
  family's contract suite runs the same scenario scripts on Mock, GTK, Win32, and Cocoa, and
  consumes the capability records defined here to decide which scenarios are required versus
  capability-gated.
- A scenario failure on any lane blocks the family's release gate; a capability-gated scenario
  must carry a manifest entry naming the stable identifier and the lanes that gate it.

## 13. Evidence plan for the B-359 spike

| Claim | Artifact |
|---|---|
| Base trait addition is defaulted and non-breaking | `cargo check --examples` on default features stays green; one default-method addition only |
| Feature independence | `cargo test --features property-grid`, `--features styled-text`, `--features webview`, and the aggregate all compile; no cross-family imports |
| Hosting hook semantics | Mock oracle test (supported host, unknown host, idempotence, unsupported default) plus a Win32 runtime test on a real window |
| Capability honesty | Mock reports `portable: true`, `engine: None`; Win32 reports the real engine record; GTK arm written for the CI lane with a typed default until verified |
| `OperationId` allocation | Mock test: per-`Ui` uniqueness, cancellation returns false for unknown ids, completion ignored for stale ids |
| Default-deny decisions | Unit tests: dropped token denies, explicit allow/deny one-shot, timeout denies, counters reported |
| Batching | Mock test: N mutations inside one scope produce one commit and observe final state |
| GTK/Cocoa arms | GTK code compiles in the Linux CI lane; Cocoa cross `cargo check --target aarch64-apple-darwin` |

The spike deliberately lands the **skeleton** (types + one family, PropertyGrid) to prove the
pattern; StyledText and WebView adopt the shapes in their own rows (B-079+, B-086+) without
changing this RFC's contracts.

## 14. Spike outcome (B-359, 2026-09-14)

The skeleton landed behind `property-grid` (aggregate `advanced-controls`; `styled-text` and
`webview` compile as placeholders).

- **Base hook.** `Backend::host_advanced_control` with a typed
  `UnsupportedCapability("advanced_control")` default, plus `AdvancedFamily`, `EngineInfo`, and
  `AdvancedHostCapabilities` (which carries `DecisionCounters`). Mock and Win32 override it under
  the feature; unknown hosts answer `WidgetNotFound` and hosting is idempotent.
- **Family surface.** `PropertyGridBackend` (`property_grid_capabilities`,
  `bind_property_model`, `set_property_value`, `refresh_property_grid`) with the typed `Ui`
  facade (`property_grid_capabilities`, `bind_property_model` allocating the `OperationId`,
  `set_property_value`, `begin_batch`). Refinement vs §5: backend methods return
  `GuiResult<()>`; operation ids are allocated by `Ui`, as §7 requires.
- **Correlation.** `OperationId` allocation is per `Ui`;
  `Ui::{operation_pending, cancel_operation, complete_operation}` answer `false` for stale ids
  instead of erroring.
- **Decisions.** `DecisionToken::{decide, timeout, resolve}` is one-shot and defaults to deny;
  `DecisionCounters` record requested/allowed/denied/timed-out.
- **Batching.** `BatchScope::{set_property_value, mutations, distinct_nodes, commit}` coalesces
  repeats per node, commits one backend call per node plus one refresh per host, and reports a
  `BatchReport`.
- **Lane status.** Mock (portable; engine-free by default, injectable engine record for the
  reporting path) and Win32 (Rust-owned model kept server-side; coalesced refresh performs a real
  `InvalidateRect`) are proven by
  `batch_coalesces_mutations_and_commits_final_state` and
  `property_grid_substrate_hosts_binds_and_refreshes`. GTK carries a typed default
  (`supported: false`, `UnsupportedCapability("property_grid_gtk_pending")`) that compiles for the
  Linux CI lane without touching GTK APIs; real GTK hosting is the outstanding native proof on
  B-069, and Cocoa adopts these shapes in its own rows.
