# Chapter 28 — Advanced Controls: The Frontier

![Chapter 28 Illustration](../media/ch28-1792464233577-dce27ba6.jpg)

> **The Frontier of Understanding**  
> *By an open window looking out on rain-slicked cobbles and flickering gas lamps, a woman with braided silver hair writes in her journal: "I finally understand why you left." On the wooden desk, bundles of tied letters, burnt correspondence, and a portrait marked "RETURN TO SENDER" bear testimony to a long, hard-won journey from raw experience to mature clarity.*
>
> **The Engineering Reality**  
> Some lessons take years. So do some controls. This chapter covers the three big ones the project is building on purpose, slowly: a property grid (the two-column "name and value" editor you see in design tools), a styled-text editor for code and documents, and an embedded web view for showing web content inside an app. You will see what has landed, what is only planned, and how each one tells you honestly whether your platform supports it.

Open the settings panel of a game engine or a photo editor and you will usually find
a property grid: a long two-column table of names and values you can edit in place.
Open a code editor and you get colored keywords, folding, and autocomplete. Open a
help page inside an app and there is often a small web view. Mature toolkits have
all three; young ones usually do not.

This project is building them deliberately. Each one is **feature-gated** (you turn
it on with a Cargo feature, so apps that do not need it do not pay for it), reports
its **capabilities** so your app can ask what works, is built in Mock first, and is
refused by name on any lane that cannot host it. This chapter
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
- Reading the capability labels: gated features, engine versions, kill criteria.

## The three families

`docs/roadmaps/advanced-controls-five-year-plan.md` sequences a 2026–2031 program around three
portable equivalents:

| Family | Equivalent of | Manifest scope | Status |
|---|---|---|---|
| PropertyGrid | wxPropertyGrid | P1–P10: typed model, editors, columns, filtering, virtualization, accessibility | Model + mutation/validation contract landed (`crates/native-gui-core/src/properties.rs`, PG-001/PG-002); hosting proven Mock + Win32 |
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
names them as non-portable so the portable surface can stay small.

## Capability records: the truth channel

Two record families make "supported" precise:

- **`AdvancedHostCapabilities`** — returned from a successful host call: what the
  family can do *on this lane, right now*, including **`EngineInfo`** (engine and
  version reporting — the Scintilla/WebView engine identity will matter enormously to
  adopters, and the model exists before the engines do).
- **Family-specific capability types** (for the landed property grid:
  `PropertyGridCapabilities`) — typed flags for the family's optional behaviors.

The design pattern from Part II generalizes here: **queries return facts,
setters refuse loudly, and versions travel in the record.** When an adopter asks
"can I ship a code editor on this lane, and what engine will run it?", the answer is
a struct, not a promise.

```mermaid
flowchart TD
    subgraph APP ["Application Code"]
        UI["Ui<B: Backend>"]
        PG_FACADE["PropertyGrid Facade<br/>(PropertyGridUi)"]
        ST_FACADE["StyledText Facade<br/>(StyledTextUi)"]
        WV_FACADE["WebView Facade<br/>(WebViewUi)"]
        UI --- PG_FACADE
        UI --- ST_FACADE
        UI --- WV_FACADE
    end

    subgraph SEAM ["Backend Seam Contract"]
        HOOK["host_advanced_control(WidgetId, AdvancedFamily)<br/>-> GuiResult<AdvancedHostCapabilities>"]
    end

    subgraph EXT_TRAITS ["Optional Extension Traits (Feature Gated)"]
        PG_TRAIT["PropertyGridBackend<br/>feature: property-grid"]
        ST_TRAIT["StyledTextBackend<br/>feature: styled-text"]
        WV_TRAIT["WebViewBackend<br/>feature: webview"]
    end

    subgraph HOST_ENGINES ["Platform Host Engines"]
        WIN_HOST["Win32 Host<br/>(Win32 Controls / WebView2)"]
        GTK_HOST["GTK4 Host<br/>(Adwaita / WebKitGTK)"]
        COCOA_HOST["macOS Host<br/>(AppKit / WKWebView)"]
    end

    APP --> HOOK
    HOOK --> EXT_TRAITS
    EXT_TRAITS --> HOST_ENGINES
```
*Figure 28.1: Advanced Controls Architecture: extension traits, typed facades, feature-gated capabilities, and platform engine hosting.*

