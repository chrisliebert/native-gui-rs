# Chapter 23 — Porting a Widget End to End

![Chapter 23 Illustration](../media/ch23-1792464163434-bd8480e0.jpg)

> **Reconstructing the Fallen**  
> *In the crumbling tiers of an ancient amphitheater bathed in twin-moon twilight, a cloaked woman raises a green lantern over the shattered marble torso of a classical monument. Below on the stone steps, a weary adventurer sits beside an antique revolver, a broken hourglass leaking violet sand, and scattered maps, preparing to reconstruct the fractured stone piece by piece.*
>
> **The Engineering Reality**  
> When a new control is added to Native GUI—such as a DatePicker, Slider, or ProgressBar—it must be implemented across all backends. Chapter 23 provides a step-by-step masterclass in porting a widget: defining the `WidgetKind` variant and spec, writing the Mock backend implementation, creating the Win32 `HWND` control, building the GTK4 widget, and wiring the macOS Cocoa view.

This is the working chapter. Everything the book has taught about the shared model,
the contract, and the lanes comes together in one repeatable process: adding a widget
(or a setter, or an event) to the library correctly. The project formalizes the
process in the `add-widget` skill, and this chapter walks it as a narrative using a
real port from the repository's history — the tree-view content port — so you can see
each step's artifacts, not just its instructions.

**In this chapter:**

- Step 0: doc-first design in the roadmap.
- Steps 1–3: shared model, `Ui` accessor, trait method.
- Steps 4–7: Mock, GTK4, Win32, and Cocoa implementations.
- Steps 8–9: examples, coverage wiring, and the canary test.
- Step 10: docs sync and status accuracy.
- The verification ladder, and what "done" means.
- Two port archetypes: full native widget vs capability-guarded addition.

```mermaid
flowchart TB
  D[0. Roadmap design] --> M[1. Shared model types and WidgetSpec field]
  M --> U[2. Ui accessor: guard, update, forward]
  U --> T[3. Backend trait method]
  T --> MK[4. Mock implementation plus guard]
  MK --> G[5. GTK4 arm and signal wiring]
  G --> W[6. Win32 arm and notification bridge]
  W --> C[7. Cocoa arm and AppKit delegate bridge]
  C --> EX[8. Example pair plus coverage script]
  EX --> TS[9. Tests: canary, model, functional]
  TS --> DS[10. Docs sync and book maintenance]
```

*Figure 23.1: The port pipeline — eleven artifacts in order, each layer repeating its guard, ending with the docs sync and the verification ladder (add-widget skill).*

## Step 0 — Design first, in the roadmap

No widget lands because someone felt like it. The source of truth for design is
`docs/roadmaps/widget-expansion-roadmap.md`: control mapping per lane, metadata fields, event
expectations, example and test plans. The rule in `AGENTS.md` is explicit — *update
the roadmap before writing code*.

For the tree port, the design section described nested items, a content API
(`set_tree_items`), selection expectations, and a **reduced first cut**: render as
selectable indented rows, defer real expansion until the lanes can afford it. That
last sentence is the most important part of the design, because it sets the status
baseline the implementation had to hit: rows that select by index, content that
round-trips, and *no claim of a full tree widget*.

**Artifact:** a roadmap section with mappings, metadata, events, and a scope cut.

## Step 1 — The shared model

`crates/native-gui-core/src/widgets.rs` gains the vocabulary. For the tree port: a public `TreeItem` type
and a `WidgetSpec` field.

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeItem {
    pub label: String,
    pub children: Vec<TreeItem>,
}

impl TreeItem {
    pub fn new(label: impl Into<String>) -> Self { /* ... */ }
    pub fn with_child(mut self, child: TreeItem) -> Self { /* ... */ }
    /// Flattens the tree into display rows, indented by depth (first cut).
    pub fn indented_rows(&self) -> Vec<String> { /* ... */ }
}

