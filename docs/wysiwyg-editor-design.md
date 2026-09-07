# WYSIWYG Editor Detailed Design

Targets `prd.md` (GH-035), roadmap `M16`, backlog `B-011`. Library additions described here must land doc-first in `docs/widget-expansion-roadmap.md` with Mock + GTK + Win32 parity before example code consumes them.

## Design revisions

- r1 (draft): two-renderer approach — a full native live preview plus a software canvas for editing. Rejected: two coordinate/state systems to keep in sync, and no testable surface for the editing view.
- r2: single retained scene rendered to a library-provided `Canvas` widget; hit-testing moved into the editor core. Raised new issues: no pointer/keyboard events exist in the library, and `WidgetSpec` is not serde-serializable.
- r3 (this document): absolute-position editing with an optional taffy flow mode measured through the library's own `compute_layout`; explicit library additions (Canvas, pointer/keyboard events, `remove_widget`/`reparent`, serde derives on metadata enums); undo/redo command model with gesture coalescing; re-sequenced M16 sub-milestones and revised Phase 3 estimate.

## 1. Overview and goals

The WYSIWYG editor is a flagship example application for native-gui-rs: a local desktop tool, built with the library itself, that lets developers compose any of the 26 widgets visually, edit every `WidgetSpec` and layout property through a property inspector, and save the result as a versioned JSON document that round-trips back into application code.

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
2. The editor example may only use the shared `Ui`/`Backend` API and the backend-agnostic core in `examples/common/`.
3. The design model is the single source of truth; the scene, the preview, and the JSON file are projections of it.
4. Doc-first: each library addition is specified in `docs/widget-expansion-roadmap.md` before implementation, with paired `gui_`/`mock_` examples.
5. Headless-first: every editing operation is a pure function of `(DesignDocument, Command) -> DesignDocument` and must be unit-testable without a display.

## 3. User experience

### 3.1 Window layout

- Menu bar and toolbar: run preview, zoom in/out/reset, snap and grid toggles, undo/redo.
- Left pane: widget palette, a `DataList` of the 26 `WidgetKind` values grouped by category. Clicking arms a kind; clicking the canvas places it.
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

### 3.3 Property editing

The inspector edits every meaningful `WidgetSpec` field for the selected widget: text, checked, range, step, value, group name, tab items, selected index, image source, date value, link URL, split ratio, background color, and container direction/scroll. Invalid values (for example `min > max`) are rejected inline with the same error semantics as the library (`GuiError`).

### 3.4 Live preview

Run preview builds a real `Ui<B>` with the editor's own backend type (GTK on Linux, Win32 on Windows), applies the design model through `create`, `set_*`, and `attach`, and shows the window. The preview stays in sync with the model on demand; auto-refresh on every edit is v2. Closing the preview window returns control to the editor via the existing `WindowClosed` event.

### 3.5 Save, open, and export

Files use the `.ngrs-design.json` extension with the versioned schema in section 4.6. Open validates the schema and reports field-level errors in a dialog. Export emits the same JSON; importing into app code is demonstrated with a code snippet in the tutorial.

## 4. Architecture

### 4.1 Package layout

- `examples/gui_wysiwyg_editor.rs` — thin native entry point.
- `examples/mock_wysiwyg_editor.rs` — headless entry point that runs a built-in editing scenario against `MockBackend`.
- `examples/common/wysiwyg_editor/` — the backend-agnostic core: `mod.rs`, `document.rs`, `commands.rs`, `scene.rs`, `interaction.rs`, `json.rs`, `preview.rs`.

The core never touches native handles or the UI thread; it transforms `DesignDocument` into `CanvasScene` primitives and preview operation lists, and is fully testable headlessly.

### 4.2 Document model (`document.rs`)

```rust
pub struct DesignDocument {
    pub schema: String,               // "ngrs-design"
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
    Flow {                             // taffy-style flow inside a container
        flex_direction: Option<ContainerDirection>,
        flex_grow: f32,
        gap: (f32, f32),
        padding: f32,
        margin: f32,
    },
}
```

`NodeId` values are stable within a document and survive copy/paste (fresh IDs are minted), so undo history and selections never alias `WidgetId` values that the preview `Ui` owns. `NodeProps` mirrors the editable `WidgetSpec` fields (text, checked, range, step, value, group name, tab items, selected index, image source, date value, link URL, split ratio, background color, container direction/scroll).

### 4.3 Measuring flow layouts with the library

Absolute mode is authoritative for canvas rectangles. For flow mode, the editor builds a scratch `Ui<MockBackend>`, applies the node subtree, calls `set_layout_root` and `compute_layout`, and reads the computed rectangles back from the widget specs — the library's taffy engine does the measurement, so the editor canvas and the live preview can never disagree. An Arrange action converts a selected container's absolutely positioned children into flow styles.

### 4.4 Scene rendering (`scene.rs`)

`scene.rs` projects the model into a `CanvasScene`:

- Widget frames: filled/outlined rectangles with the widget title or value as a text primitive; placeholder glyphs for `Image` and `DatePicker`.
- Containers: dashed outlines with direction arrows.
- Selection: accent-colored frame plus eight handles; multi-select shows per-node frames.
- Guides: snap lines at grid, container, and sibling alignment positions; grid dots at the configured spacing.
- Zoom and pan are applied in scene coordinates; `interaction.rs` inverts them when mapping canvas pointer events back to model coordinates.

