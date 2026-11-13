# Chapter 17 — The Backend Contract

![Chapter 17 Illustration](../media/ch17-1792464091029-1e92fd38.jpg)

> **What She Left on the Platform** 
> *As the midnight steam locomotive #17 rolls into the snow-dusted depot under a cracked station clock, a traveler prepares to board the heavy iron engine. In her hand is a satchel packed with essentials, while discarded drafts and crumpled notes scatter across the platform behind her. On the boards, her shadow waves a fond farewell to the familiar terminal.*
>
> **The Engineering Reality** 
> This is where the book changes direction. Until now you stood on the platform and wrote apps. From here you climb down into the engine: the `Backend` trait, the one list of jobs every platform has to do for your app. The traveler keeps what she needs and leaves the drafts behind; your app code stays on the platform while each backend does the platform-specific work below.

You are reading the chapter the book is named for. Picture your app calling
`set_text(button, "Save")`. On Windows that call has to end up as a Win32 window
message; on Linux it becomes a GTK function call; on a Mac it becomes an AppKit
message; in a browser it changes a `<button>` element. Your app should not care
which. Something has to stand in the middle and say: *every platform must be able
to do these exact jobs, and here is what each one is called.*

In Rust that "something" is a **trait**: a named list of functions a type promises
to provide. This library's list is the `Backend` trait in
`crates/native-gui-core/src/ui.rs`. A **backend** (also called a **lane**) is one
platform's implementation of that list. The book calls the boundary itself **the
seam (the `Backend` trait)**, because it is where the shared code and the
platform code are stitched together. Read from the top, the trait is the full list
of promises a platform makes to every app. Read from the bottom, it is the checklist
you work through when you write a new backend. Skip the wrong default and a button
silently ignores you; skip a safety check and one widget's settings leak into
another's.

**In this chapter:**

- The method groups, from creating widgets to delivering events, and what each
  one promises.
- The three kinds of default behavior a method can have, and how to pick one.
- The four rules every backend method follows.
- The contract's ground rules, written as plain promises instead of formulas.
- A minimal backend you could start writing today, and the tests that tell you
  it works.

<!-- ANECDOTE: Chris, add a real story about a backend method that returned Ok() while doing nothing, and how Mock or a contract test caught it -->


## Why a trait, and why this long

```mermaid
flowchart TB
  APP[Application code] --> UI[Ui and WidgetSpec]
  UI --> SEAM{{Backend trait}}
  SEAM --> MOCK[Mock backend]
  SEAM --> WIN[Win32 backend]
  SEAM --> GTK[GTK4 backend]
  SEAM --> COCOA[Cocoa backend]
  SEAM --> WEB[Web backend]
  WIN --> WINAPI[Win32 controls]
  GTK --> GTKAPI[GTK4 widgets]
  COCOA --> APPKIT[AppKit controls]
  WEB --> DOMAPI[HTML5 DOM elements]
```

*Figure 17.1: The backend contract is the one shared-model boundary to every backend lane.*

The `Backend` trait is long — between its required methods and its provided
defaults, it carries 152 items across seventeen groups: 150 declared methods,
one inherited text-measurement method (`TextMeasurer`), and one associated native-handle type
(`type NativeHandle`; the authoritative index lives in the trait's own doc comment in
`crates/native-gui-core/src/ui.rs`, so `cargo doc` shows what this chapter shows). That
length is a feature: the trait answers, statically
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

One warning before the tour: a method being *on the list* does not mean every
platform *does* it yet. Having a word for something is not the same as having it
built. Look at three newer groups. Timers now run natively on Win32, GTK4, and
Cocoa. Extra window options (always-on-top, no title bar, popups anchored to a
control, and so on) are partly there: each lane's `window_capabilities()` reports
exactly which options it has, and Win32 has the most. Drag-and-drop of typed data
(MIME drags) still works only in Mock; the native lanes keep the trait's default
answer of "not supported". The raw-pixel image provider and motion (animation)
are in the same spot: Mock can drive motion from timer events, while the native
lanes refuse with the `image_resource_rgba` and `ui_motion` capability names. A
clear "not supported" answer is part of the contract. It is not a replacement for
building the real feature.

Below, each group with its purpose and the guarantees that matter. Signatures are
abbreviated; `crates/native-gui-core/src/ui.rs` is the reference for the exact list at the tracked version.

The trait defines seventeen groups (attached to `Backend` in `ui.rs`); the thirteen
rows below form the teaching subset and the eight sections that teach them:

| Subsystem | Methods | Section |
|---|---|---|
| Lifecycle & composition | 8 | §1 |
| Property setters | 16 | §2 |
| Layout & placement | 5 | §2 |
| Collections & models | 8 | §3 |
| Presentation & styling | 5 | §2 |
| Tool strips | 2 | §2 |
| Menus | 10 | §4 |
| Dialogs & close guards | 5 | §5 |
| Clipboard & data directory | 3 | §5 |
| Focus & accessibility | 4 | §6 |
| Theming & stock art | 7 | §6 |
| Canvas, GPU & displays | 9 | §7 |
| Events, tasks & advanced hosting | 4 | §8 |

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
fn set_label_alignment(&mut self, id: WidgetId, alignment: LabelAlignment) -> GuiResult<()>; // default: UnsupportedCapability
fn set_label_wrap(&mut self, id: WidgetId, wrap: LabelWrap) -> GuiResult<()>; // default: UnsupportedCapability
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

Computed geometry has separate optional hooks:
`set_layout_size(id, width, height, expand_width, expand_height)` and
`set_layout_position(id, x, y)`. Their defaults delegate to the explicit
`set_size`/`set_position` methods, preserving existing backends; GTK overrides
them so native expansion follows the layout engine's flex result and flow containers do not
receive duplicate positional margins.

Every method repeats the kind guard `Ui` already applied (defense in depth) and
returns `GuiError::UnsupportedWidget("<op>")` for kinds that cannot honor it. That
repeated guard is a lookup in the shared `WidgetProperty` applicability table
(Chapter 5) rather than a per-backend `matches!` list, so the model contract
and the backends cannot drift apart; every desktop lane (Mock, Win32, Cocoa, and
GTK) derives from the table today. A method that
*cannot exist* on a lane yet — like a folder picker or an image fit mode — takes a
**capability-refusing default**, discussed below.

Beyond the per-call guards, the shared core gives the string setters
**all-or-nothing behavior**: `Ui::set_text`,
`Ui::set_placeholder_text`, `Ui::set_tab_items`, `Ui::set_image_source`,
`Ui::set_tooltip`, `Ui::set_accessible_name`, and `Ui::set_accessible_description`
capture the previous `WidgetSpec` value and restore it when the backend call
fails, so a refused or failed update never leaves the model holding a string the
control never received. The same core layer validates user-supplied strings
before any backend sees them: an embedded NUL byte — which native string APIs
such as `SetWindowTextW`, GTK C strings, and `NSString` silently truncate — is
rejected with an error naming the violation. The Win32 lane repeats the
validation at its own entry points and refuses a null drop handle in
`WM_DROPFILES`; Chapter 40 covers the audit behind these rules.

Two newer families belong to this group by name: the **tool-strip setters**
(`set_toolbar_items`, `set_toolbar_orientation` — NPC-007; refusal-by-default until a
lane composes a toolbar, Chapter 5) and the **picker data setters**
(`set_color_dialog_data`, `set_font_dialog_data` — NPC-003/NPC-005; the same refusal
rule on each lane until its native chooser mapping lands — Cocoa has, GTK and Win32
have not).

### 3. Content: lists, trees, grids

```rust
fn set_data_list_items(&mut self, id: WidgetId, items: &[String]) -> GuiResult<()>;
fn visible_anchor_index(&self, id: WidgetId) -> GuiResult<Option<usize>>;
fn scroll_to_row(&mut self, id: WidgetId, index: usize) -> GuiResult<()>;
fn rows_end_visible(&self, id: WidgetId) -> GuiResult<bool>; // default: UnsupportedCapability
fn set_data_grid_rows(&mut self, id: WidgetId, rows: Arc<Vec<Vec<String>>>) -> GuiResult<()>;
fn set_data_grid_model(&mut self, id: WidgetId, model: Box<dyn DataGridModel>) -> GuiResult<()>;
fn set_data_grid_row_height(&mut self, id: WidgetId, row: usize, height: i32) -> GuiResult<()>;
fn set_data_grid_col_width(&mut self, id: WidgetId, col: usize, width: i32) -> GuiResult<()>;
fn set_data_grid_frozen_panes(&mut self, id: WidgetId, rows: usize, cols: usize) -> GuiResult<()>;
fn set_data_grid_selection(&mut self, id: WidgetId, selection: &[(usize, usize)]) -> GuiResult<()>;
fn set_tree_items(&mut self, id: WidgetId, items: &[TreeItem]) -> GuiResult<()>;
```