// In WidgetSpec:
pub tree_items: Vec<TreeItem>,
// Plus the fluent builder: .with_tree_items(...)
```

Checklist discipline here: prefer existing `WidgetSpec` fields when they suffice
(many ports add *zero* fields — a `RadioButton` reused `checked` and `group_name`);
only new semantics earn new fields; every new field starts at a sensible default so
older constructed specs remain valid.

**Artifact:** types + spec field + builder + construct-time defaults.

## Step 2 — The `Ui` accessor

Add the setter with the four-step pattern (Chapter 5): look up, guard the kind,
update the field, forward.

```rust
// crates/native-gui-core/src/ui.rs
pub fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
    let spec = self.require_property(widget_id, WidgetProperty::TreeItems)?;
    spec.tree_items = items.to_vec();
    self.backend.set_tree_items(widget_id, items)
}
```

The guard's kind list is part of the public contract — which is why it lives in the
`WidgetProperty` applicability table (Step 1 adds the row), not in the setter body.
The table-driven guard-matrix test (Chapter 24) then asserts both the happy path and
the rejection for every kind, so a port cannot narrow or widen a row silently.

**Artifact:** accessor + guard + spec update + forward.

## Step 3 — The trait method

If the widget needs a new capability, the `Backend` trait gains a method — with a
default if any lane cannot support it yet, classified by the three-flavor table
(Chapter 17). The tree port added a plain required method (every lane could render
rows). The *capability-guarded* archetype is the other option, and it has recent
examples: `set_image_fit(id, ImageFit)` and `set_file_chooser_mode(id, mode)` default
to

```rust
Err(GuiError::UnsupportedCapability("file_chooser_pick_folder".to_owned()))
```

so a lane without the ability refuses by name instead of pretending. Choose the
default flavor deliberately, and write the doc comment to say why.

**Artifact:** trait method (+ default where the trait allows it), documented in the
trait's doc comment block, which is itself a maintained document.

## Step 4 — Mock

Mock's implementation is usually trivial — that is by design (the hard part is the
lanes):

```rust
// crates/native-gui-mock/src/lib.rs
fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
    // kind guard again (defense in depth), then store into the spec
}
```

But "trivial" does not mean "skip the guard": Mock repeats the kind check and returns
`UnsupportedWidget`, exactly like the native lanes. Mock is the oracle, and an oracle
that accepts everything oracles nothing.

**Artifact:** Mock implementation + guard.

## Step 5 — GTK4

The lane maps the kind and wires its events (Chapter 20's table). For the tree port,
the choice was deliberate: `gtk::ListBox` populated from `indented_rows()`, with
`row-selected` → `SelectionChanged { index }` and `set_selected_index` support —
rather than committing to a full `TreeStore` in the first cut. The roadmap design
says so; the widget reference says so; nobody is surprised.

Calendar shows the same discipline at the setter level. GTK's `GtkCalendar`
supports single-date selection and a silent programmatic update; range and
multiple selection, selectable bounds, and a non-locale week start are explicit
capability gaps, not pretend-success setters. The widget reference
(`docs/reference/widget-reference.md`) and live testing matrix maintain that platform
boundary (historically codified and closed in backlog milestone B-722 and verified in
`tests/gtk_contracts.rs`), documenting exactly which capabilities succeed and
which refuse.

**Artifact:** `create_widget` arm (if new kind), content/population arm, signal
wiring, setter apply logic.

## Step 6 — Win32

Same motion on the Microsoft side (Chapter 19): a control choice recorded in the
design (here a `LISTBOX` with `LBS_NOTIFY`), population from rows, and
`LBN_SELCHANGE` bridged into `SelectionChanged`. If the control needs a notification
that reaches the parent differently, it follows the bridging pattern; if it needs
per-widget state, it follows the window-property pattern. Because windows-only
verification is often CI-only for a given contributor, the PR states the evidence
tier explicitly (Chapter 22's grammar).

**Artifact:** construction arm, population, notification bridge, state cleanup on
remove.

## Step 7 — Cocoa

The Apple lane follows the AppKit architecture detailed in Chapter 21. For the
tree port in `crates/native-gui-cocoa/src/lib.rs`, Cocoa goes beyond a flattened
row projection: it maps `WidgetKind::TreeView` to an `NSOutlineView` embedded in
an `NSScrollView` (created under `create_collection_view`), with
`CollectionRows::Tree` storing the hierarchical model.

- **AppKit mapping:** In `create_native_view` / `create_collection_view`, map
  `WidgetKind::TreeView` to `NSOutlineView` hosted inside an `NSScrollView` with
  bezel borders and a vertical scroller.
- **Delegate and data-source bridges:** AppKit controls hold only weak references to
  their delegates and data sources (`NSOutlineViewDataSource` and
  `NSOutlineViewDelegate`). The Cocoa backend constructs an Objective-C bridge
  (`make_table_bridge(spec.id)`) and retains it inside the backend's widget record
  for the control's lifetime, preventing premature deallocation.
- **Event dispatch:** Delegate callbacks (such as `outlineViewSelectionDidChange:`)
  stage raw events into the thread-local FIFO queue (`BRIDGED_EVENTS`), which the
  event pump drains into typed `UiEvent::SelectionChanged { widget_id, index }`
  deliveries without re-entrancy deadlocks.
- **Setter application:** `set_tree_items` repeats the property guard
  (`ensure_property(kind, WidgetProperty::TreeItems)?`), updates the backend's
  internal tree model, and issues AppKit update messages:

```rust
// crates/native-gui-cocoa/src/lib.rs
fn set_tree_items(&mut self, widget_id: WidgetId, items: &[TreeItem]) -> GuiResult<()> {
    let kind = self.kind_of(widget_id)?;
    ensure_property(kind, WidgetProperty::TreeItems)?;
    let table = collection_view(widget_id).ok_or(GuiError::WidgetNotFound(widget_id.0))?;
    with_collection(widget_id, |entry| entry.set_tree_model(items))
        .ok_or(GuiError::WidgetNotFound(widget_id.0))?;
    // SAFETY: AppKit stays on the main thread; receivers and borrows are live,
    // selector ABIs match, and pointer/ownership contracts are upheld.
    unsafe {
        let _: () = msg_send![table, reloadData];
        let _: () = msg_send![table, expandItem: nil, expandChildren: YES];
    }
    Ok(())
}
```

Notice that Cocoa repeats the `WidgetProperty::TreeItems` guard before updating the
outline view, reloads the data via `reloadData`, and automatically expands the root
children so the hierarchy is visible immediately.

- **Safety and thread discipline:** AppKit operations must remain on the main UI
  thread. Every AppKit invocation is enclosed in an `unsafe` block with an
  adjacent, operation-specific `// SAFETY:` rationale (checked by
  `scripts/check_safety_comments.py`) documenting thread affinity, selector ABI
  compatibility, and Objective-C object ownership.
