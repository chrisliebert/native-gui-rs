# Backend development guide

This guide is for contributors maintaining the native backends of
`native-gui-rs`: **Win32** (Windows), **GTK4** (Linux), **Cocoa** (macOS), and
the **Mock** backend that serves as the semantic reference. It documents the
internal architecture, the unsafe FFI boundaries, the per-platform quirks that
bite in practice, and the verification lanes you can run from any host.

Related reading: `CONTRIBUTING.md` (workflow), `docs/test-plan.md` (test
levels), `docs/testing-matrix.md` (platform matrix), the `add-widget` skill
(porting a widget across backends), the `cocoa-backend` and `macos-verify`
skills (macOS-specific work), `docs/canvas-api-rfc.md` (drawing model).

## 1. The shared seam

The library is split into a backend-agnostic model and thin native adapters:

- `src/ui.rs` defines the **`Backend` trait** and the `Ui<B>` manager.
- `Ui::create(kind, text)` builds a `WidgetSpec`, stores it in the shared
  `widgets` map, and forwards construction to the backend.
- Every `Ui::set_*` accessor follows the same pattern: look up and validate
  the `WidgetSpec` kind, update the shared field, then forward to the backend.
  Backends repeat the kind guard and return
  `GuiError::UnsupportedWidget(operation)` — **nothing is ever a silent
  no-op**.
- Backends translate native input into `UiEvent` values; `Ui` drains them in
  `wait_event`/`poll_event`/`dispatch_events` (and applies queued background
  task commands, see `src/async_ui.rs`).

Trait methods are added with default implementations whenever a backend cannot
support them yet (for example `reparent` delegates to `add_child`, and
`wake_handle` defaults to `None`). This keeps the contract additive.

### How each lane gets callbacks back to the backend

Native callbacks cannot hold a `&mut Ui` or reach shared state directly, so each
lane bridges them differently — but always into the same normalized `UiEvent`
vocabulary. This is the orientation map for sections 2–5:

```mermaid
flowchart LR
    subgraph WIN["Win32"]
        W1["Child control notification"] --> W2["WM_COMMAND / WM_NOTIFY at the parent window"]
        W2 --> W3["Re-posted as a private WM_BRIDGED_* message"]
        W3 --> W4["map_message_to_event - UiEvent"]
    end
    subgraph GTK["GTK4"]
        G1["g_signal callback"] --> G2["Rc/RefCell VecDeque of UiEvent"]
        G2 --> G3["wait_event iterates the glib MainContext"]
    end
    subgraph COCOA["Cocoa"]
        C1["NGRSActionTarget / delegate callback"] --> C2["Thread-local registries plus retained event objects"]
        C2 --> C3["Pump maps to UiEvent"]
    end
    subgraph MOCK["Mock"]
        M1["push_event in tests"] --> M2["Backend event queue"] --> M3["poll_event / wait_event"]
    end
```

*Figure 1 — The four callback bridges. The mechanisms differ per lane (message
re-posting, refcounted signal queues, thread-local registries, direct injection); the
output vocabulary is identical, which is what keeps Mock the semantic reference.*

To add a widget kind or an accessor, start with
`docs/widget-expansion-roadmap.md` (doc-first), then implement **Mock + at
least one native backend** with a `gui_*` example and Mock tests. The
`add-widget` skill lists the exact steps.

## 2. Mock: the reference backend

`src/backend/mock.rs` stores created `WidgetSpec`s, the `shown` list, and an
event queue. Tests push synthetic events with `push_event` and assert against
`backend().shown` / `widget(id)`. Since B-149 it also implements the `UiProxy`
wake hook with a condvar so `wait_event` returns promptly. Treat Mock as the
semantic oracle: when backends disagree, the Mock test is the contract.

## 3. Win32 (`src/backend/windows_win32.rs`)

