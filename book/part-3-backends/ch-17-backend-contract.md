# Chapter 17 — The Backend Contract

This is the chapter the book is named for. The `Backend` trait in `src/ui.rs` is the
complete list of promises a platform makes to every application built on this
library — and, read in reverse, the complete checklist for anyone implementing a new
lane. This chapter walks the trait method-group by method-group, states the rules
that govern its evolution, and shows the two traits you actually implement if you
are writing a backend from scratch.

**In this chapter:**

- Why the contract is a trait, and what "complete" means here.
- The method groups: construction, setters, content, lifecycle, menus, dialogs,
  clipboard, focus/theme/a11y, canvases, event delivery, tasks.
- Default implementations: the three flavors, with examples.
- The guard rules every method shares.
- A minimal backend, from empty impl to green tests.

## Why a trait, and why this long

```mermaid
flowchart TB
  APP[Application code] --> UI[Ui and WidgetSpec]
  UI --> SEAM{{Backend trait}}
  SEAM --> MOCK[Mock backend]
  SEAM --> WIN[Win32 backend]
  SEAM --> GTK[GTK4 backend]
  SEAM --> COCOA[Cocoa backend]
  WIN --> WINAPI[Win32 controls]
  GTK --> GTKAPI[GTK4 widgets]
  COCOA --> APPKIT[AppKit controls]
```

*Figure 17.1: The backend contract is the one shared-model boundary to every backend lane.*

The `Backend` trait is long. Averaging the method groups below, it carries on the
order of a hundred methods. That length is a feature: the trait answers, statically
and completely, the question *what can a platform do in this library?* There is no
capability hidden in a platform's extras, no method that only Win32 has. Everything
crosses through here, which is why the shared model can be genuinely platform-free
and why application code can be written once.

The second structural property: **backends own their native objects; the trait owns
the vocabulary.** A backend decides whether a `Button` is one `HWND` or a composite;
the trait only insists that `set_text(button, "Save")` eventually reaches it. This
is what lets Win32, GTK4, and AppKit implementations share a single page of
documentation.

## The method groups

Below, each group with its purpose and the guarantees that matter. Signatures are
abbreviated; `src/ui.rs` is the reference for the exact list at the tracked version.

The trait carries 82 methods, but they are 13 functional subsystems — the trait's
own doc comment carries this index too (B-414), so a new backend can read and
implement one group at a time:

| Subsystem group | Covered by |
|---|---|
| Construction & hosting | §1 (the advanced-control hosting hook is Chapter 28) |
| Lifecycle & tree | §1 |
| Geometry | §1 (`natural_size`) with Chapter 8 |
| Text, values & state | §2 |
| Selection | §2 (`set_selected_index`; DX-009 added `clear_selection`/`visible_anchor`) |
| Row data, models & drag | §3 with Chapter 13 |
| Menus | §4 |
| Toolbars | §4 (`set_toolbar_items`, `set_toolbar_orientation`) |
| Dialogs & pickers | §5 with Chapter 11 |
| Content & surfaces | §7 |
| Containers & layout | §2 (`set_container_*`) with Chapter 8 |
| Styling, theme, art & accessibility | §6 with Chapter 12 |
| Platform services & event loop | §5 (`data_dir`), §6 (`displays`), §8 (event loop) |

### 1. Construction and composition

```rust
fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()>;
fn add_child(&mut self, parent: WidgetId, child: WidgetId) -> GuiResult<()>;
fn reparent(&mut self, child: WidgetId, new_parent: WidgetId) -> GuiResult<()>;   // default: add_child
fn show(&mut self, widget_id: WidgetId) -> GuiResult<()>;
fn hide(&mut self, widget_id: WidgetId) -> GuiResult<()>;
fn remove(&mut self, widget_id: WidgetId) -> GuiResult<()>;
fn set_enabled(&mut self, widget_id: WidgetId, enabled: bool) -> GuiResult<()>;
fn activate(&mut self, widget_id: WidgetId) -> GuiResult<()>;
fn natural_size(&self, widget_id: WidgetId) -> Option<(i32, i32)>;                // default: None
```

