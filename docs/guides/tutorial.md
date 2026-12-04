# Tutorial

This tutorial starts with a complete app in under 30 lines of code and then
expands each layer of the shared API:

- the `app::run` bootstrap and typed message routing
- a window and container hierarchy
- horizontal and vertical container layouts
- text and checkbox updates
- native file chooser and alert dialogs
- window and menu callbacks

The same desktop app structure works with GTK (Linux), Win32 (Windows), and Cocoa (macOS).

For the full documentation map, see
[docs/README.md](../README.md).

## Prerequisites

- Rust 1.92 or newer (`cargo`, `rustc`) — the workspace `rust-version`
- Linux: GTK4 development libraries + `--features gtk-backend`
- Windows: `--features windows-backend`
- macOS: Xcode Command Line Tools + `--features cocoa-backend`

This tutorial uses desktop filesystem paths, native desktop controls, and standard desktop menu/event-loop semantics.

## Your first app

This is the whole app — one `main`, no `#[cfg]`, no direct backend setup:

```rust,no_run
use native_gui::prelude::*;

#[derive(Clone)]
enum Msg {
    Quit,
}

#[derive(Default)]
struct Hello {
    routes: Routes<Msg>,
}

impl<B: Backend> App<B> for Hello {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Hello"))?;
        let label = ui.create(WidgetKind::Label, Some("Hello, native world!"))?;
        let quit = ui.create(WidgetKind::Button, Some("Quit"))?;
        ui.attach(window, label)?;
        ui.attach(window, quit)?;
        self.routes.on(quit, Msg::Quit);
        Ok(window)
    }

    fn update(&mut self, _ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let Some(Msg::Quit) = self.routes.translate(&event) {
            return Ok(AppFlow::Exit);
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run("Hello", Hello::default())
}
```

That is 29 lines of code once blank separator lines are excluded; the three
moving parts:

- **`app::run`** selects the compile-time backend (Win32 with
  `--features windows-backend`, GTK4 with `--features gtk-backend`, Cocoa on
  macOS with `--features cocoa-backend`, and the headless Mock backend when
  no matching native backend feature is enabled),
  shows the window returned by `build`, owns the event loop, and calls
  `finish` on the way out. Nothing in the app mentions a platform.
- **`impl<B: Backend> App<B>`** keeps the app generic over the backend.
  `build` creates the widget tree and returns the root `Window`; `update`
  receives each event *with* `&mut Ui`, so it can mutate widgets inline —
  here it answers the `Quit` message with `AppFlow::Exit`.
- **`Routes<Msg>`** maps widget ids to typed messages. The app answers
  `Msg::Quit` instead of matching every `UiEvent` variant and comparing
  widget ids.

Run the checked-in copy at `apps/native-gui-examples/examples/first_app.rs`. It is the same
app, with a vertical container so the label and button don't overlap, and a headless
guard in `main` so the Mock lane can build the tree and exit:

```bash
cargo run --features windows-backend --example first_app  # Windows
cargo run --features gtk-backend --example first_app      # Linux
cargo run --features cocoa-backend --example first_app    # macOS
cargo run --example first_app   # Mock lane: builds the graph and exits
```

### Wire the same app into your own crate

For a new crate, use the crates.io dependency below and expose backend features
in your own manifest. `Cargo.lock` records the resolved 1.0 version:

```toml
[dependencies]
native-gui = { version = "1.0", default-features = false, features = ["mock", "routes"] }

[features]
default = []
windows-backend = ["native-gui/windows-backend"]
gtk-backend = ["native-gui/gtk-backend"]
cocoa-backend = ["native-gui/cocoa-backend"]
```

> **Not on crates.io yet.** The 1.0 release has not been published. Until it is, replace `version = "1.0"` with `git = "https://github.com/chrisliebert/native-gui-rs"`, or run `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs`.

No native backend is enabled by default: `cargo run` builds the explicit headless Mock
fallback, and one feature flag switches in the native window without touching
the app code. Guard a headless run with `app::has_native_backend()` (or
`app::backend_name()`) when you want a clear message instead of a loop that
waits for a window that cannot appear — exactly what `first_app` does.

The [`starter-template/`](../../starter-template) supplies the same app structure
and scaffolding, already using the `native-gui` package and
`native_gui::prelude::*`; retarget its forwarded backend features as shown above
if you need a different backend selection.
Within this checkout, `native-gui = { path = "../crates/native-gui", default-features = false, features = ["mock", "routes"] }` replaces
the crates.io dependency when the new crate is a direct child of the repository.
Use the appropriate relative path if you place it elsewhere.