**Structure.** `Win32Backend` owns a `HashMap<WidgetId, NativeWidget>` (an
`HWND` plus its `WidgetKind`), parent/child ordering, per-kind state maps
(values, ranges, selections, backgrounds, tooltips…), menus, and canvas
scenes.

**Window classes.** The backend registers one custom class per instance.
Windows, Containers, SplitPanes, and Canvas use it (they run `window_proc`);
standard controls (`BUTTON`, `EDIT`, `STATIC`, `LISTBOX`, `COMBOBOX`,
`msctls_progress32`) keep their system procedures, and the DataGrid uses a
dedicated `NgrsDataGrid` class.

**Event bridge.** Child controls don't run `window_proc`, so their
notifications travel to the parent as `WM_COMMAND`, which re-posts them as
private messages (`WM_BRIDGED_*` in the `0x8001`–`0x801C` block). `map_message_to_event`
then translates them uniformly — this is where pointer, keyboard, grid, drop,
and dialog events become `UiEvent`s. The task wake is `WM_TASK_WAKE` (`0x801D`),
the `UiProxy` wake hook (`PostThreadMessageW`, with a forced message queue), kept
outside the bridged block; a compile-time `PRIVATE_MESSAGE_IDS` guard fails the
build if two private ids ever collide (B-497).

**Focus (B-224).** `set_focusable` toggles `WS_TABSTOP`; `set_focus` calls
`SetFocus` (hidden or disabled widgets return a typed error) and the
`WM_SETFOCUS`/`WM_KILLFOCUS` transitions from both `window_proc` and the
standard-control subclass are bridged into `UiEvent::FocusChanged`. GTK
applies `set_can_focus`/`grab_focus` and reports `GtkEventControllerFocus`
enter/leave; Cocoa checks `acceptsFirstResponder` and calls
`makeFirstResponder:`. Both non-Windows lanes are compile-verified from any
host and await their CI smoke evidence.

**Message pump.** `wait_event` blocks in `GetMessageW`, runs
`TranslateMessage`/`DispatchMessageW`, then maps the message; `poll_event`
uses `PeekMessageW(PM_REMOVE)`.

**Window properties.** Static procedures have no access to the backend, so
state crosses that boundary through properties: `NGRS_BG_BRUSH` (answered from
`WM_CTLCOLOR*`), `NGRS_CONTEXT_MENU`, `NGRS_CANVAS_SCENE` (an owned box freed
on replace and in `WM_DESTROY`), and `NGRS_A11Y` (the accessibility snapshot
served by `WM_GETOBJECT`).

**Subclassing.** `SetWindowLongPtrW(GWLP_WNDPROC)` wraps the DataGrid, its
in-place editor, Enter-to-submit TextInputs, and every standard control for
`WM_GETOBJECT` and focus bridging (B-221/B-224). Always chain to the original
procedure via `CallWindowProcW`.

**Painting.** Canvas replays its scene with GDI in `paint_canvas_scene` from
`WM_PAINT` (B-201); the DataGrid custom-paints in `data_grid_window_proc`;
`draw_demo_cube` draws on demand. GDI limitations are declared, not hidden —
scenes containing images are rejected with
`UnsupportedWidget("canvas_image")`.

**Accessibility (B-206/B-221).** Every widget stores an `A11ySnapshot` in the
`NGRS_A11Y` property and answers `WM_GETOBJECT` with an `IAccessible`
(`#[windows::core::implement]`, implemented for the macro-generated
`NgrsAccessible_Impl` wrapper) built from it; the `set_enabled` and
`set_accessible_*` paths update the snapshot live. Backend-owned window
classes (`Window`, `Container`, `SplitPane`, `Canvas`, `DataGrid`) answer
from `window_proc`/`data_grid_window_proc`; standard controls get a chained
subclass (`NGRS_A11Y_ORIG_PROC`, composed with the Enter/cursor subclasses)
that serves the same snapshot. The object answers name/description/role/
state/default action from the shared model and delegates the rest to the
system standard accessible object (`CreateStdAccessibleObject`), so item
children, values, and default actions stay available; parent and sibling
navigation query the neighbouring window's own `WM_GETOBJECT` answer (the
system proxy for child controls reports a degraded parent).
`cargo test --features windows-backend --lib accessible` and
`standard_control_accessible_navigation_and_location` are the
`AccessibleObjectFromWindow` smokes.