`create_widget` is the only place a lane turns `WidgetSpec` data into native
objects; every later call addresses the result by `WidgetId`. `remove` must free
everything the widget owned — brushes, tooltips, canvas scenes, accessibility
snapshots — which is why each backend's removal path is documented in its chapter.
`natural_size` is the measurement hook for layout (Chapter 8): returning `None` is
always legal.

### 2. Setters — the property surface

The setter family mirrors the shared model one-to-one:

```rust
fn set_text(&mut self, id: WidgetId, text: &str) -> GuiResult<()>;
fn set_checked(&mut self, id: WidgetId, checked: bool) -> GuiResult<()>;
fn set_value(&mut self, id: WidgetId, value: i32) -> GuiResult<()>;
fn set_range(&mut self, id: WidgetId, min: i32, max: i32) -> GuiResult<()>;
fn set_step(&mut self, id: WidgetId, step: i32) -> GuiResult<()>;
fn set_selected_index(&mut self, id: WidgetId, index: usize) -> GuiResult<()>;
fn set_selected_indices(&mut self, id: WidgetId, indices: &[usize]) -> GuiResult<()>;
fn set_tab_items(&mut self, id: WidgetId, items: &[String]) -> GuiResult<()>;
fn set_size(&mut self, id: WidgetId, width: i32, height: i32) -> GuiResult<()>;
fn set_position(&mut self, id: WidgetId, x: i32, y: i32) -> GuiResult<()>;
fn set_background_color(&mut self, id: WidgetId, color: Color) -> GuiResult<()>;
fn set_alert_level(&mut self, id: WidgetId, level: AlertLevel) -> GuiResult<()>;
fn set_image_source(&mut self, id: WidgetId, source: &str) -> GuiResult<()>;
fn set_image_fit(&mut self, id: WidgetId, fit: ImageFit) -> GuiResult<()>;         // default: UnsupportedCapability
fn set_file_chooser_mode(&mut self, id: WidgetId, mode: FileChooserMode) -> GuiResult<()>; // default: UnsupportedCapability
fn set_date_value(&mut self, id: WidgetId, iso_date: &str) -> GuiResult<()>;
fn set_link_url(&mut self, id: WidgetId, url: &str) -> GuiResult<()>;
fn set_container_direction(&mut self, id: WidgetId, direction: ContainerDirection) -> GuiResult<()>;
fn set_container_scroll(&mut self, id: WidgetId, vertical: bool, horizontal: bool) -> GuiResult<()>;
fn set_tooltip(&mut self, id: WidgetId, text: &str) -> GuiResult<()>;
fn set_row_drag(&mut self, id: WidgetId, source: bool, target: bool) -> GuiResult<()>;
fn set_file_drop_target(&mut self, id: WidgetId, enabled: bool) -> GuiResult<()>; // default: Ok(()) — storing-only lanes may opt out
```

Every method repeats the kind guard `Ui` already applied (defense in depth) and
returns `GuiError::UnsupportedWidget("<op>")` for kinds that cannot honor it. That
repeated guard is a lookup in the shared `WidgetProperty` applicability table
(B-380, Chapter 5) rather than a per-backend `matches!` list, so the model contract
and the backends cannot drift apart; every desktop lane (Mock, Win32, Cocoa, and
GTK) derives from the table today. A method that
*cannot exist* on a lane yet — like a folder picker or an image fit mode — takes a
**capability-refusing default**, discussed below.

### 3. Content: lists, trees, grids

```rust
fn set_data_list_items(&mut self, id: WidgetId, items: &[String]) -> GuiResult<()>;
fn set_data_grid_rows(&mut self, id: WidgetId, rows: &[Vec<String>]) -> GuiResult<()>;
fn set_data_grid_model(&mut self, id: WidgetId, model: Box<dyn DataGridModel>) -> GuiResult<()>;
fn set_data_grid_row_height(&mut self, id: WidgetId, row: usize, height: i32) -> GuiResult<()>;
fn set_data_grid_col_width(&mut self, id: WidgetId, col: usize, width: i32) -> GuiResult<()>;
fn set_data_grid_frozen_panes(&mut self, id: WidgetId, rows: usize, cols: usize) -> GuiResult<()>;
fn set_data_grid_selection(&mut self, id: WidgetId, selection: &[(usize, usize)]) -> GuiResult<()>;
fn set_tree_items(&mut self, id: WidgetId, items: &[TreeItem]) -> GuiResult<()>;
```