The starter intentionally keeps Mock available on native builds because its
cfg-free entry point also constructs the headless fallback. A lean consumer that
does not need that fallback can omit `mock`; `routes` is required only when you
use `Routes`. The library's normal defaults select `full`, including both.

## Keeping widgets in sync

Rendering on every event is wasteful: setting a widget to the value it
already has still costs a native call (and can disturb focus, selection, or
scroll state). `Bindings` remembers the last value written per widget and
skips unchanged writes.

This example builds a small model and the widgets it drives, then binds
each widget to the model. `Bindings` writes only when a value has changed:

```rust
use native_gui::prelude::*;

struct Model;

impl Model {
    fn status_line(&self) -> String { "ready".into() }
    fn percent(&self) -> i32 { 40 }
    fn is_dirty(&self) -> bool { true }
}

fn main() -> GuiResult<()> {
    let model = Model;
    let mut ui = Ui::new(MockBackend::default());
    let status = ui.create(WidgetKind::Label, None)?;
    let progress = ui.create(WidgetKind::ProgressBar, None)?;
    let save_button = ui.create(WidgetKind::Button, Some("Save"))?;

    let mut bindings = Bindings::new();

    // In your render/sync step, called as often as you like:
    bindings.text(&mut ui, status, &model.status_line())?;   // writes only on change
    bindings.value(&mut ui, progress, model.percent())?;
    bindings.enabled(&mut ui, save_button, model.is_dirty())?;
    assert_eq!(bindings.writes(), 3);
    assert_eq!(bindings.skipped(), 0);
    Ok(())
}
```

On an idle pass the same calls return `false` and perform zero widget
writes. `bindings.writes()`/`bindings.skipped()` let tests assert that (the
TODO board walkthrough does), and `bindings.clear()` forces a full refresh
after changing widgets outside the binding set.

## Step 1: The `Ui` manager underneath

`app::run` owns the window lifecycle; the reactive surface underneath is the
`Ui` manager. Headless tests, custom loops, and embedded flows drive it
directly:

```rust
use native_gui::prelude::*;

fn main() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());

    let window = ui.create(WidgetKind::Window, Some("Tutorial app"))?;
    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;
    ui.attach(window, root)?;
    ui.show(window)?;
    Ok(())
}
```

The shared native example shows the same tree in a real window:

```bash
cargo run --features gtk-backend --example gui_multi_widget
cargo run --features windows-backend --example gui_multi_widget
```

## Step 2: Create a window with two layout sections

Create a window and root container, then split content into a vertical and a horizontal section.

```rust
use native_gui::prelude::*;

fn main() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());

    let window = ui.create(WidgetKind::Window, Some("Tutorial app"))?;
    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;

    let top_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(top_row, ContainerDirection::Horizontal)?;

    let content = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(content, ContainerDirection::Vertical)?;

    ui.attach(window, root)?;
    ui.attach(root, top_row)?;
    ui.attach(root, content)?;
    Ok(())
}
```

## Step 3: Add controls

Add a title, a text area, a checkbox, a button, and a status label to the
layout from Step 2:

```rust,ignore
let title = ui.create(WidgetKind::Label, Some("native-gui tutorial"))?;
let input = ui.create(WidgetKind::TextArea, Some("type here\nsecond line"))?;
let enabled = ui.create(WidgetKind::Checkbox, Some("Enable actions"))?;
let run_button = ui.create(WidgetKind::Button, Some("Run"))?;
let status = ui.create(WidgetKind::Label, Some("Status: idle"))?;

ui.attach(top_row, title)?;
ui.attach(top_row, input)?;

ui.attach(content, enabled)?;
ui.attach(content, run_button)?;
ui.attach(content, status)?;
```

### Text input choices

- Use `WidgetKind::TextInput` for single-line values (names, short fields, compact forms).
- Use `WidgetKind::TextArea` for multiline editing (notes, descriptions, larger text blocks).
- Both widgets are updated through the same API: `Ui::set_text(widget_id, value)`.
- In event handling, both emit `UiEvent::TextChanged` when their contents change.

## Step 4: Add a native menu

Add a File menu with a Quit item, and attach it to the window from Step 2:

```rust,ignore
let file_menu = ui.create_menu()?;
let quit_item = ui.add_menu_item_with_shortcut(file_menu, "Quit", Some("Ctrl+Q"))?;
ui.attach_menu_to_window(window, file_menu)?;
```

Common shortcut formats: `Ctrl+Q`, `Ctrl+Shift+S`, `Alt+F4`, `F5`.

## Step 5: Add native dialogs

Create file-chooser and alert dialogs, set each alert's severity, and attach
them to the content column from Step 2:

```rust,ignore
let file_picker = ui.create(WidgetKind::FileChooserDialog, Some("Choose file…"))?;
let info_alert = ui.create(WidgetKind::AlertDialog, Some("Operation completed"))?;
let warning_alert = ui.create(WidgetKind::AlertDialog, Some("Check your input"))?;
let error_alert = ui.create(WidgetKind::AlertDialog, Some("Operation failed"))?;

ui.set_alert_level(info_alert, AlertLevel::Info)?;
ui.set_alert_level(warning_alert, AlertLevel::Warning)?;
ui.set_alert_level(error_alert, AlertLevel::Error)?;

ui.attach(content, file_picker)?;
ui.attach(content, info_alert)?;
ui.attach(content, warning_alert)?;
ui.attach(content, error_alert)?;
```

In your event routing, handle file chooser results by widget id:

```rust,ignore
let mut routes = Routes::new();
routes.on_event(file_picker, |event| match event {
    UiEvent::SelectionChanged { selected, .. } => Some(match selected {
        Some(path) => format!("selected file: {path}"),
        None => "file chooser canceled".to_owned(),
    }),
    _ => None,
});

ui.run_routed(&routes, |ui, message| {
    ui.set_text(status, &message)?;
    println!("{message}");
    Ok(LoopFlow::Continue)
})?;
```

`AlertDialog` uses system-native info/warning/error icons on GTK and Win32.

### Dialogs quick reference

| Widget | Create | Configure | Event | Native behavior |
|---|---|---|---|---|
| `FileChooserDialog` | `ui.create(WidgetKind::FileChooserDialog, Some("Choose file…"))` | `ui.set_text(...)` to change button label | `UiEvent::SelectionChanged { selected: Some(path) }` on pick, `None` on cancel | Opens platform file chooser dialog (GTK file chooser / Win32 open-file dialog) |
| `AlertDialog` | `ui.create(WidgetKind::AlertDialog, Some("Message"))` | `ui.set_alert_level(..., AlertLevel::{Info\|Warning\|Error})` and `ui.set_text(...)` | No dedicated event; click shows dialog | Uses platform-native alert dialog with system icon for selected severity |

## Step 6: Register callbacks

Register close, resize, and menu callbacks on the window and Quit item from
the earlier steps:

```rust,ignore
ui.on_window_close(window, || {
    println!("window closed");
})?;

ui.on_window_resize(window, |w, h| {
    println!("window resized: {w}x{h}");
})?;

ui.on_menu_item_selected(quit_item, || {
    println!("quit menu item selected");
})?;
```

## Step 7: Show the window and run the loop

Show the window and park the backend until it closes:

```rust,ignore
ui.show(window)?;

ui.run_until_closed_with(|_ui, event| {
    if let UiEvent::WindowClosed { .. } = event {
        println!("window closed");
    }
    Ok(LoopFlow::Continue)
})?;
```

`run_until_closed_with` parks the backend until an event arrives (no 16 ms
sleep loop), applies the layout/focus/callback bookkeeping first, and hands
the handler `&mut Ui`. `run_until_closed` is the event-only variant,
`dispatch_events`/`dispatch_events_with` drain what is queued without
blocking, and `run_routed`/`dispatch_routed` add `Routes` translation.
Application code normally never writes this loop itself: `app::run` owns it.

Putting the steps together, this is the full program. It uses `run_routed` so
the file chooser from Step 5 can update the status label; for a loop that
only watches raw events, use `run_until_closed_with` as shown above.

