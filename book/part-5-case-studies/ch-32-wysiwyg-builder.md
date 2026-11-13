# Chapter 32 — Case Study: The WYSIWYG Builder

![Chapter 32 Illustration](../media/ch32-1792464294291-3aca3906.jpg)

> **The Well of Echoes**  
> *Leaning over the stone parapet of an ancient cistern under a crescent moon, a surveyor lowers a lantern into the void. Plumes of luminous white vapor spiral upward, shaping themselves into ethereal human forms whispering that "the echo remembers." On the wall behind him, his shadow stretches out in synchronized gesture, mirroring every stroke of the open technical sketchbook at his feet.*
>
> **The Engineering Reality**  
> A well throws your voice back to you, and a good visual designer does the same with your layout: what you drag onto the canvas is exactly what the app will show. That is what WYSIWYG ("what you see is what you get") means. This chapter takes apart the repository's builder: a palette, a live canvas you can click and drag on, an inspector for editing properties, undo and redo for every change, and export to Rust code you can keep.

Imagine building a settings window by dragging a checkbox from a palette onto a
canvas, nudging it until it lines up, typing its label in a side panel, and then
pressing Undo three times because you changed your mind. Every one of those actions
has to be recorded, reversible, and saved safely.

The WYSIWYG builder is the project's most ambitious application: a visual designer
for the library's own widgets, built with the library it designs for. It is also
the case study that most repays study, because every hard problem in application
architecture — typed commands, undo/redo, gesture state machines, document formats,
incremental adoption — appears in it at least once, solved and tested.

**In this chapter:**

- The editor's architecture per its design document.
- The document model: nodes, invariants, and the versioned JSON format.
- Commands: apply/invert, history caps, and gesture coalescing.
- Interaction: a five-state machine with thresholds and snapping.
- The shell: palette, canvas, inspector, preview — wired to one document.
- Proportional shell layout: decoupled left-column math (`layout.rs`) and responsive reflow on `WindowResized` without container overlap.
- The resilience layer: an autosave journal with crash recovery, and the dirty guard around destructive actions.
- Coverage as a generated artifact, and the twin's scenarios.
- The testing lesson this project learned here the hard way.

