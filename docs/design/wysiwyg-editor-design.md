# WYSIWYG Editor Detailed Design

Targets `docs/prds/prd-core.md` (GH-035), roadmap `M16`, backlog `B-029`. Library additions described here must land doc-first (design/reference docs updated alongside Mock + GTK + Win32 parity) before example code consumes them.

> **Historical note:** this file remains the v1 design baseline; long-range post-v1 feature ideas live in the maintainer planning docs.

## Design revisions

- r1 (draft): two-renderer approach — a full native live preview plus a software canvas for editing. Rejected: two coordinate/state systems to keep in sync, and no testable surface for the editing view.
- r2: single retained scene rendered to a library-provided `Canvas` widget; hit-testing moved into the editor core. Raised new issues: no pointer/keyboard events exist in the library, and `WidgetSpec` is not serde-serializable.
- r3 (this document): absolute-position editing with an optional flex/grid flow mode measured through the library's own `compute_layout`; explicit library additions (Canvas, pointer/keyboard events, `remove_widget`/`reparent`, serde derives on metadata enums); undo/redo command model with gesture coalescing; re-sequenced M16 sub-milestones and revised Phase 3 estimate.
- r4: deepened every area — drag-threshold rules, per-widget inspector field mapping, node model invariants, command coalescing and history, complete JSON schema with validation errors and migrations, editor event wiring with scene throttling, accessibility contract, performance bounds, a scripted mock scenario, and expanded risks and open questions.
- r5 (this document): two polish passes — reordered the Canvas API sketch and merged duplicate Mock bullets, added the JSON `props` camelCase convention and the flow-layout schema row, and re-checked all cross-references after renumbering.
- r6: autosave journal and crash recovery (§4.11) — versioned journal envelope under `app_data_dir`, atomic tmp+rename writes with a last-good backup, at-rest flushing so committed edits are never lost to a kill, the launch recovery prompt, and the dirty guard on New/Open/Exit.

## 1. Overview and goals

The WYSIWYG editor is a flagship example application for Native GUI: a local desktop tool, built with the library itself, that lets developers compose widgets visually (originally designed around the 26-widget catalog; see [wysiwyg-coverage.md](wysiwyg-coverage.md) for the current 34-kind coverage ledger), edit every `WidgetSpec` and layout property through a property inspector, and save the result as a versioned JSON document that round-trips back into application code.

Goals:

- Compose, inspect, and edit complete widget graphs visually without writing code.
- Save designs as versioned JSON and reload them losslessly.
- Preview designs with genuine native controls through the real backend.
- Keep every editing operation testable headlessly through the Mock backend.
- Discover library gaps and deliver them doc-first with Mock + GTK + Win32 parity.

Non-goals for v1:

- No Rust source-code generation (recommended for v2).
- No custom-drawn replacement widget set; the canvas shows wireframe mockups only, and real fidelity comes from the live preview.
- No cloud or web-hosted component; the editor is a local desktop app.

## 2. Guiding principles

1. Platform work lives in the library. Drawing surfaces and pointer/keyboard input are library capabilities with Mock + GTK + Win32 parity, never example-local workarounds.
2. The editor example may only use the shared `Ui`/`Backend` API and the backend-agnostic core in `apps/native-gui-examples/examples/common/`.
3. The design model is the single source of truth; the scene, the preview, and the JSON file are projections of it.
4. Doc-first: each library addition is documented in `docs/reference/` / `docs/design/` before implementation, with paired `gui_`/`mock_` examples.
5. Headless-first: every editing operation is a pure function of `(DesignDocument, Command) -> DesignDocument` and must be unit-testable without a display.

## 3. User experience

### 3.1 Window layout

- Menu bar and toolbar: run preview, zoom in/out/reset, snap and grid toggles, undo/redo.
- Left pane: widget palette, a `DataList` of the placeable `WidgetKind` values grouped by category (originally 25 kinds—all 26 initial kinds except `Window`, the document root; see [wysiwyg-coverage.md](wysiwyg-coverage.md) for the current 34-kind ledger). Clicking arms a kind; clicking the canvas places it. Dialog widgets and `VulkanCanvas` are placeable and render as button/hatched glyph placeholders; their real behavior shows only in the live preview.
- Center pane: the design canvas, a library `Canvas` widget showing the wireframe scene with grid dots, snap guides, selection frame, and resize handles.
- Right pane: property inspector built from library widgets (`TextInput`, `Checkbox`, `ComboBox`, `SpinBox`, `Slider`), context-aware for the selected widget's editable fields.
- Bottom pane: widget tree (`DataList` with indentation in v1; migrates to `TreeView` when `set_tree_items` lands, shared with the file-manager PRD) and a status bar with zoom level, document state, and canvas size.
- Live preview: a separate native window opened via View > Run preview, rendered by the real backend from the same design model.