Note the ownership model: `set_data_grid_rows` accepts `Arc<Vec<Vec<String>>>` so the shared
model can hand row structures across the seam without cloning, and the backend can retain
or query them efficiently. `Box<dyn DataGridModel>` crosses the seam — a rare
exception to the "data, not behavior" rule, justified because grid virtualization is
meaningful only if the model stays on the lane's side of the call (Chapter 13).
Furthermore, setters follow the invariant that the `Ui` spec is updated only after the backend
accepts the call (BUG-004); a refusal leaves previous rows intact.
The scroll methods form one capability family: `visible_anchor_index` and
`rows_end_visible` observe the viewport, while `scroll_to_row` restores an anchor.
The default refuses with `GuiError::UnsupportedCapability`; a backend must not
report a guessed end position or swallow a failed restoration.

### 4. Menus

```rust
fn create_menu(&mut self, menu_id: MenuId) -> GuiResult<()>;
fn add_submenu(&mut self, parent_id: MenuId, submenu_id: MenuId, slot_id: MenuItemId, text: &str) -> GuiResult<()>;
fn create_menu_item(&mut self, menu: MenuId, item: MenuItemId, text: &str, shortcut: Option<&str>) -> GuiResult<()>;
fn attach_menu_to_window(&mut self, window: WidgetId, menu: MenuId) -> GuiResult<()>;
fn attach_context_menu(&mut self, widget: WidgetId, menu: MenuId) -> GuiResult<()>;
fn set_menu_item_enabled(&mut self, item: MenuItemId, enabled: bool) -> GuiResult<()>; // default: UnsupportedCapability
```

Menus are created *alongside* widgets, not inside `create_widget`; the two id
families (`MenuId`, `MenuItemId`) cross the seam as-is. `add_submenu` receives a
`slot_id: MenuItemId` specifying the exact menu item slot hosting the submenu,
ensuring stable ordering, insertion, and relabeling across all backends. The
context-menu attachment is the same menu machinery pointed at a widget (Chapter 10).
Item enablement is a capability-refusing default so a lane cannot pretend
it greyed something out.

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

This group encodes the chapter's deepest convention: **queries answer directly;
setters refuse loudly.** `theme_capabilities` returning `none` is a truthful
answer about the lane; `set_theme` failing with `UnsupportedCapability` is the
truthful response to a request the lane cannot fulfill. Neither is ever a silent
success.

### 7. Canvases and the GPU boundary

```rust
fn set_canvas_scene(&mut self, id: WidgetId, scene: &CanvasScene) -> GuiResult<()>;
fn set_canvas_surface(&mut self, id: WidgetId, surface: &CanvasSurface) -> GuiResult<()>; // default: UnsupportedWidget
fn draw_demo_cube(&mut self, id: WidgetId) -> GuiResult<()>;
fn get_vulkan_canvas_handle(&self, id: WidgetId) -> GuiResult<VulkanCanvasHandle>;
fn metal_canvas_handle(&self, id: WidgetId) -> GuiResult<MetalCanvasHandle>;
```

The handle enum is where platform difference becomes data (Chapter 14) — one
variant per native surface kind plus Mock's token. The `MetalCanvas` handle is
a struct instead of an enum — `NSView`, `CAMetalLayer`, and `MTLDevice`
pointers — because the surface is Cocoa-only (Chapter 21).

Display and monitor metrics ride the same group: `display_capabilities`,
`displays`, and `primary_display` (CAP-005) report monitor work areas and scale
factors — Win32 with runtime evidence, GTK/Cocoa lanes tracked as.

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

> **Platform note: Synchronous blocking pumps versus cooperative browser loops.**
> Desktop backends (Win32, GTK4, Cocoa) run synchronous event loops where `wait_event`
> blocks the host thread inside the OS message pump (`GetMessageW`, `g_main_context_iteration`,
> or `CFRunLoopRunInMode`). In contrast, a browser runtime strictly forbids blocking
> the main thread: parking inside a synchronous loop freezes DOM rendering and triggers
> browser unresponsive-script guards. The WebAssembly backend (`crates/native-gui-web`)
> resolves this by providing `run_web`: an asynchronous cooperative pump driven by
> `requestAnimationFrame`. DOM event listeners enqueue normalized `UiEvent` items into a
> FIFO queue (`VecDeque<UiEvent>`), and each animation frame drains pending events,
> invokes the application update function, updates CSS layout properties, and
> cooperatively yields control back to the browser turn. A terminal lane faces the
> other extreme — no operating-system message pump at all — and would drive the same
> queue from its own input loop; that lane is in development (Chapter 41).