**windows-rs 0.62 gotchas.** `GetParent`/`CreateWindowExW` return
`Result<HWND>` (use `.unwrap_or_default()`); `SetFocus` lives in
`Win32::UI::Input::KeyboardAndMouse` and takes `Option<HWND>`;
`CallWindowProcW` takes a `WNDPROC` directly; `InvalidateRect` takes a plain
`bool`. Wide strings come from `to_wide`/`w!` and must outlive the call.
Modal dialogs (message boxes, file choosers) pump messages — treat them as
reentrancy points.

### 3.1 Modularization readiness (B-415; plan only — do not execute yet)

`windows_win32.rs` measured 12,325 lines at the 2026-09-16 review, and the
2026-09-19 audit line map shows why: two `#[cfg(test)]` blocks start near
lines 2,451 and 8,846 (the test surface alone is roughly a third of the file),
with `Win32Backend` (~683), `window_proc` (~1,623), `control_subclass_proc`
(~2,252), `NgrsAccessible` (~2,538), `draw_colored_cube_gdi` /
`paint_canvas_scene` (~6,253 / ~6,672), `apply_widget_theme` (~6,783), and
`data_grid_window_proc` (~8,243) as the main anchors. GTK (3,789) and Cocoa
(4,243) are well below this.

**Trigger.** Re-measure (`wc -l`) at each quarterly review; execute the split
when the file crosses **14,000 lines** — or earlier if two or more
contributors touch it in one month. Do not start before the trigger: the
single file is not a defect today.

**Target layout** (one lane, submodule tree; no new crates or features):

```text
src/backend/windows_win32/
  mod.rs            Win32Backend fields + `impl Backend` glue + re-exports
  class.rs          window-class registration and per-instance classes
  events.rs         WM_BRIDGED_* constants and map_message_to_event
  controls.rs       widget creation, styles, subclassing
  layout.rs         auto-layout and DPI math
  painting.rs       canvas replay, demo cube, background brushes
  grid.rs           NgrsDataGrid painter, editor, row serialization
  menus.rs          menus, context menus, toolbar helpers
  dialogs.rs        message boxes, native choosers, clipboard
  accessibility.rs  NgrsAccessible and WM_GETOBJECT serving
  text.rs           to_wide/measure_text/multiline helpers
  tests/            the current #[cfg(test)] modules, split per area
```

**Move order** (one module per change; every move is mechanical): pure text
and geometry helpers → layout/DPI → painting → grid → menus/toolbar → dialogs
and clipboard → accessibility → controls/class registration → event bridge and
message procedures → leave `mod.rs` as the facade (`pub use` keeps
`crate::backend::windows_win32::Win32Backend` valid).

**Guard rails.** No public API change; each move must compile and pass the
Windows lanes before the next (`cargo check --all-targets --features
windows-backend`, `cargo test --features windows-backend --lib`, clippy with
`-D warnings`); Mock/GTK lanes stay untouched (feature-gated); tests move with
their target modules; file per-module follow-up rows when the trigger fires
instead of pre-splitting B-415.

## 4. GTK4 (`src/backend/linux_gtk.rs`)

**Structure.** A `NativeWidget` enum maps each kind to its native widget:
`ApplicationWindow`; `Button`/`CheckButton` (RadioButton and Checkbox);
`Entry`/`TextView` (DatePicker and LinkLabel also map to `Entry`/`LinkButton`);
`Scale`/`SpinButton`; `Notebook` for Tabs; `Picture` for Image; `ListBox` for
ListView/TreeView/DataList; `NativeDataGrid`; `DrawingArea` for Canvas; and
`NativeVulkanCanvas` for the Vulkan host surface. Containers use a bespoke
`NativeContainer` so scroll flags and orientation stay in one place.