### 3.2 Core editing interactions

- Add: arm a kind in the palette, then click the canvas to place a default-sized widget at the click point (snapped).
- Select: click selects the topmost widget at the point; Shift+click extends multi-select; Escape clears selection.
- Move: drag the body; snapping to the 8 px grid, container edges and centers, and sibling edges; arrow keys nudge by 1 px (Shift = 8 px).
- Resize: eight handles with per-kind minimum sizes; aspect lock for `Image` is v2.
- Reparent: v1 uses cut/paste plus tree-reorder actions; drag-onto-container highlighting arrives with M13 drag-and-drop in v2.
- Delete, cut, copy, paste, duplicate: paste and duplicate assign fresh stable node IDs.
- Undo/redo: full gesture history capped at 200 entries; move and resize gestures coalesce into single commands.
- Drag threshold: pointer moves under 3 px count as clicks; beyond that the gesture becomes a move or resize.

### 3.3 Property editing

The inspector edits every meaningful `WidgetSpec` field for the selected widget. Invalid values (for example `min > max`) are rejected inline with the same error semantics as the library (`GuiError`).

| Field | Applies to | Inspector control | Validation |
|---|---|---|---|
| text | `Window`, `Label`, `Button`, `TextInput`, `TextArea`, `GroupBox`, `Checkbox`, `RadioButton`, `LinkLabel`, `FileChooserDialog`, `AlertDialog` | `TextInput` (`TextArea` for `TextArea`) | free text |
| checked | `Checkbox`, `RadioButton` | `Checkbox` | boolean |
| range | `Slider`, `SpinBox` | two `SpinBox` (min, max) | min <= max |
| step | `Slider`, `SpinBox` | `SpinBox` | > 0 |
| value | `Slider`, `SpinBox`, `ProgressBar` | `SpinBox` | within range when set |
| group name | `RadioButton` | `TextInput` | free text |
| tab items | `Tabs` | `TextInput`, comma-separated in v1 | at least one item |
| selected index | `Tabs`, `ComboBox`, `DataList` | `SpinBox` | within item count |
| data list items | `DataList`, `ListView` | `TextArea`, one item per line | any lines |
| data grid rows | `DataGrid` | `TextArea`, tab-separated cells per line | rectangular rows |
| image source | `Image` | `TextInput` | path or URI |
| date value | `DatePicker` | `TextInput` | `YYYY-MM-DD` |
| link URL | `LinkLabel` | `TextInput` | URL shape |
| split ratio | `SplitPane` | `Slider` 0–100 | clamped |
| background color | any widget | three `SpinBox` (r/g/b) or palette `ComboBox` | 0–255 each |
| container direction | `Container`, `GroupBox`, `SplitPane` | `ComboBox` (vertical/horizontal) | one of the two |
| container scroll | `Container`, `GroupBox`, `SplitPane` | two `Checkbox` (vertical, horizontal) | boolean |
| size | any widget | two `SpinBox` (width, height) | > 0 logical px |
| position | any widget | two `SpinBox` (x, y) | >= 0 logical px |

For multi-select, the inspector shows only fields common to all selected nodes, and edits apply to all of them as one `SetProp` command per node.

### 3.4 Live preview

Run preview builds a real `Ui<B>` with the editor's own backend type (GTK on Linux, Win32 on Windows), applies the design model through `create`, `set_*`, and `attach`, and shows the window. The preview stays in sync with the model on demand; auto-refresh on every edit is v2. Closing the preview window returns control to the editor via the existing `WindowClosed` event.

### 3.5 Save, open, and export

Files use the `.native-gui-design.json` extension with the versioned schema in section 4.6. Open validates the schema and reports field-level errors in a dialog. Export emits the same JSON; importing into app code is demonstrated with a code snippet in the tutorial. Committed edits are additionally protected by the autosave journal (§4.11): if the editor is killed without saving, the next launch offers to recover them, and New/Open/Exit ask before discarding unsaved work.

