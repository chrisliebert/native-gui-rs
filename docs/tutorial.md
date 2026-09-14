# Tutorial

This tutorial walks through building a small cross-platform UI with:

- a window and container hierarchy
- horizontal and vertical container layouts
- text and checkbox updates
- native file chooser and alert dialogs
- window and menu callbacks
- shared event dispatch

The same desktop app structure works with GTK (Linux) and Win32 (Windows), with Cocoa parity in development. Android and iOS are future v2+ targets: their hosts will drive lifecycle callbacks rather than using the desktop blocking event loop shown here. See the [mobile platform plan](mobile-platform-five-year-plan.md) before designing shared code for those targets.

For the full documentation map and source-of-truth rules, see
[docs/README.md](README.md).

## Prerequisites

- Rust toolchain (`cargo`, `rustc`)
- Linux: GTK4 development libraries + `--features gtk-backend`
- Windows: `--features windows-backend`

This tutorial uses desktop filesystem paths and desktop menu/event-loop semantics. A future mobile application should use the planned opaque resource-handle and host-driven lifecycle APIs instead of assuming that a selected document is a filesystem path or that Rust owns the process event loop.

## Step 1: Start from a minimal native example

Use the existing shared native example as a baseline:

```bash
cargo run --features gtk-backend --example gui_multi_widget
cargo run --features windows-backend --example gui_multi_widget
```

## Step 2: Create a window with two layout sections

Create a window and root container, then split content into a vertical and a horizontal section.

```rust
use native_gui_rs::{ContainerDirection, Ui, WidgetKind};

let mut ui = Ui::new(backend);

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
```

## Step 3: Add controls

```rust
let title = ui.create(WidgetKind::Label, Some("native-gui-rs tutorial"))?;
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

```rust
let file_menu = ui.create_menu()?;
let quit_item = ui.add_menu_item_with_shortcut(file_menu, "Quit", Some("Ctrl+Q"))?;
ui.attach_menu_to_window(window, file_menu)?;
```

Common shortcut formats: `Ctrl+Q`, `Ctrl+Shift+S`, `Alt+F4`, `F5`.

## Step 5: Add native dialogs

```rust
use native_gui_rs::AlertLevel;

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

In your event dispatch closure, handle file chooser results:

```rust
ui.dispatch_events(|event| {
    if let UiEvent::SelectionChanged { widget_id, selected, .. } = event {
        if widget_id == file_picker {
            match selected {
                Some(path) => println!("selected file: {path}"),
                None => println!("file chooser canceled"),
            }
        }
    }
})?;
```

`AlertDialog` uses system-native info/warning/error icons on GTK and Win32.

### Dialogs quick reference

| Widget | Create | Configure | Event | Native behavior |
|---|---|---|---|---|
| `FileChooserDialog` | `ui.create(WidgetKind::FileChooserDialog, Some("Choose file…"))` | `ui.set_text(...)` to change button label | `UiEvent::SelectionChanged { selected: Some(path) }` on pick, `None` on cancel | Opens platform file chooser dialog (GTK file chooser / Win32 open-file dialog) |
| `AlertDialog` | `ui.create(WidgetKind::AlertDialog, Some("Message"))` | `ui.set_alert_level(..., AlertLevel::{Info\|Warning\|Error})` and `ui.set_text(...)` | No dedicated event; click shows dialog | Uses platform-native alert dialog with system icon for selected severity |

## Step 6: Register callbacks

```rust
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

## Step 7: Show window and dispatch events

```rust
ui.show(window)?;

let handled = ui.dispatch_events(|event| {
    println!("event: {event:?}");
})?;

println!("dispatched {handled} queued events");
```

On GTK and Win32, use the platform backend event loop helper from `examples/common/platform_backend.rs` in native examples.

## Step 8: Pick a complete workflow

Once the small tutorial app works, use the executable examples as your next
layer of documentation:

```bash
# A sortable/filterable DataGrid with indexed selection and activation.
cargo run --features gtk-backend --example gui_widget_data_grid
cargo run --example mock_widget_data_grid

# The editor built on native-gui-rs itself.
cargo run --features gtk-backend --example gui_wysiwyg_editor
cargo run --example mock_wysiwyg_editor

# The MS Paint-style editor: palette, brush size, canvas drawing, save flow.
cargo run --features gtk-backend --example gui_paint
cargo run --example mock_paint
```

The [example gallery](example-gallery.md) maps each workflow to its native and
Mock entry point. The [widget reference](widget-reference.md) documents the
shared setters and events; the [testing matrix](testing-matrix.md) shows which
commands belong to compile, Mock, native-smoke, and screenshot validation.

## Complete runnable references

- Background color demo (all widget kinds): `examples/gui_widget_background_colors.rs`
- Multi-widget baseline demo: `examples/gui_multi_widget.rs`
- Vulkan canvas host demo: `examples/gui_widget_vulkan_canvas.rs`
- Spin-control demo (checkbox + speed): `examples/gui_spin_control.rs`
- DataList widget demo: `examples/gui_widget_data_list.rs`
- DataGrid widget demo: `examples/gui_widget_data_grid.rs`
- File chooser dialog widget demo: `examples/gui_widget_file_chooser_dialog.rs`
- Alert dialog widget demo: `examples/gui_widget_alert_dialog.rs`
- Event dispatch flow: `examples/gui_event_dispatch.rs`
- Native menu flow: `examples/gui_menu_example.rs`
- Paint app shell pair: `examples/gui_paint.rs` + `examples/mock_paint.rs`
- Container directions side-by-side: `examples/gui_widget_container_directions.rs`
- Headless widget coverage: `tests/functional_flow.rs` (Mock backend)

### Thumbnail grids and background work

`gui_photo_gallery` is the reference pattern for work that is too slow for the
UI thread: worker threads (`ThumbnailPool`, capped at two decoders) read and
downscale images, post progress through a `UiProxy`, and travel results back;
the UI thread drains the events on its event loop (bounded polling ticks where
the platform wake hook is still pending), applies only results from the live
generation, and shows tiles as each thumbnail arrives. Ratings and favorites
round-trip through a versioned, atomically written store under
`Ui::app_data_dir()`. Run the native pair with
`cargo run --features windows-backend --example gui_photo_gallery` (or
`gtk-backend` on Linux), the headless twin with
`cargo run --example mock_photo_gallery`, and pin a folder for screenshot runs
with `NGRS_GALLERY_FOLDER=<dir>`.

### Loading WYSIWYG design documents

Designs saved by the WYSIWYG editor use a versioned `.ngrs-design.json` schema.
Any app can load one through the backend-agnostic editor core:

```rust
//! `examples/common/wysiwyg_editor` is an example module; in an app, copy the
//! module (or the needed files) and declare it the same way.
#[path = "common/wysiwyg_editor/mod.rs"]
mod wysiwyg_editor;

fn load_design(path: &std::path::Path) {
    let source = std::fs::read_to_string(path).expect("read design");
    match wysiwyg_editor::json::load(&source) {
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
editor, pass its `.ngrs-design.json` path to your application and apply the
returned `DesignDocument` through the shared preview pipeline:

```rust
let source = std::fs::read_to_string("design.ngrs-design.json")?;
let document = wysiwyg_editor::json::load(&source)
    .map_err(|errors| errors.into_iter().map(|error| error.to_string()).collect::<Vec<_>>().join("; "))?;
let widget_ids = wysiwyg_editor::preview::apply_preview(&mut ui, &document)?;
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

- Add app-specific event handlers in your dispatch closure.
- Keep UI tree creation shared; backend selection stays platform-gated.
- Add CI checks for your own examples with `cargo check --examples`.