- **Cross-host checkability:** Contributors without physical Apple hardware can
  verify Cocoa changes off-Mac via `cargo check --target aarch64-apple-darwin --features cocoa`
  under the `macos-verify` workflow.

**Artifact:** `NSOutlineView` view construction arm, delegate/data-source bridge
(`NativeGuiTableBridge`), event translation, setter apply logic (`set_tree_items`),
and safety-annotated AppKit calls.

## Step 8 — Examples and coverage

Every capability delivers a paired set of examples:

- `apps/native-gui-examples/examples/gui_widget_tree_view.rs` — the native GUI
  example, backend-feature-gated, with a fallback `main()`, modeled on
  `gui_widget_button.rs`.
- `apps/native-gui-examples/examples/mock_widget_tree_view.rs` — the headless Mock
  twin binary.

The repository maintains 35 `mock_widget_*` twin binaries across the widget
catalog. These are not scratch files: they ensure every widget can be instantiated,
attached into a hierarchy, configured, and exercised headlessly without a display
server or GPU context.

The coverage checker (`scripts/check_example_coverage.py`, backlog B-308 / TOOL-001)
enforces this pairing and runner registration:

1. `gui_widget_*` and `mock_widget_*` examples come in exact 1:1 pairs.
2. Every `mock_*.rs` example is wired into `scripts/run_mock_widget_examples.sh`.
3. Every `gui_*.rs` example is wired into at least one native runner script
   (`scripts/run_widget_examples.sh`, `scripts/run_widget_examples_headless.sh`,
   `scripts/run_windows_widget_examples.ps1`, etc.).

Run the coverage checker to verify the pairing and runner wiring:

```bash
python scripts/check_example_coverage.py
```

**Artifact:** native example + Mock twin example + runner-script wiring + passing
coverage check.

## Step 9 — Tests, including the canary

Three test layers are mandatory for every port:

1. **The canary test and backend completeness.** `crates/native-gui/tests/functional_flow.rs::functional_all_widget_kinds_create_attach_show`
   iterates through `ALL_KINDS` — the central constant slice of all `WidgetKind`
   variants defined in `crates/native-gui-core/src/widgets.rs`. It creates an instance
   of every declared kind, attaches child controls to a container root, and calls
   `ui.show()`. If a new kind is declared in `WidgetKind` but omitted from `ALL_KINDS`
   or fails basic creation/attachment on the Mock backend, the canary fails.
   Furthermore, completeness across native backends is enforced at compile time:
   `create_widget`, property setters, and event dispatchers in `Mock`, `GTK4`,
   `Win32`, and `Cocoa` use exhaustive `match` expressions over `WidgetKind`.
   Omitting a kind from any backend arm produces an immediate compiler error
   (`E0004: non-exhaustive patterns`), ensuring that unmapped variants cannot
   slip through unnoticed.
