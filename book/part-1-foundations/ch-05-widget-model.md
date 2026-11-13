# Chapter 5 — The Widget Model

![Chapter 5 Illustration](../media/ch05-1792459251537-eab7efa9.jpg)

> **The Shadow Archives**  
> *Under the flickering light of a single tallow candle, an investigator pieces together an intricate cartography of clues across a massive parchment map. Every photograph, classified file card, and architectural blueprint is pinned at an exact coordinate, forming a rigorous taxonomy of evidence where nothing is left to chance and every missing record is methodically tracked.*
>
> **The Engineering Reality**  
> Every clue on the investigator's map has a pin, a label, and a place. Native GUI keeps its widgets the same way. There is a fixed list of widget kinds (`WidgetKind`), one plain record describing each widget (`WidgetSpec`), and a numbered id for every widget (`WidgetId`). This chapter walks through all three, the life of a widget from creation to removal, and the one habit that keeps the whole library honest: every setter checks first and answers with a typed error when it cannot help.

This library has a center of gravity: the pair `WidgetKind` + `WidgetSpec`, the
vocabulary of widgets and the data describing each instance. If Chapter 4 explained
how the layers connect, this chapter explains what actually flows through them — and
teaches you the two habits that make everything else in the book land: **think in
specs, and expect typed answers.**

**In this chapter:**

- The complete `WidgetKind` vocabulary, grouped by role.
- `WidgetSpec`: every field the shared model tracks.
- The lifecycle: create, attach, show, hide, remove, enable, activate.
- The setter pattern and its error contract.
- Identity: `WidgetId`, ordering, and why position beats title.
- Defaults that adapt per kind: focusability, accessibility, direction.
- Inspecting the graph: `widget()`, `widget_count()`, `backend()`.

## The vocabulary: `WidgetKind`

Thirty-four variants. The list is closed on purpose: a shared vocabulary is only
shared if it is enumerated somewhere, and new kinds enter through a documented design
process (Chapter 23) rather than by accretion.

| Group | Variants |
|---|---|
| Structure | `Window`, `Container`, `GroupBox`, `SplitPane`, `Tabs`, `Separator` |
| Text | `Label`, `LinkLabel`, `TextInput`, `TextArea`, `RichText` |
| Buttons & toggles | `Button`, `Checkbox`, `RadioButton` |
| Numeric | `Slider`, `SpinBox`, `ProgressBar` |
| Choices | `ComboBox`, `DatePicker`, `Calendar`, `MultiSelect` |
| Data | `DataList`, `ListView`, `TreeView`, `DataGrid` |
| Media & drawing | `Image`, `Canvas`, `VulkanCanvas`, `MetalCanvas` |
| Tool strips | `Toolbar` |
| Dialogs | `FileChooserDialog`, `AlertDialog`, `ColorDialog`, `FontDialog` |

In default builds (`default = ["full"]`), all 34 variants are compiled in.
When compiling with `default-features = false`, eight widget-family features
(`widgets-text`, `widgets-choice`, `widgets-range`, `widgets-data`,
`widgets-media`, `widgets-canvas`, `widgets-chrome`, `widgets-pickers`) are meant to
let an application leave out widget kinds it never uses, together with their backend
code. Today only `widgets-media` and `widgets-canvas` actually remove anything; the
other six are still pending (B-1023, and Chapter 4).

[![Inventory of Native GUI widget vocabulary](../../docs/screenshots/blog/widget-vocabulary.png)](../../docs/screenshots/blog/widget-vocabulary.png)
*Figure 5.1: The core widget vocabulary rendered as native OS controls (blog/widget-vocabulary).*