Note the model variant: `Box<dyn DataGridModel>` crosses the seam — a rare
exception to the "data, not behavior" rule, justified because grid virtualization is
meaningful only if the model stays on the lane's side of the call (Chapter 13).

### 4. Menus

```rust
fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()>;
fn add_submenu(&mut self, parent: MenuId, submenu: MenuId, text: &str) -> GuiResult<()>;
fn create_menu_item(&mut self, menu: MenuId, item: MenuItemId, text: &str, shortcut: Option<&str>) -> GuiResult<()>;
fn attach_menu_to_window(&mut self, window: WidgetId, menu: MenuId) -> GuiResult<()>;
fn attach_context_menu(&mut self, widget: WidgetId, menu: MenuId) -> GuiResult<()>;
fn set_menu_item_enabled(&mut self, item: MenuItemId, enabled: bool) -> GuiResult<()>; // default: UnsupportedCapability
```

Menus are created *alongside* widgets, not inside `create_widget`; the two id
families (`MenuId`, `MenuItemId`) cross the seam as-is. The context-menu attachment
is the same menu machinery pointed at a widget (Chapter 10). Item enablement is a
capability-refusing default (`B-306`) so a lane cannot pretend it greyed something
out.

### 5. Dialogs, clipboard, data directories

```rust
fn show_confirm_dialog(&mut self, token: u64, title: &str, message: &str) -> GuiResult<()>;
fn set_close_guard(&mut self, window: WidgetId, guarded: bool) -> GuiResult<()>;  // default: UnsupportedCapability
fn set_clipboard_text(&mut self, text: &str) -> GuiResult<()>;                    // default: Ok(()) — Ui mirror
fn clipboard_text(&mut self) -> GuiResult<Option<String>>;                        // default: Ok(None)
fn data_dir(&self) -> GuiResult<PathBuf>;
```

The clipboard pair demonstrates a *delegate default* with a documented rationale:
`Ui` keeps an in-memory mirror, so paste works even where the OS clipboard write is
not implemented yet, and the default no-op is a deliberate interim, not a lie. The
other three are strict: confirm dialogs must actually show, close guards must
actually guard, or say they cannot.

### 6. Focus, themes, accessibility, art

```rust
fn set_focus(&mut self, id: WidgetId) -> GuiResult<()>;                           // default: UnsupportedCapability
fn set_focusable(&mut self, id: WidgetId, focusable: bool) -> GuiResult<()>;      // default: UnsupportedCapability
fn set_accessible_name(&mut self, id: WidgetId, name: &str) -> GuiResult<()>;     // default: UnsupportedCapability
fn set_accessible_description(&mut self, id: WidgetId, description: &str) -> GuiResult<()>; // default: UnsupportedCapability
fn set_theme(&mut self, theme: &Theme) -> GuiResult<()>;                          // default: UnsupportedCapability
fn set_theme_override(&mut self, id: WidgetId, o: ThemeOverride) -> GuiResult<()>; // default: UnsupportedCapability
fn clear_theme_overrides(&mut self, id: WidgetId) -> GuiResult<()>;               // default: UnsupportedCapability
fn theme_capabilities(&self) -> ThemeCapabilities;                                // default: none
fn system_theme_mode(&self) -> Option<ThemeMode>;                                 // default: None
fn art_capabilities(&self) -> ArtCapabilities;                                    // default: none
fn native_stock_icon(&self, role: IconRole, size: IconSize) -> GuiResult<StockIcon>; // default: refusal
```

This group encodes the chapter's deepest convention: **queries answer honestly;
setters refuse loudly.** `theme_capabilities()` returning `none()` is a truthful
answer about the lane; `set_theme` failing with `UnsupportedCapability` is the
truthful response to a request the lane cannot fulfill. Neither is ever a silent
success.

### 7. Canvases and the GPU boundary

```rust
fn set_canvas_scene(&mut self, id: WidgetId, scene: &CanvasScene) -> GuiResult<()>;
fn set_canvas_surface(&mut self, id: WidgetId, surface: &CanvasSurface) -> GuiResult<()>; // default: UnsupportedWidget
fn draw_demo_cube(&mut self, id: WidgetId) -> GuiResult<()>;
fn get_vulkan_canvas_handle(&self, id: WidgetId) -> GuiResult<VulkanCanvasHandle>;
```