The editor's **Edit → Preferences…** window contains the opt-in local AI assistant
settings: enable/disable, Ollama/vLLM/Custom provider, editable `http://` base URL,
model, and optional API key. OK validates and saves to
`<app-data>/native-gui/wysiwyg-editor/ai-chat.json`; Cancel discards changes. The
assistant is disabled by default (including older settings without an enable
flag). Enabling shows a transcript, prompt, Send, Stop, and Configure controls;
saving settings never sends a request. Disabling cancels the active turn and
hides the panel. Keys are stored locally as plain text (owner-only permissions
on Unix), not in the design file.

The assistant streams from a local OpenAI-compatible chat-completions endpoint
and can inspect or edit only the open in-memory design. Edits pass through the
normal undo/redo, preview, and autosave paths. Stop or changing documents cancels
the current turn. This is independent of MCP: no MCP configuration or server is
changed. HTTPS/TLS and HTTP redirects are not supported; start a local Ollama or
vLLM server and choose a model it has installed before sending a prompt.

## 4. Architecture

### 4.1 Package layout

- `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs` — thin native entry point.
- `apps/native-gui-examples/examples/mock_wysiwyg_editor.rs` — headless entry point that runs a built-in editing scenario against `MockBackend`.
- `apps/native-gui-builder/src/wysiwyg/` — the backend-agnostic core: `mod.rs`, `document.rs`, `commands.rs`, `scene.rs`, `interaction.rs`, `json.rs`, `preview.rs`.

The core never touches native handles or the UI thread; it transforms `DesignDocument` into `CanvasScene` primitives and preview operation lists, and is fully testable headlessly.

### 4.2 Document model (`document.rs`)

```rust
pub struct DesignDocument {
    pub schema: String,               // "native-gui-design"
    pub version: u32,                 // 1
    pub window: WindowProps,
    pub nodes: Vec<DesignNode>,
    pub next_node_id: u64,
}

pub struct WindowProps {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub background: Option<Color>,
}

pub struct DesignNode {
    pub id: NodeId,                   // document-local u64, never a WidgetId
    pub kind: WidgetKind,
    pub parent: Option<NodeId>,
    pub props: NodeProps,
    pub layout: LayoutProps,
    pub z: u32,                       // stacking order for overlapping absolute nodes
}

pub enum LayoutProps {
    Absolute { x: i32, y: i32, width: i32, height: i32 },
    Flow {                             // flex/grid flow inside a container
        flex_direction: Option<ContainerDirection>,
        flex_grow: f32,
        gap: (f32, f32),
        padding: f32,
        margin: f32,
    },
}
```

`NodeId` values are stable within a document and survive copy/paste (fresh IDs are minted), so undo history and selections never alias `WidgetId` values that the preview `Ui` owns. `NodeProps` mirrors the editable `WidgetSpec` fields.

```rust
pub struct NodeProps {
    pub text: Option<String>,
    pub checked: Option<bool>,
    pub range: Option<(i32, i32)>,
    pub step: Option<i32>,
    pub value: Option<i32>,
    pub group_name: Option<String>,
    pub tab_items: Vec<String>,
    pub selected_index: Option<usize>,
    pub data_list_items: Vec<String>,
    pub data_grid_rows: Vec<Vec<String>>,
    pub image_source: Option<String>,
    pub date_value: Option<String>,
    pub link_url: Option<String>,
    pub split_ratio: Option<u8>,
    pub background_color: Option<Color>,
    pub container_direction: Option<ContainerDirection>,
    pub container_scroll_vertical: bool,
    pub container_scroll_horizontal: bool,
}
```