For current per-kind options and captioned native previews, use the
[visual Widget Reference](../../docs/reference/widget-reference.md#category-index).
Its chooser distinguishes similar controls, and its composition, lifecycle, and
event-flow diagrams connect the catalog to application code. Previews reuse the
gallery's assets; they are not evidence that every lane implements every option.
In particular, Calendar's shared model is ahead of its native setter mappings.
CAP-026's GPU capability report and degradation policy are callable; native
diagnostic and 2D fallback rendering remain unavailable outside Mock.

The variant is more than a tag: it selects the native control (Part III documents
each mapping), the setter surface that applies to the widget, the focusability
default, and the accessibility defaults. `WidgetKind` derives `Serialize` and
`Deserialize`, so the vocabulary itself is data — the WYSIWYG builder's document
format (Chapter 32) stores kinds by these exact names.

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::WidgetKind;

let kinds = [WidgetKind::Button, WidgetKind::DataList, WidgetKind::Canvas];
for kind in kinds {
    // `kind` is Copy + Eq + Hash; it is fine to store, compare, and serialize.
}
```

## The description: `WidgetSpec`

When you create a widget, the shared model does not allocate a wrapper object per
kind. It fills in a `WidgetSpec`: one struct describing the widget's identity,
parentage, and every property any kind can carry. `WidgetSpec::new(id, kind)` seeds
sensible per-kind defaults (a `Container` defaults to vertical stacking; an
`AlertDialog` defaults to `AlertLevel::Info`; every kind gets an
`AccessibilitySpec::for_kind(kind)`), and the `Ui::set_*` accessors update individual
fields over time.

The fields, by category:

| Category | Fields |
|---|---|
| Identity | `id`, `kind` |
| Content | `text`, `data_list_items`, `data_grid_rows`, `tree_items`, `tab_items`, `image_source`, `date_value`, `link_url` |
| Placement | `parent`, `position`, `size`, `container_direction`, `container_scroll_vertical`, `container_scroll_horizontal`, `split_ratio` |
| State | `enabled`, `checked`, `selected_index`, `selected_indices`, `value`, `range`, `step`, `group_name`, `alert_level`, `file_chooser_mode` |
| Presentation | `background_color`, `image_fit`, `label_alignment`, `label_wrap`, `tooltip`, `canvas_scene`, `canvas_surface` |
| Behavior | `row_drag_source`, `row_drop_target`, `file_drop_target` |
| Platform integration | `accessibility`, `focusable` |

```mermaid
flowchart TD
    subgraph UI_MGR["Ui Manager (Shared Retained Model)"]
        W1["WidgetId(1): Window\nWidgetSpec(kind: Window)"]
        W2["WidgetId(2): Container\nWidgetSpec(kind: Container, dir: Vertical)"]
        W3["WidgetId(3): Button\nWidgetSpec(kind: Button, text: 'Save')"]
        W4["WidgetId(4): TextInput\nWidgetSpec(kind: TextInput, text: '...')"]

        W1 -->|parent of| W2
        W2 -->|parent of| W3
        W2 -->|parent of| W4
    end

    subgraph SEAM["Backend Trait Seam"]
        CALLS["create_widget(spec)\nset_text(id, text)\nset_enabled(id, bool)"]
    end

    subgraph OS_LAYER["Platform Controls"]
        WIN["Win32: HWND Controls"]
        GTK["GTK4: GtkWidget Hierarchy"]
        MAC["Cocoa: NSView / NSWindow Tree"]
        MCK["Mock: In-Memory Shadow Graph"]
    end

    UI_MGR --> SEAM
    SEAM --> OS_LAYER
```
*Figure 5.2: The Retained Widget Spec Graph: integer-identified `WidgetSpec` nodes dispatched across the Backend trait seam to native OS controls.*

### Label alignment and wrapping

Labels keep the same native control and add two portable presentation fields:
`LabelAlignment::{Left, Center, Right}` (default `Left`) and
`LabelWrap::{None, Word, Char, WordChar}` (default `None`). `WidgetSpec` builder
methods set them at creation; `Ui::set_label_alignment` and `Ui::set_label_wrap`
apply post-create changes. The `Ui` stores each value only after the backend
accepts it, so a typed capability refusal leaves the shared model unchanged.

`None` disables automatic wrapping but preserves explicit line breaks. The other
modes wrap at word boundaries, character boundaries, or words with long-word
fallback, respectively. GTK maps them to Pango. Win32 measures candidate lines
with the control's current GDI font, retains the unmodified text, and recomputes
line breaks after text, width, or mode changes. Cocoa sets the label cell's wrapping
and line-break mode (`WordChar` uses AppKit's word wrapping), and Mock records the
same values.

Two construction idioms exist. The fluent builders shine in tests and descriptions:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::{Color, WidgetId, WidgetKind, WidgetSpec};

let spec = WidgetSpec::new(WidgetId(7), WidgetKind::DataList)
    .with_text("Recent files")
    .with_data_list_items(["a.txt".to_string(), "b.txt".to_string()])
    .with_size(240, 320)
    .with_background_color(Color::rgb(0xF4, 0xF4, 0xF4));
assert_eq!(spec.data_list_items.len(), 2);
```

In application code you normally do not build specs by hand at all: `Ui::create` and
the `set_*` accessors construct and mutate them for you, and `Ui::widget(id)` hands
you a `&WidgetSpec` when you want to inspect the current state.

## Lifecycle

Five operations cover the life of a widget, and each one has an exact contract.

### Create

```rust
let window = ui.create(WidgetKind::Window, Some("Notes"))?;
let input  = ui.create(WidgetKind::TextInput, None)?;         // no initial text
let label  = ui.create(WidgetKind::Label, Some("Ready"))?;
```

`create` allocates a fresh `WidgetId` (monotonically increasing, never reused),
builds the spec, stores it, and asks the backend to construct the native control.
The control is created *unparented and unshown*; nothing appears on screen yet. On
Win32 that means a real `HWND` already exists — this is why even "invisible" widgets
consume native resources and why removing what you no longer need matters.

When a capability exists only at creation time — Win32's `CCS_VERT` fixes a
toolbar's axis when the native control is made, and initial colors, geometry, and
selection are cheapest to apply with the spec — reach for the spec-based form:

```rust
let toolbar = ui.create_with(WidgetKind::Toolbar, |spec| {
    spec.toolbar_orientation = ToolbarOrientation::Vertical;
    spec.toolbar_items = tool_items();
})?;
```

`create_with` allocates the id the same way, lets the closure set any `WidgetSpec`
field, and hands the finished spec to the backend; `create` is the shorthand built
on it, and the `Ui` keeps the allocated id authoritative. Post-creation updates
still go through the `set_*` accessors, and a creation-time-only request made late
keeps its typed capability error (Win32 answers `toolbar_vertical`).

### Attach

```rust
ui.attach(window, input)?;
ui.attach(window, label)?;
```

`attach(parent, child)` sets the child's `parent`, forwards to the backend, and — on
backends where attachment order determines visual order — records it. Attaching is
how a window becomes a tree; there is no separate "add to window" concept.
`InvalidParentChild` protects the tree's invariants; `reparent(child, new_parent)`
relocates an existing child (its default implementation delegates to `add_child`;
Win32, GTK, and Cocoa override with real moves).

### Show, hide, enable

```rust
ui.show(window)?;        // present the window (children appear with it)
ui.hide(field)?;         // keep it alive, take it off screen
ui.set_enabled(save_button, false)?;   // grey out; native disabled state
```

The quartet is uniform across backends: Win32 `ShowWindow`/`EnableWindow`, GTK
`set_visible`/`set_sensitive`, Cocoa `setHidden:`/`setEnabled:`, Mock flags on the spec. A disabled widget still
exists, still holds its state, and still appears in the graph — it simply does not
respond.

### Remove

```rust
ui.remove(field)?;       // destroy the widget and its descendants
```

`remove` is a cascade: descendants are removed and their native resources released
(backgrounds, tooltips, canvas scenes — each backend frees what it owns). The
`WidgetId` becomes invalid; using it afterwards yields `WidgetNotFound`. Mock records
the removal state so tests can assert on it. This is the operation dynamic UIs need
most — rebuilding a list, switching tabs, discarding a dialog — and it is worth
knowing that backends take their cleanup seriously: Chapter 19 describes the
per-window property release Win32 performs on `WM_DESTROY`.

### Activate

```rust
ui.activate(save_button)?;   // as if the user clicked it
```

Programmatic activation emits the same event a real click would (`Clicked`), which
makes menu-wired actions and buttons share one code path — a pattern the notepad
example uses to route its Open menu item to the toolbar's file chooser.

## The setter pattern

Every property mutation in the library is spelled `Ui::set_<property>`, and every one
of them follows the same shape. This is not a style preference; it is the
mechanism that keeps the desktop lanes, Mock, and the Web and terminal lanes in step.

<!-- sample: standalone crate=native-gui -->
```rust
// The shape, from crates/native-gui-core/src/ui.rs:
// 1. Find the widget                    → WidgetNotFound if absent
// 2. Check the kind supports the setter → UnsupportedWidget("<op>") if not
// 3. Update the shared spec field, remembering the old value
// 4. Forward to Backend::set_<property> → backend repeats the guard
// 5. If the backend refuses, put the old value back and return its error
```

In code, using a real pair of setters:

```rust
ui.set_text(label, "Count: 1")?;                  // text-capable kinds
ui.set_value(progress, 42)?;                      // value-capable kinds
ui.set_background_color(header, Color::rgb(0xEE, 0xEE, 0xEE))?;
```

Step 2 reads the allowed kinds from one table, `WidgetProperty::applicable_kinds()`
in `crates/native-gui-core/src/widgets.rs` (B-380). The setter never spells out a `matches!` list of its
own, and neither does a backend:

```rust
// crates/native-gui-core/src/ui.rs — the guard is a table lookup, not a kind list
pub fn set_selected_index(&mut self, widget_id: WidgetId, index: usize) -> GuiResult<()> {
    let spec = self.require_property(widget_id, WidgetProperty::SelectedIndex)?;
    let previous = spec.selected_index;
    spec.selected_index = Some(index);
    if let Err(error) = self.backend.set_selected_index(widget_id, index) {
        if let Some(spec) = self.widgets.get_mut(&widget_id) {
            spec.selected_index = previous; // the backend said no: roll back
        }
        return Err(error);
    }
    // ... (records keyed selection, then Ok(()))
}

// crates/native-gui-core/src/widgets.rs — the single source of truth (excerpt)
WidgetProperty::SelectedIndex => &[
    WidgetKind::Tabs,
    WidgetKind::ComboBox,
    WidgetKind::DataList,
    WidgetKind::ListView,
],
```

What the pattern buys you:

- **Fail fast, fail typed.** Calling `set_range` on a `Label` returns
  `UnsupportedWidget("set_range")` — you learn immediately, in tests, not visually
  on one platform months later.
- **One table, every guard.** The applicability table in `crates/native-gui-core/src/widgets.rs` is the only
  place the allowed kinds live; `Ui` and each backend ask it
  (`WidgetSpec::ensure_property` or a native-widget helper) instead of repeating
  `matches!` lists, and the guard-matrix test keeps the two in lockstep (Chapter 24).
- **Queryability.** Because the spec holds every value the backend accepted, and a
  refused value is rolled back, the shared model reflects the logical state of the UI
  even on backends whose native mirror lags. `ui.widget(id)` is the single
  inspectable truth.

> **Platform note.** Native mirrors can diverge from the spec transiently — a GTK
> label's rendering, a Win32 control's paint pass — but the spec is the contract and
> the source of truth for tests. When debugging "the UI shows X but my code set Y",
> inspect `ui.widget(id)` first: if the spec says `Y`, the bug is in the backend's
> application step, and Part III tells you where to look.

## Tool strips are a model, not ad-hoc rows

Toolbars in this repository started as horizontal `Container`s full of `Button`s — a
composition that works, but leaves the application owning every detail of tool state.
`WidgetKind::Toolbar` (NPC-007, B-098) turns that composition into a shared model: a
`Vec<ToolbarItem>` of `Tool(ToolSpec { .. })` rows and `Separator` gaps, applied with
`ui.set_toolbar_items(toolbar, items)?`.

Five properties of the model are worth internalising before you use it:

- **`ToolId` is yours.** The model never mints or reuses ids, and ids stay valid
  across rebuilds and reorders — so a `ToolActivated` maps back to a command without
  title matching, the same lesson Chapter 10 teaches about list indexes.
- **Programmatic state is silent.** `ui.set_tool_state(toolbar, id, checked)?`
  enforces radio exclusivity (checking a member unchecks its group peers) and returns
  the tools that actually changed, in toolbar order, instead of emitting events.
  Events are for users: the native lane (or the Mock injector) reports a real toggle
  as one `ToolToggled` per changed tool.
- **Validation is part of the contract.** `ui.set_toolbar_items` rejects duplicate ids
  and radio groups whose owner is missing or not checkable *before* recording
  anything, so a rejected list leaves the previous rows untouched — the same
  all-or-nothing rule as the picker preferences in Chapter 11.
- **Icons are model data.** A `ToolSpec` carries an `IconRole`, and the composing
  lanes resolve it through the portable art provider (B-483) rather than
  lane-specific bitmaps: Win32 builds an `ILC_COLOR32` image list from the
  DPI-scaled rasters, GTK composes a `gtk::Image`. `ToolDisplay` selects
  icon-and-text, icon-only (the label stays the tooltip source), or text-only —
  and a tool without art always falls back to its label, never an empty button.
  Ordinary buttons follow the same rule through `WidgetSpec::icon` and
  `Ui::set_icon` (ARTPROV-UI-005): a `Button` or `FileChooserDialog` renders a
  role *beside* its label, the `ButtonIcon` applicability row rejects every other
  kind with the typed error, and `None` clears the icon — one more property that
  is data in the shared model and pixels in the lane.
- **Names are a model property too.** An icon-only tool has no visible text, so the
  model resolves the announcement instead of leaving it to each lane:
  `ToolSpec::accessible_name()` returns `accessible_label` when it is set and not
  blank, otherwise the visible `label`, otherwise a stable `tool <id>` default
  (B-412). Set it with `ToolSpec::with_accessible_label(...)` or patch
  it in place with `ToolUpdate::with_accessible_label(...)`; the result is never
  empty, so an icon-only command cannot reach assistive technology unlabelled even
  before a lane maps it. The lanes that still compose their tool buttons from `label`
  alone are tracked as B-1009.

At the tracked version the shared model, its rules, its events, and the deterministic
Mock reference are in place, and all three native lanes compose the real control: Win32
(NPC-008a, B-390), GTK4 (B-435), and Cocoa window-owned `NSToolbar` (NPC-008c, B-483). Win32 keeps a creation-time-only orientation
rule — a vertical spec becomes a `CCS_VERT` toolbar, while a switch after creation
reports the typed `toolbar_vertical` capability instead of approximating; Cocoa implements
horizontal window toolbars with authentic button bezels. The
`gui_widget_toolbar`/`mock_widget_toolbar` pair (B-393) is the executable walkthrough
for that contract: the same `ToolbarItem` list drives a native composition and the
deterministic Mock reference, and its `New`/`Open`/`Save` rows demonstrate the three
display modes against real provider art.

## Why the vocabulary is closed

`WidgetKind` is a closed list on purpose. Every widget that `Ui<B>` manages is one
of its 34 variants, and that is what lets the rest of the library be complete: the
property table (`WidgetProperty::applicable_kinds`) and every backend's
`create_widget` match can each give an answer for *every* kind, with nothing left
over. The functional suite checks this across all variants
(`functional_all_widget_kinds_create_attach_show` and
`functional_setter_guard_matrix_follows_applicability_table` in
`crates/native-gui/tests/functional_flow.rs`).

The price is that you cannot slip your own native control into the tree. You cannot
create an `HWND`, a `GtkWidget`, or an `NSView` yourself and attach it as if it were
a `WidgetKind`. Instead:

1. **Compose.** Build custom controls from existing pieces — containers, buttons,
   labels, and a `Canvas` when you need to draw (Chapter 14).
2. **Use the sanctioned hooks.** The advanced-controls program (Chapter 28) hosts
   larger native controls, such as a property grid, through one hosting hook on the
   `Backend` trait and separate extension traits. GPU canvases expose their native
   surface handle through `Ui::native_handle`, and `Ui::native_window_handle` lends a
   window's handle to libraries that need one. These are deliberately non-portable
   and documented as such.
3. **Propose a new kind.** New widget kinds enter through the documented process in
   Chapter 23, so every lane gets a mapping and a test.

## Text shaping belongs to the platform

The owned layout engine decides *where* each widget's box goes. It does not draw
text. Shaping — joining Arabic letters, reordering mixed right-to-left and
left-to-right text (BiDi), forming ligatures, deciding what counts as one
"character" — is left to each platform's own text system: the native controls and
GDI on Win32, Pango on GTK4, and Core Text on Cocoa. The shared core has no font
rasterizer of its own, so it asks the backend how big text will be
(`Backend::natural_size`), and selection and line breaking follow each platform's
rules. That is one reason a label can wrap at a slightly different place on each
system.

## Identity and ordering

`WidgetId` is a `u64` newtype with no public constructor other than the tuple
itself — and you should treat it as opaque. Ids are never recycled (removal does not
free the number for reuse), which makes them safe to cache and to store inside your
messages, exactly as `Routes<Msg>` does.

**Prefer ids over text.** Events like `SelectionChanged` carry both
`selected: Option<String>` and `index: Option<usize>` — and library docs ask you to
prefer `index`, with good reason: titles are not unique. Two files named `report.txt`
in different folders are two rows; matching on text silently picks the wrong one.
This lesson was learned in this very codebase: the file manager originally identified
rows by name (an early review flagged the ambiguity; see `B-017`), and the fix —
positional identity everywhere — is now part of the event model you inherit.

## Per-kind defaults

Three defaults adapt automatically to the kind, and you should know they exist before
you override them.

- **Focusability.** `crates/native-gui-core/src/focus.rs` defines which kinds participate in keyboard focus
  by default (buttons, inputs, lists yes; labels and separators no). The
  `WidgetSpec.focusable` field overrides per widget; `Ui::set_focusable` forwards the
  override so native traversal honors it. Chapter 9 covers the focus system.
- **Accessibility.** Every spec starts with `AccessibilitySpec::for_kind(kind)` — a
  sensible role for the kind, ready for a name and description (`Ui::set_accessible_name`,
  `set_accessible_description`). The shared model is portable; native bridges land
  per lane (Chapter 22 tracks who serves it).
- **Container direction.** `Container` defaults to `ContainerDirection::Vertical`;
  override with `Ui::set_container_direction`. Other kinds do not carry direction at
  all — the field exists but is meaningless, which is why the setter guards its kind.

## Inspecting the graph

Three read-only views make the widget graph testable and debuggable:

```rust
let spec = ui.widget(label);              // Option<&WidgetSpec>
assert_eq!(spec.and_then(|s| s.text.as_deref()), Some("Count: 1"));

assert_eq!(ui.widget_count(), 3);         // window + label + button

let backend = ui.backend();               // &B — the concrete backend
// Mock example: assert!(backend.shown.contains(&window));
```

This trio is the backbone of the repository's headless tests: `MockBackend::default()`,
`Ui::new`, build a graph, exercise setters, assert on specs and on backend state.
When you write application tests (Chapter 24 shows the full recipe), you are using
the same tools the library uses on itself.

## Worked example: a preferences form

The widget model becomes concrete when you build something ordinary. A settings
form shows the whole vocabulary cooperating — labels for static text, inputs for
values, toggles for booleans, a picker for enumerations, a container for structure:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::prelude::*;

fn build_settings<B: Backend>(ui: &mut Ui<B>) -> GuiResult<WidgetId> {
    let window = ui.create(WidgetKind::Window, Some("Preferences"))?;
    let form = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(form, ContainerDirection::Vertical)?;

    let theme_label = ui.create(WidgetKind::Label, Some("Theme"))?;
    let theme_pick = ui.create_combo_box(&["System", "Light", "Dark"])?;

    let autosave_label = ui.create(WidgetKind::Label, Some("Autosave"))?;
    let autosave = ui.create(WidgetKind::Checkbox, None)?;
    ui.set_text(autosave, "Save every 5 minutes")?;
    ui.set_checked(autosave, true)?;

    let interval_label = ui.create(WidgetKind::Label, Some("Save interval (minutes)"))?;
    let interval = ui.create(WidgetKind::SpinBox, None)?;
    ui.set_range(interval, 1, 120)?;
    ui.set_step(interval, 5)?;
    ui.set_value(interval, 5)?;

    for child in [theme_label, theme_pick, autosave_label, autosave, interval_label, interval] {
        ui.attach(form, child)?;
    }
    ui.attach(window, form)?;
    Ok(window)
}
```

| Windows · Win32 | macOS · Cocoa | Linux · GTK4 |
|:---:|:---:|:---:|
| [![Composite native controls on Windows Win32](../../docs/screenshots/windows/widgets/gui_multi_widget.png)](../../docs/screenshots/windows/widgets/gui_multi_widget.png)<br><sub>Win32 Controls</sub> | [![Composite native controls on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_multi_widget.png)](../../docs/screenshots/macos/widgets/gui_multi_widget.png)<br><sub>Cocoa AppKit</sub> | [![Composite native controls on Linux GTK4](../../docs/screenshots/linux/widgets/gui_multi_widget.png)](../../docs/screenshots/linux/widgets/gui_multi_widget.png)<br><sub>GTK4 Adwaita</sub> |

*Figure 5.3: Composite native window exercising buttons, labels, text inputs, and choice widgets across the desktop triad: Windows Win32, macOS Cocoa, and Linux GTK4 (gui_multi_widget).*

Reading the listing against this chapter's rules:

- Every interaction uses the **create → setter → attach** rhythm; nothing is
  configured before it exists, nothing is attached before it is configured.
- The setters *select* their widget by kind: `set_range` and `set_step` will refuse
  on the labels (a `Label` is not a numeric widget) and `set_checked` will refuse on
  the combo. In real code you would not call them on the wrong widgets; in tests,
  the refusal behavior is itself the assertion (Chapter 18).
- The **initial values** are set into specs before `show`, which is both correct and
  the cheapest time to do it — native controls receive their startup state in one
  pass instead of visibly transitioning after presentation.
- The **event contract** for each control is already determined by its kind:
  `Toggled` for the checkbox, `ValueChanged` for the spin box, `SelectionChanged`
  for the combo. Chapter 9 lists them; the point here is that the vocabulary — not
  the backend — decides the event shape.

A form like this is the right first exercise in the model because it touches every
category in the `WidgetSpec` table above: content fields, state fields, and the
container placement fields — and nothing platform-specific has been typed yet.

## Summary

- `WidgetKind` is a closed vocabulary of 34 variants grouped by role; the kind
  selects the native control, the setter surface, and per-kind defaults.
- `WidgetSpec` is the complete data description of a widget; fluent builders for
  construction, `Ui::set_*` for mutation, `Ui::widget(id)` for inspection.
- Lifecycle: `create` (allocates and constructs, unshown), `attach` (builds the
  tree), `show`/`hide`/`set_enabled` (presentation and responsiveness), `remove`
  (cascading destruction), `activate` (programmatic click).
- Every setter validates first and forwards second, returning typed errors —
  `WidgetNotFound`, `UnsupportedWidget` — never silent no-ops.
- Identity is positional: ids are opaque and never reused; prefer indices over texts
  when matching rows.
- Focusability, accessibility roles, and container direction have per-kind defaults
  you can override explicitly.

## Try it

1. In a scratch test using `MockBackend::default()` and `Ui::new`, create a
   `DataList`, a `ListView`, and a `Label`. Call `ui.set_data_list_items(id, &items)`
   on each of the three and observe the outcomes: success, success,
   `UnsupportedWidget("set_data_list_items")`. (A `ComboBox` refuses too: its options
   come from `ui.create_combo_box(&[...])` or `ui.set_items`.) Print `ui.widget_count()` before and after a `remove`.
2. Build a `WidgetSpec::new(WidgetId(1), WidgetKind::AlertDialog)` and inspect its
   `alert_level` and `accessibility` fields. Then construct the same spec for
   `WidgetKind::Container` and compare `container_direction`.
3. Find every place in `apps/native-gui-examples/examples/gui_text_editor.rs` where the app matches a
   `SelectionChanged` by text rather than by `index`, and decide (with Chapter 9 as
   reference) whether each is safe. (There may be none — the rule is exactly that
   strict.)

*Sources:* `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` (create/attach/lifecycle/setters),
`crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/access.rs`, `docs/reference/widget-reference.md`.

**Next:** [Part II — Building Applications](../part-2-building-applications/00-part-intro.md) →