> **Host services are a different seam (`HOST-001`).**
> A browser deployment can run entirely in the page or against a BFF/MCP service
> layer. That choice must not become a `Backend` implementation: `Backend` is
> synchronous and owns DOM handles, while MCP is an asynchronous tool protocol.
> `native-gui-host` provides an optional `AppHost` seam (`capabilities` plus
> `invoke`) with local, mock, and page-injected implementations;
> `native-gui-web` exposes the browser bridge behind the opt-in `host` feature, so
> `run_web` and standalone apps pay nothing for it. Event handlers start host calls
> and return; results become `HostCommand`s applied by the runner on a later tick,
> never `UiEvent`s. The browser keeps `Ui`, `WebBackend`, and dispatch, while the
> page chooses local, BFF, or MCP at runtime. MCP's stdio transport is not
> browser-reachable; production uses Streamable HTTP through a same-origin BFF.

The shared `Ui` normalizes `PointerDown`, `PointerMove`, and `PointerUp` once on
the event-return path, before either method hands an event to application code.
The lane's `widget_scale_factor(widget_id)` defaults to `1.0`; if its pointer
coordinates are physical pixels, the lane reports the applicable scale and `Ui`
divides by `max(scale, 1.0)` to return logical 96-DPI coordinates. Keep the
default for logical input. This shared rule does not establish that every native
lane reports its scale correctlythe backlog tracks that conformance audit.

## The three flavors of defaults

Read the trait and every method with a default body fall into exactly one category —
a taxonomy worth naming, because it is the design rule for every future method:

| Flavor | Meaning | Examples |
|---|---|---|
| **Delegate / benign no-op** | A sane shared behavior exists; the lane inherits it | `reparent` → `add_child`; clipboard mirror in `Ui`; `wake_handle` → `None` |
| **Capability query** | The method asks *can you?*; a "no" is the default | `theme_capabilities()`, `art_capabilities()` |
| **Refusing setter** | The operation is user-visible; silence would be a bug | `set_focus`, `set_theme`, `set_close_guard`, `set_accessible_name`, `set_image_fit`, `host_advanced_control` |

The test for a new method is mechanical: *if this silently did nothing, would a user
eventually notice?* If yes, it refuses. If no, it may delegate. If it is a question,
it answers directly.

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

## The ground rules, in plain words

Some books write contracts like this as math. You do not need the symbols; you
need the promises, and each one is checked somewhere in the code.

- **A widget has at most one parent, and the tree never loops.** A button can sit
  inside a panel inside a window, but a panel can never end up inside its own
  child. Layout, focus order, and removal all depend on walking that tree without
  going in circles.
- **Widget ids are never reused.** `Ui` hands out each `WidgetId` from a counter
  that only goes up (`next_id` in `crates/native-gui-core/src/ui.rs`). If you
  remove widget 7, no later widget ever becomes widget 7, so a stale id held by
  old code fails with `WidgetNotFound` instead of quietly poking a stranger.
- **Every call that takes an id needs a live id.** The id must have come from
  `create_widget` and must not have been removed yet.
- **A property only goes to widgets that have it.** `WidgetProperty::supports`
  in `crates/native-gui-core/src/widgets.rs` holds the table of which widget kinds
  accept which properties. Asking a slider for placeholder text is rejected with
  `GuiError::UnsupportedWidget` every time, on every lane.
- **The shared model is the record.** What the native control shows should match
  the `WidgetSpec` that `Ui` stores. A backend may cache things, but its cache is
  never allowed to become a second, competing truth.
- **Text is converted without loss.** Rust strings are UTF-8. Win32 wants UTF-16,
  so the Win32 lane converts with `to_wide` in `crates/native-gui-win32/src/lib.rs`;
  GTK and AppKit take UTF-8 or `NSString` forms. Because native APIs stop at an
  embedded NUL byte, the shared core rejects such strings before any backend sees
  them (see the setter section above).
- **Removing a widget removes its children too.** `Ui::remove` walks the subtree
  first, then frees the widget itself. If a child's removal fails partway, the
  children that are already gone stay gone, and the ones still waiting are kept
  in the index so you can retry. That is "retryable", not "nothing changed", and
  the difference matters when you write cleanup code.
- **Callbacks stay on the shared side.** Application callbacks such as window-close
  and menu handlers are stored in `Ui`, not handed to the platform. The one
  function that crosses the other way is `wake_handle`, which a backend can return
  as an `Arc<dyn Fn() + Send + Sync>` so a worker thread can nudge the event loop.