Model invariants, checked on load and before every command applies: exactly one `Window` node with no parent; every other node has a parent; no cycles; every `NodeProps` field may only be set on widget kinds that accept it (mirroring the library's kind guards); `z` values are unique within each sibling group.

### 4.3 Measuring flow layouts with the library

Absolute mode is authoritative for canvas rectangles. For flow mode, the editor builds a scratch `Ui<MockBackend>`, applies the node subtree, calls `set_layout_root` and `compute_layout`, and reads the computed rectangles back from the widget specs — the library's layout engine does the measurement, so the editor canvas and the live preview can never disagree. An Arrange action converts a selected container's absolutely positioned children into flow styles.

### 4.4 Scene rendering (`scene.rs`)

`scene.rs` projects the model into a `CanvasScene`:

- Widget frames: filled/outlined rectangles with the widget title or value as a text primitive; placeholder glyphs for `Image`, `DatePicker`, `VulkanCanvas` (hatched), and dialog widgets (button glyph).
- Containers: dashed outlines with direction arrows.
- Selection: accent-colored frame plus eight handles; multi-select shows per-node frames.
- Guides: snap lines at grid, container, and sibling alignment positions; grid dots at the configured spacing.
- Zoom and pan are applied in scene coordinates; `interaction.rs` inverts them when mapping canvas pointer events back to model coordinates.

### 4.5 Interaction state machine (`interaction.rs`, `commands.rs`)

- States: `Idle`, `Armed(kind)`, `Placing`, `Selecting`, `Moving`, `Resizing`.
- Pointer capture: once a canvas receives `PointerDown`, the backend keeps delivering `PointerMove` to that canvas until `PointerUp`, even outside its bounds.
- Hit-testing picks the topmost node by `z`, then tree depth; it is pure geometry over the current rects and runs in the core.
- Commands:

```rust
pub enum EditorCommand {
    AddNode { nodes: Vec<DesignNode>, index: usize },
    RemoveNode { nodes: Vec<DesignNode>, index: usize },
    MoveNode { id: NodeId, from: (i32, i32), to: (i32, i32) },
    ResizeNode { id: NodeId, from: Rect, to: Rect },
    SetProp { id: NodeId, field: PropField, old: Option<PropValue>, new: Option<PropValue> },
    ReparentNode { id: NodeId, old_parent: Option<NodeId>, new_parent: Option<NodeId>, old_z: u32, new_z: u32 },
    ReorderZ { id: NodeId, old_z: u32, new_z: u32 },
}
```

- `apply` and `invert` mirror each other exactly; `invert` is `apply` over the swapped fields. `AddNode`/`RemoveNode` carry the contiguous node snapshot as `nodes` (root first, document order) plus its `index` in `DesignDocument::nodes`, so undo restores exactly the subtree `remove_subtree` returned; sibling stacking order is the node's `z`.
- Coalescing: consecutive `MoveNode` or `ResizeNode` for the same node inside one gesture collapse into one command (`from` of the first, `to` of the last), so one undo restores the pre-gesture state.
- History: 200 entries, dropping the oldest; a new command after undo truncates the redo tail.
- Cap derivation: 200 entries bounds worst-case undo memory — a `RemoveNode` payload is a full subtree, so at 10,000 nodes and roughly 1 KB per node the ceiling is about 200 MB; typical documents (~100 nodes) stay far below it and get effectively unlimited history.

### 4.6 JSON format (`json.rs`)

```json
{
  "schema": "native-gui-design",
  "version": 1,
  "window": { "title": "Sign in", "width": 480, "height": 360 },
  "nodes": [
    { "id": 1, "kind": "Container", "parent": null,
      "props": { "containerDirection": "vertical" },
      "layout": { "absolute": { "x": 0, "y": 0, "width": 480, "height": 360 } },
      "z": 0 },
    { "id": 2, "kind": "Label", "parent": 1,
      "props": { "text": "Username" },
      "layout": { "absolute": { "x": 16, "y": 16, "width": 120, "height": 24 } },
      "z": 0 }
  ]
}
```

Unknown fields and kinds produce errors that name the JSON path; `version` enables forward-compatible migrations.

| Field | JSON type | Validation |
|---|---|---|
| `schema` | string | must equal `native-gui-design` |
| `version` | u32 | 1 for this milestone |
| `window.title` | string | non-empty, <= 256 characters |
| `window.width` / `window.height` | u32 | 1..=16384 |
| `nodes[]` | array | <= 10,000 entries |
| `node.id` | u64 | unique, non-zero |
| `node.kind` | string | exact `WidgetKind` variant name (for example `TextInput`, `VulkanCanvas`) |
| `node.parent` | u64 or null | existing node id; null only for the `Window` |
| `node.props.*` | per-kind optionals | same kind guards as the library |
| `node.layout.absolute.*` | i32 | width/height > 0 |
| `node.layout.flow.*` | per field | `flex_grow` >= 0; `gap`, `padding`, `margin` >= 0 |
| `node.z` | u32 | unique within the sibling group |

`props` keys use camelCase JSON names (for example `containerDirection`, `splitRatio`); the mapping between those names and `NodeProps` is defined once in `json.rs`.

Validation errors use one shape:

```json
{ "error": { "path": "nodes[3].props.range", "message": "min must be <= max" } }
```

Migrations run sequentially from the file's version to the current one; files with a newer, unknown version are refused with a clear dialog rather than opened lossily.

### 4.7 Preview pipeline (`preview.rs`)

`preview.rs` lowers a `DesignDocument` into an ordered operation list (`create` windows and widgets, apply `set_*` properties, `attach` children, `show` the window) applied to a `Ui<B>`. The editor owns a preview `Ui` with the same backend type it runs on; on the headless mock example, the same operation list is applied to `Ui<MockBackend>` and asserted instead of shown.

### 4.8 Editor event wiring

The editor shell owns two `Ui` instances of the same backend type: the editor `Ui` (shell) and the preview `Ui` (design). One `poll_event` loop dispatches events to either instance by `WidgetId`.

- Canvas `PointerDown` enters the interaction state machine; `PointerMove` drives hover and the active gesture; `PointerUp` commits the command.
- Inspector widgets emit `TextChanged`, `ValueChanged`, and `Toggled`; each maps to a `SetProp` command, coalesced per field while it stays focused.
- Scene rebuilds are dirty-flagged: edits mark the document dirty, and the scene is rebuilt once per frame tick (at most 60 Hz) only when dirty, so a drag never triggers per-event scene churn.

### 4.9 Accessibility of the editor itself

- Pane tab order: menu, toolbar, palette, canvas, inspector, tree, status bar.
- Keyboard-only editing: arrow keys move the selection, Shift+arrow resizes from a corner, Tab and Shift+Tab cycle selection in tree order, F2 focuses the selected widget's text field, Delete removes the selection.
- Every pane carries assistive labels; the canvas announces the focused node kind and rectangle.
- The editor is reviewed against the M7 accessibility acceptance criteria together with the library's own accessibility work.

### 4.10 Performance bounds

- Documents cap at 10,000 nodes; scene rebuilds run at most 60 Hz behind the dirty flag; `PointerMove` events are coalesced per frame tick.
- Text primitives use a single font cache; above 5,000 primitives the grid-dot overlay switches off automatically.
- Preview refresh is a full rebuild on Run; per-edit diffing (only `set_*` for changed nodes) is v2.

### 4.11 Autosave journal and recovery (`journal.rs`, PLAN-003 / B-294)

Every committed edit is protected against a kill or crash by a versioned journal stored next to the design file under `Ui::app_data_dir()` (`native-gui/wysiwyg-editor/autosave.native-gui-journal.json`).

```json
{
  "schema": "native-gui-design-journal",
  "version": 1,
  "checkpoint": 7,
  "designPath": "…/design.native-gui-design.json",
  "document": { "schema": "native-gui-design", "version": 1, "window": { … }, "nodes": [ … ] }
}
```

| Rule | Behavior |
|---|---|
| `schema` / `version` | must equal `native-gui-design-journal` / `1`; a newer version is refused and never overwritten (an older build cannot destroy newer recovery data; the embedded design version is gated by §4.6) |
| `checkpoint` | committed-edit counter at snapshot time; the shell's own counter drives the dirty guard and is preserved across recovery |
| `designPath` | where the design was last saved from (`null` = never saved); recovery metadata only, the journal itself is never a save target |
| `document` | the exact §4.6 payload, re-validated on read; an invalid embedded design counts as corruption |
| Atomicity | write to `*.tmp` in the same folder, move the previous journal to `*.bak`, then rename into place — a reader sees the old or the new file, never a torn one |
| Last-good copy | an unreadable current file falls back to `*.bak`, flagged `from_backup` in the recovery prompt |
| Debounce | commits mark the journal dirty; while a gesture is active writes coalesce (`DEFAULT_DEBOUNCE_MS` = 1500), and the shell force-flushes whenever the interaction machine is idle, on `Save`, and on exit — so committed edits are on disk before the editor goes quiet |
| Clearing | a successful save or load and the explicit Discard action remove the journal; `reset` journals the fresh document as unsaved work |
| Recovery UX | on launch the shell inspects the journal: recoverable state opens a prompt (Recover / Discard / Later — Later keeps the file and asks again next launch), a newer version is reported in the status line and left untouched |
| Dirty guard | New, Open, and Exit ask through `Ui::show_confirm_dialog` when committed edits are unsaved; declining keeps the current design |

Validation interacts with the document invariants at save/journal time; a regression this exposed — two sibling placements sharing `z: 0`, which made every save of a multi-placement design fail — is fixed by assigning the next sibling stacking order at placement (`DesignDocument::next_z`).

## 5. Library additions (doc-first, Mock + GTK + Win32 parity)

### 5.1 Canvas widget

- `WidgetKind::Canvas` plus `Ui::set_canvas_scene(widget_id, &CanvasScene)` and `Backend::set_canvas_scene`.
- `CanvasPrimitive::{ Rect { rect, fill, stroke, stroke_width }, Line { from, to, color, width }, Text { pos, text, color, size }, Image { rect, source } }`.

```rust
pub struct CanvasScene {
    pub primitives: Vec<CanvasPrimitive>,
    pub logical_width: f32,
    pub logical_height: f32,
}
```

- Coordinates are logical px with a top-left origin; backends multiply by the device scale factor for DPI-correct rendering.
- Mock stores the last scene; `MockBackend::last_canvas_scene(&self) -> Option<&CanvasScene>` exposes it for L3 snapshot assertions without pixels.
- GTK renders via a `GtkDrawingArea` draw callback (cairo); Win32 uses a custom-drawn child window class with a double-buffered `WM_PAINT` (GDI); macOS later via an `NSView` `drawRect` override.
- Kind guards: `set_canvas_scene` returns `GuiError::UnsupportedWidget` for non-canvas widgets.

### 5.2 Pointer and keyboard events

```rust
UiEvent::PointerDown { widget_id, x: f32, y: f32, button: u8 },
UiEvent::PointerMove { widget_id, x: f32, y: f32 },
UiEvent::PointerUp   { widget_id, x: f32, y: f32, button: u8 },
UiEvent::KeyDown     { widget_id, key: String, ctrl: bool, shift: bool, alt: bool },
UiEvent::KeyUp       { widget_id, key: String, ctrl: bool, shift: bool, alt: bool },
```

- Delivered only for `Canvas` widgets in v1, with pointer capture from down to up.
- GTK: `GtkEventControllerMotion`, `GtkGestureClick`, and `GtkEventControllerKey` on a focused drawing area. Win32: subclassed window proc for `WM_LBUTTONDOWN`/`WM_MOUSEMOVE`/`WM_LBUTTONUP`/`WM_KEYDOWN`/`WM_KEYUP` with `SetCapture` until up.
- Mock gains injection helpers (`mock_send_pointer_event`, `mock_send_key_event`) so interaction tests run headlessly.
- These events are also the foundation for M13 drag-and-drop and the file-manager PRD's context-menu needs, so they must be designed generically, not editor-specifically.

### 5.3 Graph mutation

- `Ui::remove_widget(widget_id)` (shipped as `Ui::remove(widget_id)`) destroys the native control and drops the spec (no removal API exists today).
- `Ui::reparent(widget_id, new_parent)` detaches and re-attaches a child (today only `attach` exists, with no detach).
- Both repeat backend kind guards and are covered in `crates/native-gui/tests/functional_flow.rs`.

### 5.4 Metadata serde derives

- Derive `Serialize`/`Deserialize` on `WidgetKind`, `ContainerDirection`, `AlertLevel`, and `Color` so the editor JSON reuses canonical library types; `WidgetSpec` itself stays non-serde (the editor owns its document schema).

## 6. Testing strategy

- L0 unit tests: document, command apply/invert, hit-testing geometry, JSON round-trip and schema errors.
- L1 mock editor scenario: a scripted editing session (place, move, resize, property edit, undo) asserted through scene primitives.
- L2 functional flow: the preview pipeline applied to `Ui<MockBackend>` asserts `widget_count()`, specs, and parent-child structure.
- L3 snapshots: golden `CanvasScene` files catch accidental rendering-model changes; this also seeds the M10 visual regression harness.
- L4 manual: `gui_wysiwyg_editor` on GTK and Win32, with captures landing in the [Screenshot Gallery](../screenshot-gallery.md).
- CI: `cargo check --examples` with default features keeps both editor examples compiling.

### 6.1 Scripted mock scenario (L1)

`mock_wysiwyg_editor` runs this script, asserts every step, and prints a pass line:

1. New document (480x360, title "Sign in").
2. Arm `Label` and place at (16,16): the document gains one label node and the scene contains one text primitive.
3. Select the label and `SetProp text = "Username"`: the scene text primitive updates.
4. Arm `TextInput` and place at (140,16) sized (220,24).
5. Drag the label from (16,16) to (24,24): history holds exactly one coalesced `MoveNode`.
6. Undo returns the label to (16,16); redo re-applies the move.
7. JSON round-trip: serialize, parse, and compare documents; the golden file `mock_wysiwyg_editor.golden.json` matches byte-for-byte.
8. Preview pipeline on `Ui<MockBackend>`: `widget_count()` and parent-child specs match the design model.
9. Schema error case: a file setting `props.range` on a `Label` yields `SchemaError { path: "nodes[1].props.range", message }`.

L0 unit tests additionally prove `apply` then `invert` is the identity for every command, and that hit-testing respects `z` order then tree depth.

## 7. Sequencing (refines PRD Phase 3)

- M16.1 library foundations (Canvas, pointer/keyboard events, `remove_widget`/`reparent`, serde derives), about 3 weeks.
  - Key deliverables: `gui_widget_canvas` + `mock_widget_canvas` example pair, functional flow tests, roadmap doc updates.
- M16.2 editor core (document, commands, scene, interaction, JSON), about 3 weeks.
  - Key deliverables: headless editing scenario passing in `mock_wysiwyg_editor`, JSON golden files.
- M16.3 editor shell (palette, inspector, tree, menus, zoom/pan), about 2 weeks.
  - Key deliverables: native editor on GTK and Win32 with the full interaction set.
- M16.4 live preview and polish, about 2 weeks.
  - Key deliverables: native preview window, snap/grid settings UI, status bar, docs and screenshots.
- Total about 10 weeks. Recommend pulling M10 (visual regression) immediately after M16.1 so snapshots cover the canvas from the start. `docs/prds/prd-core.md` Phase 3 now reads about 12 weeks; treat 12–14 weeks as the planning buffer.
- Dependencies: the bottom pane's `TreeView` upgrade waits on `set_tree_items` from the file-manager PRD, and drag-onto-container reparenting waits on M13 drag-and-drop. Both are v2 upgrades, not v1 blockers.

## 8. Risks and mitigations

- Text metric differences between cairo and GDI: use one font and fixed-size text primitives without wrapping in v1.
- Flicker in the custom-drawn Win32 canvas: double-buffered `WM_PAINT`.
- Event model growth affecting every backend: scope new events to `Canvas` only; keep `UiEvent` additions purely additive.
- Multi-window preview unsupported on some backend: verify early; fallback is a View mode that swaps the editor window's content for the preview.
- Scope creep: the section 3 interaction list is the v1 contract; everything else is explicitly marked v2.
- DPI scale differences across backends: one logical px convention multiplied by device scale; verify on a 2x display during L4.
- Pointer event floods from high-rate input devices: coalesce `PointerMove` per frame tick in the shell, never per event.
- Win32 custom window class lifecycle: register the canvas class once per process and clean up on `WM_DESTROY`.
- GTK canvas focus loss: enable focus on the drawing area and grab it on click so `KeyDown`/`KeyUp` keep flowing.
- Schema evolution breaking old files: the `version` field plus sequential migrations (section 4.6); never open a newer version lossily.

## 9. Open questions

- Should Rust code generation export ship in v2 behind a feature flag? (recommended: yes, v2)
- Should the editor support multiple documents in tabs? (recommended: v2)
- Should the editor be promoted to its own workspace crate? (recommended: no, keep the example pair per repo conventions)
- Should pointer/keyboard events also fire for `VulkanCanvas`? (recommended: v2, as part of the M13 drag-and-drop work)
- Where do per-kind default widget sizes live? (recommended: a fixed table in `document.rs`, tunable later without schema changes)
- Should the editor UI be localizable through the M6 locale APIs once they land? (recommended: yes, as a follow-up)
- Where are recent files and editor settings persisted? (recommended: the OS config directory, v2)
- How does a design containing `VulkanCanvas` preview? (recommended: hatched placeholder on canvas and in preview in v1; real surface passthrough is v2)