**Events.** Signal callbacks push into an
`Rc<RefCell<VecDeque<UiEvent>>>`; `wait_event` iterates the default
`glib::MainContext` (`iteration(true)`) so the UI thread parks inside GTK
instead of polling. Everything is main-thread and refcounted — clone `Rc`s,
never widgets, across threads.

**Canvas.** Cairo replays the retained scene in the DrawingArea draw function;
the scene lives in an `Rc<RefCell<Option<CanvasScene>>>`. A backend-injected
white background and 8 px grid are legacy behavior being removed in B-202 —
decorations belong in the application's scene builder.

## 5. Cocoa (`src/backend/macos_cocoa.rs`)

**Structure.** The backend uses the legacy `cocoa`/`objc` crates (deprecated
upstream; the migration decision is tracked as B-177, and the module carries a
scoped `#![allow(deprecated)]`). `MacosBackend` stores a
`HashMap<WidgetId, NativeWidget { view, kind, parent, frame, event_object }>`
plus menus, menu items, and retained menu targets.

**Coordinates.** The shared model is top-left; AppKit is bottom-left.
`apply_frame` flips against the parent height, and the canvas view overrides
`isFlipped` so scene coordinates apply directly.

**Runtime classes.** `NGRSActionTarget` (ivars: kind/first/second) handles
button clicks, menu items, links, file choosers, and alert dialogs;
`NGRSWindowDelegate` reports close/resize; `NGRSCanvasView` replays
`CanvasScene` in `drawRect:`. AppKit stores targets and delegates **weakly**,
so the backend retains them in `event_object`/`menu_item_targets` and releases
them on `remove`/drop.

**Registries.** Native callbacks cannot reach the backend, so thread-local
registries (`LINK_URLS`, `CANVAS_SCENES`, `ALERT_INFO`) bridge them to widget
state; `remove` clears the entries.

**`objc::Encode`.** The upstream geometry types do not implement
`objc::Encode`; the canvas `drawRect:` override registers a
`#[repr(transparent)]` `CanvasDirtyRect` wrapper carrying the modern `CGRect`
encoding.

**Verification reality check.** From Windows/Linux you can cross-compile
(`cargo check --target aarch64-apple-darwin --features cocoa-backend`, add
`--all-targets`) and run the cross clippy lane, but runtime behavior is only
provable on a macOS host or CI. Selector-sensitive work — the Cocoa
`NSTableView`/`NSOutlineView` data-source bridge landed in B-200 is the
current example — must be paired with a live macOS smoke rather than trusted
from a compile-only pass.

## 6. Unsafe FFI boundary rules

1. **No backend access from native callbacks.** Bridge through per-backend
   queues, properties, or thread-local registries; never smuggle a `&mut Ui`
   into a callback.
2. **Follow the platform's ownership model.** Cocoa uses manual retain/release
   (release objects you create, retain what AppKit stores weakly); Win32 owns
   `HWND`s and releases properties before `DestroyWindow`; GTK is refcounted.
3. **All UI work on the UI thread.** Background threads may only post
   `TaskCommand`s through `UiProxy` (B-149); the drain happens on the UI
   thread.
4. **Convert strings at the edge and keep them alive.** `to_wide` buffers,
   `NSString`s, and `CString`s must outlive the FFI call.
5. **No panics across FFI.** Validate inputs first and return `GuiError`
   values. `expect` is reserved for programmer errors at registration time
   (class registration, class-name w!).
6. **Errors are structured.** If a backend cannot honor an operation, return
   `UnsupportedWidget`/`Backend` errors. Silent skips are defects — B-119
   shipped precisely because stored scenes without paint paths lied.

## 7. Platform quirks checklist

- **Win32**: a parent window must exist before children; child notifications
  need the parent's `WM_COMMAND` forwarding; `WM_CTLCOLOR*` brushes must be
  deleted before destroy; painting needs explicit `InvalidateRect`; modal
  dialogs are reentrant message pumps.