The handle enum is where platform difference becomes data (Chapter 14) — one
variant per native surface kind plus Mock's token.

### 8. Events and tasks

```rust
fn poll_event(&mut self) -> GuiResult<Option<UiEvent>>;
fn wait_event(&mut self) -> GuiResult<UiEvent>;
fn wake_handle(&self) -> Option<Arc<dyn Fn() + Send + Sync>>;     // default: None
fn host_advanced_control(&mut self, host: WidgetId, family: AdvancedFamily)
    -> GuiResult<AdvancedHostCapabilities>;                       // default: UnsupportedCapability
```

The two event methods define the lane's relationship with its platform loop:
`poll_event` answers "anything now?", `wait_event` parks the thread *inside* the
platform (blocking `GetMessageW`, main-context iteration, condvar). `wake_handle` is
the inverse direction (Chapter 15): a thread-safe nudge that lets workers interrupt
a parked UI thread. A lane without a wake hook defaults to `None` — commands then
apply at the next organic event, which the async chapter documents as a degradation,
not a lie.

## The three flavors of defaults

Read the trait and every method with a default body fall into exactly one category —
a taxonomy worth naming, because it is the design rule for every future method:

| Flavor | Meaning | Examples |
|---|---|---|
| **Delegate / benign no-op** | A sane shared behavior exists; the lane inherits it | `reparent` → `add_child`; clipboard mirror in `Ui`; `wake_handle` → `None` |
| **Capability query** | The method asks *can you?*; an honest "no" is the default | `theme_capabilities()`, `art_capabilities()` |
| **Refusing setter** | The operation is user-visible; silence would be a bug | `set_focus`, `set_theme`, `set_close_guard`, `set_accessible_name`, `set_image_fit`, `host_advanced_control` |

The test for a new method is mechanical: *if this silently did nothing, would a user
eventually notice?* If yes, it refuses. If no, it may delegate. If it is a question,
it answers honestly.

## The guard rules

Every concrete method obeys four rules, which together are what make the contract
trustworthy across ~a hundred methods:

1. **Repeat the kind guard.** `Ui` validates first, but the backend re-validates.
   Defense in depth is cheap; a mis-routed call is not.
2. **Typed errors only.** `UnsupportedWidget("<op>")` for kind mismatches,
   `UnsupportedCapability("<name>")` for lane gaps, `WidgetNotFound(id)` for stale
   ids, `Backend(msg)` for platform failures. No panics on ordinary misuse; no
   returning `Ok` without work.
3. **Release what you allocate.** Backgrounds, tooltips, scenes, snapshots, brushes,
   menus — every `remove` path frees them; leak audits are part of a lane's review.
4. **Don't invent state.** The shared model is the record; a backend that keeps a
   private cache must treat it as an implementation detail (see Win32 window
   properties, Chapter 19) — never as a second source of truth your events report.

## Implementing a minimal backend

The smallest honest backend is a struct and an impl — Mock is ~one file, and it is
the template to read. The shape:

```rust
pub struct MyBackend { /* native state maps keyed by WidgetId */ }

impl Backend for MyBackend {
    fn create_widget(&mut self, spec: &WidgetSpec) -> GuiResult<()> {
        // translate `spec` into a native object; store the handle
        todo!()
    }
    fn poll_event(&mut self) -> GuiResult<Option<UiEvent>> { todo!() }
    fn wait_event(&mut self) -> GuiResult<UiEvent> { todo!() }
    fn data_dir(&self) -> GuiResult<PathBuf> { todo!() }
    // ... trait required methods; leave defaults where the taxonomy allows ...
}
```

Then run the gates: `cargo test` (Mock tests exercise the shared model you now share),
`cargo check --features <yours> --lib`, and — the real bar — the widget example suite
against your lane (`cargo check --examples --features <yours>`). The `add-widget`
skill's checklist (Chapter 23) is the per-widget version of the same process.

![Architecture: one shared model dispatching through the backend seam to native lanes](../../docs/screenshots/blog/architecture-diagram.png)
*Figure 17.2: One shared model dispatching through the seam to every lane — the boundary a minimal backend slots into (blog/architecture-diagram).*