> **Note (corrected in this edition).** An earlier draft of this section described
> the rules with set-theory notation and claimed that a failed call always leaves
> every widget untouched and that user closures cross the platform boundary. The
> code does neither; the list above matches `Ui::remove` and the `Backend` trait as
> they stand.

## Implementing a minimal backend

The smallest backend is a struct and an impl — Mock is ~one file, and it is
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

[![Architecture: one shared model dispatching through the backend seam to native lanes](../../docs/screenshots/blog/architecture-diagram.png)](../../docs/screenshots/blog/architecture-diagram.png)
*Figure 17.2: One shared model dispatching through the seam to every lane — the boundary a minimal backend slots into (blog/architecture-diagram).*

## The method inventory, compressed

The authoritative group table is attached to `Backend` in
`crates/native-gui-core/src/ui.rs`: seventeen groups, 150 declared methods plus the
associated native-handle type and inherited text measurement (152 trait items total). Its printed
counter anchors real declarations, not occurrences inside its own documentation.
`backend_inventory_matches_declarations_and_group_totals` checks both the
declared count and the sum of the group table.

Use the table to choose a path, then trace a representative method:

- **Lifecycle and geometry:** follow `create_widget`, `show`, `set_size` and
  `set_layout_size`; computed layout and imperative geometry need different
  application rules.
- **Data and menus:** follow `set_data_grid_model` for virtualized content and
  `insert_menu_item`/`remove_submenu` for live menu mutation.
- **Window and drag extensions:** start at `window_capabilities` or
  `drag_capabilities`, then compare the option setter and its typed default.
- **Timing and events:** follow `start_widget_timer`, `cancel_timer`,
  `poll_event` and `wait_event`; lifetime cleanup is as important as delivery.
- **Native evidence:** inspect the relevant screenshot/E2E adapter separately;
  a Mock implementation of the same trait does not prove native input or pixels.

When you add a method, update its group and the count in the same change. When a
lane misbehaves, the group identifies the seam to trace without relying on a
second, manually numbered list in the book.

## Summary

You now hold the contract as a checklist, not a slogan:

- The `Backend` trait is the complete list of what a platform can do for your app.
  The shared model stays free of platform code because nothing sneaks around it.
- The trait's seventeen groups are counted by a test, so the list in the code and
  the list in the docs cannot quietly drift. Timers are native on the three
  desktop lanes, window options are partial, and typed drags are still Mock-only.
- Every default body is one of three kinds: a harmless fallback, a "can you do
  this?" question, or a refusal. Pick by asking whether a user would notice if the
  call silently did nothing.
- Every backend method re-checks the widget kind, returns typed errors, frees what
  it allocated, and never keeps a second source of truth.
- A new backend starts as a struct that implements the trait. Mock is the one to
  copy, and the widget example suite is the exam it has to pass.

## Try it

1. Open `crates/native-gui-core/src/ui.rs` and count the trait methods with default bodies. Sort five of
   them into the three-flavor table without peeking at this chapter.
2. Trace `set_selected_indices` from `Ui` through the Win32, GTK, and Cocoa implementations
   in one of the backend crates (`crates/native-gui-mock`, `crates/native-gui-win32`, `crates/native-gui-gtk`, `crates/native-gui-cocoa`). Identify the kind guard, the state update, and the native call
   in each.
3. Sketch (on paper) the arms a `create_widget` match needs for the 34 `WidgetKind`
   variants on a toolkit of your choice. Then compare against the GTK mapping table
   in the `add-widget` skill and count what you forgot.

*Sources:* narrative backlog refs: `B-1020`, `B-1046`, `B-1047`, `B-1048`, `B-1049`, `B-1050`, `B-1159`, `B-1160`, `B-1183`, `B-306`, `B-380`, `B-383`;
 `crates/native-gui-core/src/ui.rs` (`pub trait Backend`), `crates/native-gui-core/src/error.rs`,
`crates/native-gui-core/src/windowing.rs`, `crates/native-gui-core/src/drag.rs`, `crates/native-gui-core/src/timer.rs`,
`crates/native-gui-web/src/lib.rs` (cooperative `run_web` event loop and `WebBackend`),
`docs/guides/backend-development.md`, `docs/roadmaps/widget-expansion-roadmap.md`.

**Next:** [Chapter 18 — The Mock Backend](ch-18-mock-backend.md) →