2. **Model and guard-matrix tests.** Inline unit tests in `crates/native-gui-core/src/widgets.rs`
   and `crates/native-gui-core/src/ui.rs`: test the positive accessor path, assert
   `GuiError::WidgetNotFound` on invalid IDs, and verify table-driven rejection
   (`GuiError::UnsupportedWidget`) against the `WidgetProperty` applicability matrix.
3. **Functional behavioral tests.** An integration test exercising the new feature
   end to end on the Mock backend (e.g., `functional_tree_items_populate_on_mock`).

**Artifact:** three test additions (canary coverage, model/guard tests, functional
behavior test), all green under `cargo test`.

## Step 10 — Documentation sync, in the same change

The definition of done includes the paper trail:

- `docs/reference/widget-reference.md` — the widget's section: creation, configuration, events.
- README widget table — the shared vocabulary list.
- `docs/roadmaps/widget-expansion-roadmap.md` — mark the design as delivered (or "first cut,
  as designed" — the wording the tree port used).
- The testing matrix row and screenshot status (Chapters 24–25 own the mechanics).

And — since this book tracks the library — the chapters that own the touched files
(`book/meta/SOURCES.md` does the mapping) get a maintenance update in the same
session. The book-update skill is the workflow.

## The verification ladder

Close out with the ladder, weakest to strongest, running as much as your host
supports:

```bash
cargo test                                   # L1–L2: Mock gates (must pass)
cargo check --examples                       # default-features examples
cargo check --features <lane> --lib          # your lane's library build
cargo check --examples --features <lane>     # your lane's example builds
cargo nextest run --profile ci               # the CI-shaped headless run
# L3/L4: native smoke + screenshots on the lane (scripts/ + CI cells)
```

Your PR states which rungs you ran. "Compile-verified on Windows CI only" is a valid
rung; "verified on Windows" without a run is not.

## The two archetypes, in one table

| | Full native widget | Capability-guarded addition |
|---|---|---|
| When | Every lane can render it | Some lanes cannot (yet) |
| Trait method | Required | Default → `UnsupportedCapability("<name>")` |
| Examples | `TreeItem`/`set_tree_items` port | `set_image_fit`, `set_file_chooser_mode`, GTK Calendar's single-date slice |
| App responsibility | Use it normally | Query/expect refusal; provide fallback |
| Status artifact | Roadmap scope cut | Named capability in the error |

Both archetypes go through the same eleven steps (Steps 0–10); only the trait default
and the documentation language differ.

## Summary

- The porting process produces eleven artifacts across Steps 0–10: roadmap design,
  shared model types, `Ui` accessor, trait method, Mock, GTK4, Win32, Cocoa,
  example pair (native + Mock twin) + coverage wiring, tests (canary iterating
  `ALL_KINDS`, model guards, functional flow), and docs sync.
- Guards are repeated in every layer; Mock is not exempt — the oracle must reject.
- Completeness is guarded twice: compile-time exhaustive `match` expressions across
  all backends, and runtime iteration over `ALL_KINDS` in the canary test.
- Every native widget example has a paired `mock_widget_*` twin (35 across the catalog),
  enforced by `check_example_coverage.py`.
- First-cut scope cuts are designed in the roadmap and stated in the docs, never an
  accident.
- Verification is a ladder; every PR names the rung it reached.
- Full-native and capability-guarded are the two archetypes; pick one deliberately.

## Try it

1. Pick a `WidgetKind` and trace its artifacts in the repository (roadmap
   section, spec fields, accessor, trait method, four backend implementations (Mock, Win32, GTK4, Cocoa),
   example, tests, reference docs). Time yourself; the trace is the map for your
   first port.
2. Add a tiny capability-guarded setter end to end (for example
   `set_split_ratio`) using the checklist, ending with the canary and the docs sync.
3. Review the tree port's status statements across the roadmap, widget reference,
   and Chapter 13 of this book. Find one place where the first-cut caveat is missing;
   fix it via the book-update workflow.

*Sources:* `.github/skills/add-widget/SKILL.md`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`,
`crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui/tests/functional_flow.rs`, `crates/native-gui/tests/gtk_contracts.rs`,
`scripts/check_example_coverage.py`,
`docs/roadmaps/widget-expansion-roadmap.md`, `docs/reference/widget-reference.md`.

**Next:** [Chapter 39: Error Handling and the GuiError Taxonomy](ch-39-error-handling.md) →