```rust,no_run
use native_gui::prelude::*;

fn main() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());

    let window = ui.create(WidgetKind::Window, Some("Tutorial app"))?;
    let root = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(root, ContainerDirection::Vertical)?;

    let top_row = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(top_row, ContainerDirection::Horizontal)?;

    let content = ui.create(WidgetKind::Container, None)?;
    ui.set_container_direction(content, ContainerDirection::Vertical)?;

    ui.attach(window, root)?;
    ui.attach(root, top_row)?;
    ui.attach(root, content)?;

    let title = ui.create(WidgetKind::Label, Some("native-gui tutorial"))?;
    let input = ui.create(WidgetKind::TextArea, Some("type here\nsecond line"))?;
    let enabled = ui.create(WidgetKind::Checkbox, Some("Enable actions"))?;
    let run_button = ui.create(WidgetKind::Button, Some("Run"))?;
    let status = ui.create(WidgetKind::Label, Some("Status: idle"))?;

    ui.attach(top_row, title)?;
    ui.attach(top_row, input)?;
    ui.attach(content, enabled)?;
    ui.attach(content, run_button)?;
    ui.attach(content, status)?;

    let file_menu = ui.create_menu()?;
    let quit_item = ui.add_menu_item_with_shortcut(file_menu, "Quit", Some("Ctrl+Q"))?;
    ui.attach_menu_to_window(window, file_menu)?;

    let file_picker = ui.create(WidgetKind::FileChooserDialog, Some("Choose file…"))?;
    let info_alert = ui.create(WidgetKind::AlertDialog, Some("Operation completed"))?;
    let warning_alert = ui.create(WidgetKind::AlertDialog, Some("Check your input"))?;
    let error_alert = ui.create(WidgetKind::AlertDialog, Some("Operation failed"))?;

    ui.set_alert_level(info_alert, AlertLevel::Info)?;
    ui.set_alert_level(warning_alert, AlertLevel::Warning)?;
    ui.set_alert_level(error_alert, AlertLevel::Error)?;

    ui.attach(content, file_picker)?;
    ui.attach(content, info_alert)?;
    ui.attach(content, warning_alert)?;
    ui.attach(content, error_alert)?;

    ui.on_window_close(window, || {
        println!("window closed");
    })?;

    ui.on_window_resize(window, |w, h| {
        println!("window resized: {w}x{h}");
    })?;

    ui.on_menu_item_selected(quit_item, || {
        println!("quit menu item selected");
    })?;

    let mut routes = Routes::new();
    routes.on_event(file_picker, |event| match event {
        UiEvent::SelectionChanged { selected, .. } => Some(match selected {
            Some(path) => format!("selected file: {path}"),
            None => "file chooser canceled".to_owned(),
        }),
        _ => None,
    });

    ui.show(window)?;

    ui.run_routed(&routes, |ui, message| {
        ui.set_text(status, &message)?;
        println!("{message}");
        Ok(LoopFlow::Continue)
    })?;

    Ok(())
}
```

## Workflow examples

Once the small tutorial app works, use the executable examples as your next
layer of documentation:

```bash
# A sortable/filterable DataGrid with indexed selection and activation.
cargo run --features gtk-backend --example gui_widget_data_grid
cargo run --example mock_widget_data_grid

# The editor built on Native GUI itself.
cargo run --features gtk-backend --example gui_wysiwyg_editor
cargo run --example mock_wysiwyg_editor

# The drawing board editor: palette, brush size, canvas drawing, save flow.
cargo run --features gtk-backend --example gui_drawing_board
cargo run --example mock_drawing_board
```

The [examples index](../examples-index.md) maps each workflow to its native and
Mock entry point. The [widget reference](../reference/widget-reference.md) documents the
shared setters and events; the [testing matrix](../quality/testing-matrix.md) shows which
commands belong to compile, Mock, native-smoke, and screenshot validation.

## Complete runnable references

- First app from this tutorial: `apps/native-gui-examples/examples/first_app.rs`
- Project scaffold built on the same APIs: [`starter-template/`](../../starter-template)
- Background color demo (all widget kinds): `apps/native-gui-examples/examples/gui_widget_background_colors.rs`
- Multi-widget baseline demo: `apps/native-gui-examples/examples/gui_multi_widget.rs`
- Vulkan canvas host demo: `apps/native-gui-examples/examples/gui_widget_vulkan_canvas.rs`
- Spin-control demo (checkbox + speed): `apps/native-gui-examples/examples/gui_spin_control.rs`
- DataList widget demo: `apps/native-gui-examples/examples/gui_widget_data_list.rs`
- DataGrid widget demo: `apps/native-gui-examples/examples/gui_widget_data_grid.rs`
- File chooser dialog widget demo: `apps/native-gui-examples/examples/gui_widget_file_chooser_dialog.rs`
- Alert dialog widget demo: `apps/native-gui-examples/examples/gui_widget_alert_dialog.rs`
- Event dispatch flow: `apps/native-gui-examples/examples/gui_event_dispatch.rs`
- Native menu flow: `apps/native-gui-examples/examples/gui_menu_example.rs`
- Drawing Board app shell pair: `apps/native-gui-examples/examples/gui_drawing_board.rs` + `apps/native-gui-examples/examples/mock_drawing_board.rs`
- Container directions side-by-side: `apps/native-gui-examples/examples/gui_widget_container_directions.rs`
- Headless widget coverage: `crates/native-gui/tests/functional_flow.rs` (Mock backend)

### Thumbnail grids and background work