One capability family already ships an inspector you can run: the `gui_access`
example renders the shared role/state model as a live readout of every control in
its window.

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Accessibility inspector readout on Windows Win32](../../docs/screenshots/windows/widgets/gui_access.png)](../../docs/screenshots/windows/widgets/gui_access.png)<br><sub>Win32 Native</sub> | [![Accessibility inspector readout on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_access.png)](../../docs/screenshots/macos/widgets/gui_access.png)<br><sub>Cocoa AppKit</sub> | [![Accessibility inspector readout on Linux GTK4](../../docs/screenshots/linux/widgets/gui_access.png)](../../docs/screenshots/linux/widgets/gui_access.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 28.2: The gui_access example across the desktop triad: Windows Win32, macOS Cocoa, and Linux GTK4 — accessible names, roles, and state rendered from the shared model as a live inspector readout (CAP-001) (gui_access). Each desktop platform renders accessible names, roles, and state indicators with clean label alignment and full inspector rows.*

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
answers in time, the decision defaults to denial — the safe outcome. Think of a
school door that stays locked unless someone with a key opens it: forgetting to
answer never lets a stranger in. `DecisionCounters`
track outcomes for diagnostics. The security posture is in the architecture, not
bolted onto the API later.

**Batching.** Bulk property updates coalesce (`BatchScope`, `BatchReport`) so a
10,000-property grid does not emit 10,000 round trips — the performance envelope is
part of the contract, not an optimization pass.

## Build the model before the control

You can use the PropertyGrid model without creating an advanced native control. That
is intentional. `PropertyModel` is an always-compiled, Rust-owned description of an
inspector; the optional `property-grid` feature only gates the facade that binds that
description to a backend host. It lets an application validate an editable document
or test a configuration workflow with Mock before a native editor factory exists.

Start by making hierarchy and editing intent explicit. A category is a grouping row;
an editable property names both its value and the editor family that can represent
that value. The model rejects an invalid pairing at insertion time rather than asking
a future backend to improvise one.

```rust
use native_gui::{PropertyEditor, PropertyModel, PropertyValue};

let mut properties = PropertyModel::new();
let layout = properties.add_category(None, "Layout")?;
let width = properties.add_property(
  Some(layout),
  "Width",
  PropertyEditor::Numeric,
  PropertyValue::Int(320),
)?;
let visible = properties.add_property(
  Some(layout),
  "Visible",
  PropertyEditor::Checkbox,
  PropertyValue::Bool(true),
)?;
// `width` and `visible` are stable PropertyId values, not row positions.
```

This is a verified fragment of `crates/native-gui-core/src/properties.rs`. `PropertyValue::Int` works with
`PropertyEditor::Numeric`, while `PropertyValue::Bool` works with
`PropertyEditor::Checkbox`. An attempt to pair the boolean with the numeric editor
returns `PropertyError::IncompatibleEditor`; an enum with an empty option list, a
non-finite float, an unsorted flag selection, or an empty path returns a typed
`PropertyError::InvalidValue`. The model is the first boundary that preserves the
meaning of a property.

Stable identity is equally important. A renderer projects the tree into rows, but it
does not own the identity of those rows. `PropertyId` values are never reused, even
after `remove` or `clear`; expansion, category-free projection, sibling insertion,
and serialization do not change them. Keep the id in your application state and use
the projection only to decide what is visible:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::{ProjectionMode, PropertyModel};

fn labels(model: &PropertyModel) -> Vec<String> {
  model
    .rows(ProjectionMode::Categorized)
    .into_iter()
    .map(|row| format!("{}{}", "  ".repeat(row.depth), row.label))
    .collect()
}
```

`PropertyRow` includes the renderer-facing state you need: category status,
`expanded`, `has_children`, `enabled`, `read_only`, `modified`, `selected`, and the
optional validation message. It deliberately exposes values by reference. The
renderer cannot accidentally mutate the model while it is computing a frame.

### Visibility, selection, and state transitions

The model has several independent states that native presentation must preserve.
`hidden` removes a node and its descendants from every projection. `read_only`
blocks both edit paths. `enabled` blocks user edits and activation, but leaves the
programmatic update path available so an application can refresh a disabled field.
When a node becomes hidden, disabled, or read-only while it has a pending user edit,
that pending decision is withdrawn rather than committed later against stale state.

Use `ensure_visible` to reveal a known property before focusing its native row. It
expands collapsed ancestors from the root toward the target, emitting an
`ExpansionChanged` event for each actual change. It does not bypass hidden state: a
hidden target, or a target below a hidden category, returns `PropertyError::Hidden`
and names the node that keeps it inaccessible. That distinction lets a UI explain
why a validation error cannot be navigated to instead of silently selecting an
invisible row.

Selection is also id-based. `set_selected(Some(id))` rejects unknown and hidden
nodes; `set_selected(None)` clears selection. `activate(id)` is the programmatic
equivalent of double-clicking a row or pressing Enter. It emits `PropertyEvent::Activated`
only for a visible, enabled node. The eventual native PropertyGrid must map those
rules to focus and keyboard behavior; it must not replace them with toolkit-specific
selection guesses.

## Two edit paths, one ordered event log

Property editors need two different mutation paths. An application can update a
field immediately after a document load, while a user typing into a native editor
may need validation or a policy veto. `PropertyModel` keeps those paths separate.

The programmatic path is short and deterministic:

```rust
use native_gui::PropertyValue;

properties.set_value(width, PropertyValue::Int(480))?;
assert!(properties.is_modified(width));
```

`set_value` checks that the property exists, has a value/editor pair, is not
read-only, and can represent the new value. A real update marks the node modified
and emits one `PropertyEvent::Changed`. A no-op produces neither an event nor a dirty
bit. Notably, disabled state does not block this path: disabling describes a user
interaction affordance, not permission for the owning application to refresh its
model.

The user path stages a proposal first. A host reads the `Changing` event, applies its
validation or policy decision, then consumes the one-shot token exactly once:

```rust
use native_gui::{PropertyEvent, PropertyValue};

let token = properties.request_change(width, PropertyValue::Int(640))?;
match properties.drain_events().as_slice() {
  [PropertyEvent::Changing { id, proposed, .. }] => {
    assert_eq!(*id, width);
    assert_eq!(proposed, &PropertyValue::Int(640));
  }
  _ => unreachable!("one staged edit emits Changing"),
}
properties.commit_change(token)?;
```

The stored value remains unchanged between `request_change` and `commit_change`.
`deny_change`, `timeout_change`, and `resolve_change` instead emit `ChangeDenied`
with `Vetoed`, `TimedOut`, or `DefaultDenied`. A newer request supersedes an older
pending request; removing the node or clearing the model withdraws it. Reusing a
decided token is a typed stale-change error. These rules make cancellation observable
without requiring a native text field to keep a speculative value alive.

Drain the event log at the boundary between the model and your application state.
The order is part of the API: a proposal produces `Changing` before its `Changed` or
`ChangeDenied` result; rejected operations do not leave partial events; a dependent
withdrawal is recorded before the structural `Removed` or `Cleared` event that caused
it. This is what allows Mock scenarios and future GTK4, Win32, and Cocoa presenters
to assert the same interaction trace.

## Hosting: capability first, native UI second

After your model behaves correctly, a feature-enabled application can ask a backend
to host the family. The host is an existing widget id, and the returned capability
record is the source of truth for the lane:

<!-- sample: standalone crate=native-gui -->
```rust
#[cfg(feature = "property-grid")]
fn inspect<B>(ui: &mut native_gui::Ui<B>, host: native_gui::WidgetId)
  -> native_gui::GuiResult<()>
where
  B: native_gui::Backend + native_gui::PropertyGridBackend,
{
  let capabilities = ui.host_advanced_control(
    host,
    native_gui::AdvancedFamily::PropertyGrid,
  )?;
  if !capabilities.supported {
    return Err(native_gui::GuiError::UnsupportedCapability(
      "property_grid".to_owned(),
    ));
  }
  Ok(())
}
```

The fragment mirrors the `Backend::host_advanced_control` contract in
`crates/native-gui-core/src/advanced.rs`. Creating or hosting with an unknown id returns `WidgetNotFound`;
repeating the same `(host, family)` pair is idempotent. The capability record tells
you whether the lane is portable, whether native editors or virtualization exist,
and whether an engine is involved. Do not infer those facts from Cargo features: a
feature makes an API available, while a runtime record says what the selected backend
can really deliver.

Once a host is available, `bind_property_model` passes the Rust-owned model by
reference and returns an `OperationId` allocated by `Ui`. Use
`operation_pending`, `complete_operation`, and `cancel_operation` to track the
request; stale completion and cancellation ids return `false` rather than turning a
late callback into an error. For a burst of changes, open `begin_batch`, queue the
last value for each `(host, PropertyId)` pair, and call `commit`. The backend receives
one value application per distinct node and one refresh per affected host; the
`BatchReport` records both the number of requested mutations and the coalesced work.

**Platform note.** The hosted PropertyGrid substrate is proven on Mock and Win32.
GTK4 currently returns the documented `property_grid_gtk_pending` capability error,
and Cocoa's adoption is sequenced with its own lane work. Native editors, columns,
filtering, and virtualization have closed normative design contracts
(`docs/decisions/pg-003` through `pg-005`, archived in `B-074` through `B-076`), but
their native backend implementations have not landed yet. Keep that status visible in
an application's own capability UI and in release notes.

## What has actually landed

The ledger at the tracked version:

- **Property model (`crates/native-gui-core/src/properties.rs`, PG-001/P1–P2).** Stable never-reused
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
  the system at its best: the gap is a tracked, named row.
- **Method semantics (`PG-003`+).** Native editors and their commit/cancel focus
  behavior, selection/columns/filtering, extensibility, virtualization — closed as
  normative design contracts (`docs/decisions/pg-003-native-property-grid-editors.md`,
  `pg-004-propertygrid-selection-columns-batch.md`, `pg-005-propertygrid-extensibility-ga.md`
  under `B-074`…`B-076`), while physical backend implementation remains future work. The
  P4/P5 model contract they build on landed as `PG-002`.

While the advanced families land, the base controls stay the acceptance floor for
every lane — the spin-control example exercises value, step, and formatted-display
semantics through the shared model:

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Spin control on Windows Win32](../../docs/screenshots/windows/widgets/gui_spin_control.png)](../../docs/screenshots/windows/widgets/gui_spin_control.png)<br><sub>Win32 Native</sub> | [![Spin control on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_spin_control.png)](../../docs/screenshots/macos/widgets/gui_spin_control.png)<br><sub>Cocoa AppKit</sub> | [![Spin control on Linux GTK4](../../docs/screenshots/linux/widgets/gui_spin_control.png)](../../docs/screenshots/linux/widgets/gui_spin_control.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 28.3: The gui_spin_control example across the desktop triad: Windows Win32, macOS Cocoa, and Linux GTK4 — value/step semantics with a formatted display, exercised through the shared model (gui_spin_control).*

## Reading the labels

When the book or docs describe an advanced family, three labels carry all the
precision:

1. **Gated**: behind an independent feature; a default build carries none of it
   (the base build remains zero-dependency; Serde is opt-in).
2. **Lane matrix**: which lanes have passed the family's manifest scenarios — Mock
   and Win32 for the hosting spike today; GTK pending; Cocoa per its own lane.
3. **Engine identity**: `EngineInfo` — null until an engine exists, and reported per
   lane once it does (system WebViews differ per OS *by design*; the plan calls this
   out and makes it observable rather than surprising).

## Summary

- The advanced program aims at portable versions of three controls: PropertyGrid,
  StyledText, and WebView. Each has a written scope, regular checkpoints, and
  *kill criteria*, the conditions under which the project would stop and do
  something simpler instead.
- Each family is its own Cargo feature. The base `Backend` trait gets one hosting
  hook that refuses by default, apps use typed wrappers (facades), and anything that
  only works on one platform is clearly labeled non-portable.
- "Supported" is a struct you can read, not a slogan: `AdvancedHostCapabilities`,
  `EngineInfo`, and each family's capability types. Answers that arrive later are
  matched to their request by `OperationId`, and policy questions default to "no"
  through `DecisionToken`.
- What has landed: the typed property model with its rules for changing,
  validating, and reporting values, plus a hosting experiment proven in Mock and
  Win32. GTK hosting is the next named proof.
- Read every claim in this area by its labels: which feature gate, which lane, which
  engine version.

## Try it

1. Run `cargo test --features property-grid` mentally against the base suite: which
   tests compile only with the feature? Find the gated re-exports in `crates/native-gui/src/lib.rs`
   and trace one facade to its trait.
2. Read the RFC's §14 (spike results) and list the five interaction shapes it proves.
   Then find the GTK pending default in the source and the backlog row that will
   retire it.
3. Open `docs/roadmaps/advanced-controls-five-year-plan.md` and find one kill criterion.
   Write, in two sentences, what the project does instead if it triggers — the plan
   already says.

*Sources:* `crates/native-gui-core/src/advanced.rs`, `crates/native-gui-core/src/properties.rs`, `crates/native-gui-core/src/ui.rs` (`host_advanced_control`,
`pending_operations`), `docs/roadmaps/advanced-controls-five-year-plan.md`,
`docs/quality/advanced-controls-test-plan.md`, `docs/spikes/advanced-control-architecture-rfc.md`,
`docs/backlog.md` (`B-067`…`B-090`, `B-358`, `B-359`).

**Next:** [Chapter 38: Debugging and Diagnostics](ch-38-debugging-and-diagnostics.md) →