## The method inventory, compressed

A field guide to the trait's surface at the tracked version, by group and method
name — useful as a checklist when adapting a new toolkit, and as a map of where to
look when a lane misbehaves:

- **Construction/composition (9):** `create_widget`, `add_child`, `reparent`,
  `show`, `hide`, `remove`, `set_enabled`, `activate`, `natural_size`.
- **Property setters (24):** `set_text`, `set_checked`, `set_value`, `set_range`,
  `set_step`, `set_selected_index`, `set_selected_indices`, `set_tab_items`,
  `set_size`, `set_position`, `set_background_color`, `set_alert_level`,
  `set_image_source`, `set_image_fit`\*, `set_file_chooser_mode`\*,
  `set_date_value`, `set_link_url`, `set_container_direction`,
  `set_container_scroll`, `set_tooltip`, `set_row_drag`, `set_file_drop_target`,
  `set_split_ratio`-class additions as they land, plus kind-guarded cousins added per
  widget wave (Chapter 23).
- **Content (8):** `set_data_list_items`, `set_data_grid_rows`,
  `set_data_grid_model`, `set_data_grid_row_height`, `set_data_grid_col_width`,
  `set_data_grid_frozen_panes`, `set_data_grid_selection`, `set_tree_items`.
- **Menus (6):** `create_menu`, `add_submenu`, `create_menu_item`,
  `attach_menu_to_window`, `attach_context_menu`, `set_menu_item_enabled`\*.
- **Dialogs & clipboard & data dir (5):** `show_confirm_dialog`,
  `set_close_guard`\*, `set_clipboard_text`, `clipboard_text`, `data_dir`.
- **Focus/theme/a11y/art (11):** `set_focus`\*, `set_focusable`\*,
  `set_accessible_name`\*, `set_accessible_description`\*, `set_theme`\*,
  `set_theme_override`\*, `clear_theme_overrides`\*, `theme_capabilities`,
  `system_theme_mode`, `art_capabilities`, `native_stock_icon`\*.
- **Canvas/GPU (4):** `set_canvas_scene`, `set_canvas_surface`\*,
  `draw_demo_cube`, `get_vulkan_canvas_handle`.
- **Events/tasks/advanced (4):** `poll_event`, `wait_event`, `wake_handle`,
  `host_advanced_control`\*.

\* = carries a default that either answers a capability query honestly or refuses
with `UnsupportedCapability` until a lane provides a real implementation (the
taxonomy above). The unmarked methods are the universal floor: a lane that cannot
answer these is not a lane yet.

Two review habits fall out of the inventory: when a PR adds a method, ask which
column of this list it joins and which archetype it defaults to; when a lane
reports "something is off", the group name tells you which RPC path to trace
first.

## Summary

- The `Backend` trait is the complete, static list of what a platform can do; the
  shared model is platform-free because nothing escapes through a side door.
- Eight method groups: construction, setters, content, menus, dialogs/clipboard/data
  dir, focus/theme/a11y/art, canvases, events/tasks.
- Default implementations come in exactly three flavors: delegate/no-op, capability
  query, and refusing setter — choose by asking whether silence would be noticed.
- Guards, typed errors, resource release, and "no second source of truth" are the
  four rules every concrete method obeys.
- A new backend starts as a struct implementing the trait; Mock is the reference
  implementation to model on, and the widget example suite is the acceptance test.

## Try it

1. Open `src/ui.rs` and count the trait methods with default bodies. Sort five of
   them into the three-flavor table without peeking at this chapter.
2. Trace `set_selected_indices` from `Ui` through the Win32 and GTK implementations
   in `src/backend/`. Identify the kind guard, the state update, and the native call
   in each.
3. Sketch (on paper) the arms a `create_widget` match needs for the 27 `WidgetKind`
   variants on a toolkit of your choice. Then compare against the GTK mapping table
   in the `add-widget` skill and count what you forgot.

*Sources:* `src/ui.rs` (`pub trait Backend`), `src/error.rs`,
`docs/backend-development.md`, `docs/widget-expansion-roadmap.md`.

**Next:** [Chapter 18 — The Mock Backend](ch-18-mock-backend.md) →