## The architecture

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![WYSIWYG builder on Windows Win32](../../docs/screenshots/windows/apps/gui_wysiwyg_editor.png)](../../docs/screenshots/windows/apps/gui_wysiwyg_editor.png)<br><sub>Win32 Native</sub> | [![WYSIWYG builder on macOS Cocoa](../../docs/screenshots/macos/apps/gui_wysiwyg_editor.png)](../../docs/screenshots/macos/apps/gui_wysiwyg_editor.png)<br><sub>Cocoa AppKit</sub> | [![WYSIWYG builder on Linux GTK4](../../docs/screenshots/linux/apps/gui_wysiwyg_editor.png)](../../docs/screenshots/linux/apps/gui_wysiwyg_editor.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 32.1: The WYSIWYG Builder's four-pane native interface across Windows Win32, macOS Cocoa, and Linux GTK4 (gui_wysiwyg_editor). Windows, macOS, and Linux captures all have Label #2 selected, showing the inspector line, the text field, and Apply Text. Win32 renders clean inspector text without boxed LRI/PDI glyphs (B-1394) and a whole status bar. macOS Cocoa shows the inspector and canvas, with the window viewport ending above its status bar. On Linux GTK4, the canvas cuts Button #10/#11 and residual action-row clipping ("Pick background color") is tracked in B-1395.*

`docs/design/wysiwyg-editor-design.md` (with a five-year improvement plan and a generated
coverage ledger) defines the editor in four layers, and the implementation follows
them exactly:

```text
apps/native-gui-builder/src/wysiwyg/    the reusable core (the `native_gui_builder` library)
    document.rs     DesignDocument, DesignNode, props, invariants
    json.rs         versioned .native-gui-design.json load/save with validation
    commands.rs     Command enum, apply/invert, history
    interaction.rs  the pointer/keyboard state machine
    layout.rs       left-column proportional bounds & responsive reflow geometry
examples/gui_wysiwyg_editor.rs     the native shell (palette, canvas, tree, inspector, preview)
examples/mock_wysiwyg_editor.rs    the headless walkthrough (+ --coverage mode)
```

The layering is the lesson: **document → commands → interaction → shell**, each
layer a pure function of the one above until the very end. The shell translates
`UiEvent`s into interaction calls; interaction emits commands; commands mutate the
document; the shell renders the document. No layer reaches past its neighbor.

```mermaid
flowchart LR
    subgraph SHELL["1. Native Shell (gui_wysiwyg_editor.rs)"]
        UI_EV["Palette Click / Canvas Drag / Inspector Input\n(UiEvent)"]
    end

    subgraph INTERACT["2. Interaction State Machine (interaction.rs)"]
        DRAG["Tool Selection & Pointer Tracker\nDragStart -> Dragging -> DragEnd"]
    end

    subgraph CMDS["3. Command History (commands.rs)"]
        CMD["Command Execution\nInsertNode | MoveNode | UpdateProp\nUndo and Redo Stack"]
    end

    subgraph DOC["4. Document Arena (document.rs)"]
        ARENA["DesignDocument Arena\nValidated Schema & Node Graph"]
        CODE_GEN["Code Generator\nEmits Runnable Rust Source"]
        ARENA --> CODE_GEN
    end

    UI_EV --> DRAG
    DRAG --> CMD
    CMD --> ARENA
    ARENA -.->|sync preview| SHELL
```
*Figure 32.2: The WYSIWYG Builder Layered Pipeline: unidirectional flow from native UI interactions through command history and document arena to Rust code generation.*

## The document: nodes, invariants, versioning

`DesignDocument` holds a flat arena of nodes with parent references — a tree you can
iterate without recursive structure fights:

```rust
pub struct DesignDocument {
    pub schema: String,          // format identifier
    pub version: u32,            // schema version gate
    pub window: WindowProps,     // title, dimensions
    pub nodes: Vec<DesignNode>,  // arena: id, kind, parent, props, geometry
    next_node_id: u64,           // id minting (checked against crafted duplicates)
}
```

Invariants are checked before anything is trusted (on load and on structural edits):
the schema/version gate; window title and dimension bounds; a node-count cap (10k);
unique non-zero ids; exactly one parentless `Window`; parent existence plus a cycle
walk; unique z per sibling group. Field-level validation produces **path-addressed
errors** ("`nodes[3].props.label`: expected string") — the format an editor UI can
point at. The autosave work later earned one of these invariants its own regression
test: two palette placements used to share `z: 0`, so saving any multi-placement
design failed validation until placement started assigning the next sibling order.

The JSON layer (`json.rs`) mirrors the model with camelCase serde and
`deny_unknown_fields`, maps `WidgetKind` by exact variant name, and on load:
parses, gates the version, rebuilds `next_node_id` (so ids minted after a load can
never collide with loaded ones), then runs structural + per-node validation. Save
validates *first*, then pretty-prints — **a file that cannot load is never written.**

## Commands: the undo engine

Every edit is a `Command` value with `apply`/`invert`, and the history is a stack of
them with rules that took real review to get right:

- **Invertibility is a property of the pair**, including subtree operations: removing
  a node inverts to *restoring that subtree in place* (order and parents intact), not
  to re-creating an empty node. (A red test about exactly this — `add_remove_round_trip_and_subtree_removal` —
  is part of this project's public history; the fix entrenched the semantic.)
- **History is capped (200)**; when the cap trips, the oldest command is discarded —
  the standard, predictable contract.
- **Redo truncates on a new edit** (no branching history), and the shell disables
  the Redo affordance accordingly.
- **Gestures coalesce.** A drag-move of one node is *one* command on release, not one
  per pointer event; the same for resizes. Without coalescing, a two-second drag
  buries the user's last real edit under a thousand history entries — the identical
  rule the paint case study needed (Chapter 30), which is why the project records it
  as a pattern rather than an implementation detail.

## Interaction: the state machine

`interaction.rs` is a five-state machine: `idle → armed → selected → drag-move →
drag-resize` (returning to selected/idle). Two numerical rules define its feel, both
tested:

- **A 3 px threshold** before an armed press becomes a drag — clicks stay clicks even
  with a shaky hand.
- **8 px snapping** rounds dragged/resized geometry to a grid while dragging (with
  the snap visibly applied in the preview), so layouts come out tidy without a
  second alignment step.

The canvas events (Chapter 14) drive it: `PointerDown` hit-tests the scene via the
document's `hit_test` (topmost node by z), decides arm-or-select, and starts a drag
if a handle was hit. Because the machine is pure (state + event → state + optional
command), every transition and threshold has a unit test — including two red-test
histories around snap rounding that the repository documents (`B-056`'s claim lists
them by name; fixing them was part of the row).

## The shell

`gui_wysiwyg_editor` (and its Mock twin) assembles the standard four-pane editor:

- **Palette** — a grouped `DataList`; choosing an entry *arms* a widget kind
  (visual affordance included). The palette's groupings come from the same widget
  vocabulary the library exports — the palette offers exactly what it can design.
- **Canvas** — the retained scene from the design document: a grid of dots, node
  frames and labels, the selection highlight, and eight resize handles, re-rendered
  on every document change (dirty-guarded). The canvas code is thick with policy
  (z-order, handle math) and thin with mechanism — exactly the split the canvas API
  intended.
- **Inspector** — per-field controls generated from the design's property table
  (§3.3), one `Ui` setter call per committed field edit, each wrapped in a coalesced
  command. The pattern to steal: *field editors produce commands, never direct
  document mutation* — otherwise undo, validation, and live preview each get a
  private back door.
- **Tree** — the node hierarchy as an indented `TreeView` (Chapter 13's first cut,
  used exactly as designed), selection synced bidirectionally with canvas selection.
- **Preview** — a live window rendered from the document via
  `preview::apply_preview`, so what you design is what the runtime builds — the
  editor's own acceptance test, sitting in the UI.
- **Resilience** — a versioned autosave journal (`journal.rs`) in the app-data
  folder records every committed state: atomic temp-file-plus-rename writes keep a
  last-good backup, commits coalesce behind a debounce while a gesture runs, and the
  shell force-flushes whenever the interaction machine goes idle — so a kill never
  loses a committed edit. Launch inspects the journal and offers **Recover /
  Discard / Later**; a journal written by a newer version is refused untouched; and
  New, Open, and Exit ask through a confirm dialog before discarding unsaved work.

## Responsive reflow: the decoupled layout module

Desktop visual designers demand flexible multi-pane environments. The builder's left pane stacks three distinct collection controls within a single column:
1. **Palette** (`DataList`): The catalog of available widget kinds.
2. **Widget Tree** (`DataList`): The hierarchical outline of the document's instantiated nodes.
3. **Recent Designs** (`DataList`): Pointers to recent templates and design files.

In early revisions of complex application shells, placing multiple collection controls into a single native container caused subtle, cross-platform visual collision bugs. Native container implementations on Win32, GTK4, and AppKit make different assumptions about parent scroll boundaries, child frame origins, and automatic layout passes. Statically hardcoding pixel heights or relying on loose vertical flow led to controls overlapping each other's headers, clipping bottom items, or failing to expand when the user maximized the window.

To eliminate this fragility and keep platform work in the library rather than scattered across example event handlers, the project decoupled left-column geometry into a dedicated layout module (`apps/native-gui-builder/src/wysiwyg/layout.rs`, B-660).

### Proportional Bounds and Non-Overlapping Math

Rather than assigning fixed pixel heights, `native_gui_builder::wysiwyg::layout` defines fixed proportional ratios that divide the available vertical container height:

<!-- sample: standalone crate=native-gui -->
```rust
// From apps/native-gui-builder/src/wysiwyg/layout.rs (B-660)
pub const PALETTE_HEIGHT_RATIO: f32 = 0.45;
pub const TREE_HEIGHT_RATIO: f32 = 0.35;
pub const RECENTS_HEIGHT_RATIO: f32 = 0.20;

pub const LEFT_COL_GAP: i32 = 6;
```

The `LeftColLayout` struct computes exact, non-overlapping bounds by reserving space for vertical gaps between panes and applying safe minimum height floors (`.max(60)` for the total available area, `.max(20)` for recents):

```rust
// From apps/native-gui-builder/src/wysiwyg/layout.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftColLayout {
    pub palette_height: i32,
    pub tree_height: i32,
    pub recents_height: i32,
    pub palette_y: i32,
    pub tree_y: i32,
    pub recents_y: i32,
}

impl LeftColLayout {
    pub fn compute(left_height: i32) -> Self {
        let total_gaps = 2 * LEFT_COL_GAP;
        let available = (left_height - total_gaps).max(60);
        let palette_h = ((available as f32) * PALETTE_HEIGHT_RATIO).round() as i32;
        let tree_h = ((available as f32) * TREE_HEIGHT_RATIO).round() as i32;
        let recents_h = (available - palette_h - tree_h).max(20);

        let palette_y = 0;
        let tree_y = palette_h + LEFT_COL_GAP;
        let recents_y = tree_y + tree_h + LEFT_COL_GAP;

        Self {
            palette_height: palette_h,
            tree_height: tree_h,
            recents_height: recents_h,
            palette_y,
            tree_y,
            recents_y,
        }
    }
}
```

The companion helper `apply_left_col_layout` binds these mathematical bounds to the native `Ui` tree:

```rust
pub fn apply_left_col_layout<B: Backend>(
    ui: &mut Ui<B>,
    left_col: WidgetId,
    palette: WidgetId,
    tree_list: WidgetId,
    recents_list: WidgetId,
    left_width: i32,
    left_height: i32,
) -> GuiResult<LeftColLayout> {
    let _ = ui.set_container_direction(left_col, ContainerDirection::Vertical);
    let _ = ui.set_container_gap(left_col, LEFT_COL_GAP);

    let layout = LeftColLayout::compute(left_height);

    ui.set_size(palette, left_width, layout.palette_height)?;
    ui.set_position(palette, 0, layout.palette_y)?;

    ui.set_size(tree_list, left_width, layout.tree_height)?;
    ui.set_position(tree_list, 0, layout.tree_y)?;

    ui.set_size(recents_list, left_width, layout.recents_height)?;
    ui.set_position(recents_list, 0, layout.recents_y)?;

    Ok(layout)
}
```

Because `palette_y`, `tree_y`, and `recents_y` derive from preceding heights
plus `LEFT_COL_GAP`, the computed list bounds do not overlap. Native allocation
and scrolling still need runtime verification; Mock geometry alone cannot
prove that a toolkit honors those bounds.

### Responsive Reflow on WindowResized

When the application window is resized by the user, the native operating system emits a resize event. In `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs`, the native event loop intercepts `UiEvent::WindowResized`:

```rust
// In examples/gui_wysiwyg_editor.rs event pump
UiEvent::WindowResized { widget_id, width, height } if widget_id == window => {
    if width > 0 && height > 0 {
        actions.push(Action::WindowResized { width, height });
    }
}
```

In the action dispatch loop, you invoke `apply_editor_layout` with the
menu-excluded content allocation. The helper reserves toolbar, notebook and
status heights before splitting the remaining width 30%/70%, with an 8px
divider. It queries `Backend::natural_size` for measured chrome and respects
`Ui::min_tabs_height`; fallback dimensions are not native-size guarantees.
GTK4 measures notebook and toolbar preferred sizes (B-746), avoiding the
footer clipping that a fixed 30px notebook budget produced.

```rust
Action::WindowResized { width, height } => {
    editor_width = width;
    editor_height = height;
    if let Err(error) = wysiwyg_editor::layout::apply_editor_layout(
        &mut ui,
        editor_widgets,
        editor_width,
        editor_height,
    ) {
        let _ = ui.set_text(status, &format!("Editor resize layout failed: {error}"));
    }
}
```

The outer column uses percent-sized, shrinking layout styles rather than a
fixed native minimum: a 600px window must not become 627px when its menu is
added. The full 720x480 design canvas stays inside a scrollable viewport;
inspector input, Apply Text and Toggle Checked remain outside it. At smaller
allocations the panes scroll instead of rescaling design coordinates.

You use the shared Ui sizing/scrolling methods and public layout tree; the
example contains no platform layout workaround. Mock regressions in
`apps/native-gui-examples/tests/dialog_layout_regression.rs` include an actual notebook page, root
growth/shrink policy and status bounds. A separate GTK4 capture verifies the
960x600 native window, complete footer and seeded preview. Win32 and Cocoa
runtime adoption evidence still requires their native hosts.

## Export as an adoption workflow

The File menu now offers Rust-source and runnable-project exports (B-713).
Both reuse the editor's document validator and parent-first preview ordering,
confirm the destination and file list, and refuse existing output rather than
overwriting it. Cancellation changes no files. Errors appear in the status
line; export does not execute commands, install dependencies or launch code.
If cleanup fails after a write/create error, the result retains the original
cause and identifies residual paths and cleanup failures (B-747), rather than
implying that rollback completed.

A generated project contains its manifest, run instructions, saved design and
a `main.rs` source file. Its `native-gui` dependency names the current checkout explicitly:
moving the project requires updating that path. Default features run the
generated tree on Mock; native commands select the host's backend feature.
`apps/native-gui-examples/tests/design_export.rs` validates save/reopen, tree/property projection,
undo/redo and errors, and compiles and runs an actual generated project.

> **Honesty.** A runnable export is not full-fidelity projection of every JSON
> field. The confirmation diagnostics identify unsupported radio grouping,
> split ratios, flex/gap/padding/margins, explicit flow geometry and non-document
> sibling stacking order. These remain in the saved JSON instead of becoming
> silent native-parity claims. The [export guide](../../docs/guides/designer-export.md)
> owns the current omissions and checkout-local workflow.

## Coverage as a generated artifact

`docs/design/wysiwyg-coverage.md` is a **generated ledger**: per-`WidgetKind` ingestion
status (palette, scene, inspector, preview, design JSON), regenerated with

```bash
cargo run --example mock_wysiwyg_editor -- --coverage
```

Drift tests keep it in sync: if a widget kind gains an ingestion path (or loses one)
without the ledger changing, the test fails. This is the repository's answer to
"documentation that quietly rots," applied to a matrix where rot is guaranteed by
design (every new `WidgetKind` changes the coverage surface). The ledger's method —
generate the status, test the generation — belongs in your toolbox too.

## The testing lesson (learned the hard way)

The builder's history contains the case study's most transferable scar (backlog
`B-056`, kept in the row's notes): four tests in the example's modules were red for a
while, but plain `cargo test` never noticed — **example-target tests are not built by
`cargo test`**, so a red suite hid in plain sight until someone ran
`cargo test --example mock_wysiwyg_editor`. The consequences are now policy:

- Lane and CI scripts run example-target tests explicitly.
- The book's pitfall catalog carries the entry (Chapter 27, #18).
- Every backtest in this repository states *which gate* sees it.

Read the row history as a case study in its own right: the fix was not "remember
harder," it was converting the class into a convention.

## Summary

- The builder is stacked in four layers: the document, the commands that change it,
  the interaction logic for clicks and drags, and the shell that shows it all. Every
  layer is plain Rust with no widgets until the shell turns events into commands.
- The document is a validated, versioned arena with a strict schema, path-addressed
  errors, and save-validates-first discipline.
- Every command can be undone, even one that deleted a whole subtree. History has a
  size cap, making a new edit after undoing throws away the redo steps, and one drag
  gesture counts as one edit instead of hundreds.
- The interaction machine is five states with tested thresholds (3 px drag, 8 px
  snap); canvas events drive it, the document's hit-test decides targets.
- The shell wires palette/canvas/tree/inspector/preview to **one document through
  commands** — field editors never mutate state directly.
- Proportional shell layout decouples left-column geometry (45% palette, 35% tree, 20% recents) into a pure module (`layout.rs`), guaranteeing zero container overlap across window resizes.
- The resilience layer journals committed edits atomically and recovers them after
  a crash; destructive actions pass a dirty guard first.
- The coverage ledger is generated and drift-tested; the example-target testing gap
  became policy after it hid a red suite.

## Try it

1. Run the twin twice: once normally (`cargo run --example mock_wysiwyg_editor`) and
   once with `-- --coverage`; diff the ledger after adding a trivial palette entry
   for an existing kind.
2. Run `cargo test --example mock_wysiwyg_editor` and read the tests' names. Pick
   the subtree-restore test and verify, by reading `commands.rs`, why its inverse is
   not "recreate the node."
3. In the inspector path, find one field editor and trace: edit → command →
   document → canvas re-render → preview update. Count the layers; then find one
   place where a direct mutation would have been tempting and note what would have
   broken (undo? validation? preview?).
4. Place two widgets, make a third edit, then kill the editor process without
   saving and relaunch it: the recovery prompt offers the committed state back.
   Read `journal.rs` and explain why the at-rest flush — not the debounce — is what
   makes the zero-loss claim true.
5. Run `cargo test --test dialog_layout_regression` to see how the proportional left-column layout math handles edge cases (such as constrained vertical heights) and prevents overlapping bounding boxes without requiring an active display server.

*Sources:* `docs/design/wysiwyg-editor-design.md`, `docs/design/wysiwyg-coverage.md`,
`apps/native-gui-builder/src/wysiwyg/*` (including `layout.rs`), `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs`,
`apps/native-gui-examples/examples/mock_wysiwyg_editor.rs`, `apps/native-gui-examples/tests/dialog_layout_regression.rs`, `docs/backlog.md` (`B-029`, `B-054`…`B-060`, `B-294`, `B-660`).

**Next:** [Chapter 33 — Migrating from Webview Shells and Toolkits](ch-33-migrating-from-webviews.md) →