`gui_photo_gallery` is the reference pattern for work that is too slow for the
UI thread: worker threads (`ThumbnailPool`, capped at two decoders) read and
downscale images, post progress through a `UiProxy`, and travel results back;
the UI thread drains the events on its event loop (waking via `wake_handle` where supported, plus bounded timer ticks as a uniform cross-backend cadence), applies only results from the live
generation, and shows tiles as each thumbnail arrives. Ratings and favorites
round-trip through a versioned, atomically written store under
`Ui::app_data_dir()`. Run the native pair with
`cargo run --features windows-backend --example gui_photo_gallery` (or
`gtk-backend` on Linux), the headless twin with
`cargo run --example mock_photo_gallery`, and pin a folder for screenshot runs
with `NATIVE_GUI_GALLERY_FOLDER=<dir>`.

### Loading WYSIWYG design documents

Designs saved by the WYSIWYG editor use a versioned `.native-gui-design.json` schema.
Any app can load one through the backend-agnostic editor core. Depend on that
core with `native-gui-builder = { path = "../native-gui-builder" }` and use its
`wysiwyg` module:

```rust,ignore
use native_gui_builder::wysiwyg::json;

fn load_design(path: &std::path::Path) {
    let source = std::fs::read_to_string(path).expect("read design");
    match json::load(&source) {
        Ok(doc) => println!("{} node(s) in \"{}\"", doc.nodes.len(), doc.window.title),
        Err(errors) => {
            for error in errors {
                eprintln!("{}: {}", error.path, error.message);
            }
        }
    }
}
```

The loader refuses unknown kinds, unknown fields, and unsupported schema
versions with path-addressed errors, so files from newer editor builds fail
loudly instead of being opened lossily. To import a design produced by the
editor, pass its `.native-gui-design.json` path to your application and apply the
returned `DesignDocument` through the shared preview pipeline:

```rust,ignore
let source = std::fs::read_to_string("design.native-gui-design.json")?;
let document = native_gui_builder::wysiwyg::json::load(&source)
    .map_err(|errors| {
        errors
            .into_iter()
            .map(|error| format!("{}: {}", error.path, error.message))
            .collect::<Vec<_>>()
            .join("; ")
    })?;
let widget_ids = native_gui_builder::wysiwyg::preview::apply_preview(&mut ui, &document)?;
println!("imported {} node(s)", widget_ids.len());
```

The native shell writes designs under the application data directory when you
choose **File > Save**. The headless import/export path is exercised by
`cargo run --example mock_wysiwyg_editor`.

Run data widget demos directly:

```bash
cargo run --features gtk-backend --example gui_widget_data_list
cargo run --features gtk-backend --example gui_widget_data_grid
cargo run --features windows-backend --example gui_widget_data_list
cargo run --features windows-backend --example gui_widget_data_grid
```

Run dialog demos directly:

```bash
cargo run --features gtk-backend --example gui_widget_file_chooser_dialog
cargo run --features gtk-backend --example gui_widget_alert_dialog
cargo run --features windows-backend --example gui_widget_file_chooser_dialog
cargo run --features windows-backend --example gui_widget_alert_dialog
```

### Vulkan renderer integration note

If you use `WidgetKind::VulkanCanvas`, call `Ui::vulkan_canvas_handle(canvas_id)` to get backend-native surface data.

- `VulkanCanvasHandle::Win32 { hwnd, hinstance }`: use `vk::Win32SurfaceCreateInfoKHR`.
- `VulkanCanvasHandle::Wayland { surface, display }`: use `vk::WaylandSurfaceCreateInfoKHR`.
- `VulkanCanvasHandle::X11 { window, display }`: use `vk::XlibSurfaceCreateInfoKHR`.
- `VulkanCanvasHandle::Mock { .. }`: mock backend only, no real Vulkan surface.

The `gui_widget_vulkan_canvas` example includes a full Vulkan render path under `--features <backend>,vulkan-demo` and animates a colored cube in the canvas.

## Common mistakes

- Calling native examples without platform feature flags.
- Attaching children to widgets that are not valid parents.
- Expecting events before entering a backend loop or dispatch cycle.
- Registering menu callbacks before creating/adding that menu item.

## Next steps

- [Cookbook](cookbook.md) — copy-paste recipes for dialogs, persistence, background work, menus, and theming.
- [Widget reference](../reference/widget-reference.md) — every widget, setter, and event with backend notes.
- [Examples index](../examples-index.md) — runnable app, API, and widget examples, with their headless twins.
- [Testing matrix](../quality/testing-matrix.md) — which commands belong to compile, Mock, native-smoke, and screenshot validation.
- Add app-specific event handlers in your dispatch closure.
- Keep UI tree creation shared; backend selection stays platform-gated.
- Add CI checks for your own examples with `cargo check --examples`.