- **GTK4**: park inside the main context rather than sleeping; disconnect
  signal handlers or they keep closures alive; widget structs are refcounted —
  move `Rc`s, not clones, across callbacks.
- **Cocoa**: the app menu bar is global (`NSApp.setMainMenu_`), not
  per-window; windows owned by the backend need
  `setReleasedWhenClosed:NO`; registries must be cleared on `remove`; any new
  selector-based class deserves a macOS smoke before being trusted.

## 8. Verification lanes (any host)

| Lane | Command | Runs where |
|---|---|---|
| Shared + Mock | `cargo test`, `cargo check --examples` | Everywhere |
| Win32 | `cargo check/test/clippy --all-targets --features windows-backend -- -D warnings` | Windows |
| GTK4 | `cargo check --features gtk-backend`, `cargo clippy --all-targets --features gtk-backend -- -D warnings` | Linux/CI |
| GTK smoke | `bash scripts/run_widget_examples_headless.sh` | Linux + Xvfb |
| Cocoa (compile) | `cargo check/clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings` | Windows/Linux cross |
| Screenshots/gallery | `scripts/capture_*`, `scripts/update_screenshot_gallery.py --verify` | Per platform owner |

Remember that default features enable **no backend** — code behind
`gtk-backend`/`windows-backend`/`cocoa-backend` is invisible to the default
lanes, and the two desktop backends are mutually exclusive per OS by their
target gates. The macOS clippy lane relies on the
`[lints.rust.unexpected_cfgs]` declaration in `Cargo.toml` (B-177); keep it
intact.

## 9. Working agreements

- **Mock first, then parity.** New behavior lands in Mock plus at least one
  native backend; a widget is "done" with Mock + GTK + Win32 parity
  (`CONTRIBUTING.md`).
- **No platform workarounds in examples.** If an example needs behavior the
  shared API lacks, build it into the library (with parity), then consume it.
- **Doc-first for new surface.** Update `docs/widget-expansion-roadmap.md` /
  the relevant design doc before code, and keep the README matrix honest about
  support levels.
- **Backlog-driven coordination.** Claim exactly one item in
  `docs/backlog.md`, plan it in the row, verify, and record evidence before
  claiming the next.

## 10. Introducing a `Backend` method (governance)

IRB-005 (B-431) makes the growing trait auditable: every new `Backend` method
must declare its contract in the trait doc comment and in its owning backlog
row before the first implementation lands. Five declarations are required:

1. **Method group** — the subsystem the method extends (`theming`, `focus`,
   `canvas`, `data`, `menus`, …); the trait method-group index keeps the groups
   navigable (B-414).
2. **Default semantics** — a typed `GuiError::UnsupportedCapability("<key>")`
   refusal, or a documented honest default (capability queries answer
   `none()`/`None`; additive helpers may delegate). Never a silent no-op.
3. **UnsupportedCapability key** — the exact key string callers match on and
   the docs quote.
4. **Mock expectation** — what the semantic oracle records or answers, plus
   the test that pins it.
5. **Native parity plan** — the per-lane mapping, the backlog row that owns
   each lane's evidence, and the minimum evidence level that lane must reach
   (Mock test → native smoke → runtime test → screenshot cell → macOS smoke).

Doc-comment template:

```rust
/// <What the method does> (<method group>: <task id>).
///
/// Method group: <subsystem>. Default: returns
/// [`GuiError::UnsupportedCapability`] with key `"<key>"` (or: the documented
/// honest default). Mock: <recorded or answered state, and the test>.
/// Native parity: <per-lane mapping; owner row; evidence level>.
```

Worked example: the theming family in `src/ui.rs` — `set_theme`,
`set_theme_override`, `clear_theme_overrides`, `theme_capabilities`,
`system_theme_mode` — is annotated this way (CAP-004; owners B-230/B-231).