### 4.5 Interaction state machine (`interaction.rs`, `commands.rs`)

- States: `Idle`, `Armed(kind)`, `Placing`, `Selecting`, `Moving`, `Resizing`.
- Pointer capture: once a canvas receives `PointerDown`, the backend keeps delivering `PointerMove` to that canvas until `PointerUp`, even outside its bounds.
- Hit-testing picks the topmost node by `z`, then tree depth; it is pure geometry over the current rects and runs in the core.
- Commands: `AddNode`, `RemoveNode`, `MoveNode { from, to }`, `ResizeNode { from, to }`, `SetProp { id, field, old, new }`, `ReparentNode`, `ReorderZ`. Each implements `apply` and `invert`; move/resize gestures coalesce so one undo restores the pre-gesture state.

### 4.6 JSON format (`json.rs`)

```json
{
  "schema": "ngrs-design",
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

### 4.7 Preview pipeline (`preview.rs`)

`preview.rs` lowers a `DesignDocument` into an ordered operation list (`create` windows and widgets, apply `set_*` properties, `attach` children, `show` the window) applied to a `Ui<B>`. The editor owns a preview `Ui` with the same backend type it runs on; on the headless mock example, the same operation list is applied to `Ui<MockBackend>` and asserted instead of shown.

## 5. Library additions (doc-first, Mock + GTK + Win32 parity)

### 5.1 Canvas widget

- `WidgetKind::Canvas` plus `Ui::set_canvas_scene(widget_id, &CanvasScene)` and `Backend::set_canvas_scene`.
- `CanvasPrimitive::{ Rect { rect, fill, stroke, stroke_width }, Line { from, to, color, width }, Text { pos, text, color, size }, Image { rect, source } }` with `CanvasScene { primitives, logical_width, logical_height }`.
- Mock stores the last scene, making L3 snapshot tests possible without pixels.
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

- `Ui::remove_widget(widget_id)` destroys the native control and drops the spec (no removal API exists today).
- `Ui::reparent(widget_id, new_parent)` detaches and re-attaches a child (today only `attach` exists, with no detach).
- Both repeat backend kind guards and are covered in `tests/functional_flow.rs`.

### 5.4 Metadata serde derives

- Derive `Serialize`/`Deserialize` on `WidgetKind`, `ContainerDirection`, `AlertLevel`, and `Color` so the editor JSON reuses canonical library types; `WidgetSpec` itself stays non-serde (the editor owns its document schema).

## 6. Testing strategy

- L0 unit tests: document, command apply/invert, hit-testing geometry, JSON round-trip and schema errors.
- L1 mock editor scenario: a scripted editing session (place, move, resize, property edit, undo) asserted through scene primitives.
- L2 functional flow: the preview pipeline applied to `Ui<MockBackend>` asserts `widget_count()`, specs, and parent-child structure.
- L3 snapshots: golden `CanvasScene` files catch accidental rendering-model changes; this also seeds the M10 visual regression harness.
- L4 manual: `gui_wysiwyg_editor` on GTK and Win32, with screenshots added to `docs/widget-screenshot-gallery.md`.
- CI: `cargo check --examples` with default features keeps both editor examples compiling.

## 7. Sequencing (refines PRD Phase 3)

- M16.1 library foundations (Canvas, pointer/keyboard events, `remove_widget`/`reparent`, serde derives), about 3 weeks.
  - Key deliverables: `gui_widget_canvas` + `mock_widget_canvas` example pair, functional flow tests, roadmap doc updates.
- M16.2 editor core (document, commands, scene, interaction, JSON), about 3 weeks.
  - Key deliverables: headless editing scenario passing in `mock_wysiwyg_editor`, JSON golden files.
- M16.3 editor shell (palette, inspector, tree, menus, zoom/pan), about 2 weeks.
  - Key deliverables: native editor on GTK and Win32 with the full interaction set.
- M16.4 live preview and polish, about 2 weeks.
  - Key deliverables: native preview window, snap/grid settings UI, status bar, docs and screenshots.
- Total about 10 weeks. Recommend pulling M10 (visual regression) immediately after M16.1 so snapshots cover the canvas from the start, and revising PRD Phase 3 from about 8 weeks to about 10–12 weeks.

## 8. Risks and mitigations

- Text metric differences between cairo and GDI: use one font and fixed-size text primitives without wrapping in v1.
- Flicker in the custom-drawn Win32 canvas: double-buffered `WM_PAINT`.
- Event model growth affecting every backend: scope new events to `Canvas` only; keep `UiEvent` additions purely additive.
- Multi-window preview unsupported on some backend: verify early; fallback is a View mode that swaps the editor window's content for the preview.
- Scope creep: the section 3 interaction list is the v1 contract; everything else is explicitly marked v2.

## 9. Open questions

- Should Rust code generation export ship in v2 behind a feature flag? (recommended: yes, v2)
- Should the editor support multiple documents in tabs? (recommended: v2)
- Should the editor be promoted to its own workspace crate? (recommended: no, keep the example pair per repo conventions)
- Should pointer/keyboard events also fire for `VulkanCanvas`? (recommended: v2, as part of the M13 drag-and-drop work)
