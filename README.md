# native-gui-rs

[![CI](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml)

A Rust GUI library with a shared widget API and native platform backends:

- **Windows** backend: `windows-rs` (Win32 API)
- **Linux** backend: `gtk4-rs`
- **Mock** backend: fast, headless testing and CI-friendly flows

Define UI once, then run the same widget graph on Linux and Windows.

## What you get

- Shared widget model (`Window`, `Container`, `Label`, `Button`, `FileChooserDialog`, `AlertDialog`, `TextInput`, `TextArea`, `VulkanCanvas`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`)
- Shared event model (`UiEvent`) with polling and dispatch
- Window callbacks (`on_window_close`, `on_window_resize`)
- Native menu APIs with selection callbacks
- Container direction control (`Vertical` / `Horizontal`)
- Container scroll control (`set_container_scroll` for vertical/horizontal scroll)
- Dialog widget APIs (`FileChooserDialog`, `AlertDialog`, `set_alert_level`)
- Data widget content APIs (`set_data_list_items`, `set_data_grid_rows`)
- Clipboard APIs for data widgets (`copy_to_clipboard`, `paste_from_clipboard`)

### Dialog widgets

- Use `FileChooserDialog` to open the platform file picker.
- File chooser selection is reported via `UiEvent::SelectionChanged { selected: Option<String> }`.
- Use `AlertDialog` for native alerts and set severity with `Ui::set_alert_level(...)`.
- Supported alert levels: `AlertLevel::Info`, `AlertLevel::Warning`, `AlertLevel::Error`.
- GTK and Win32 backends map alert levels to system-native message types/icons.

| Widget | Create | Configure | Event | Native behavior |
|---|---|---|---|---|
| `FileChooserDialog` | `ui.create(WidgetKind::FileChooserDialog, Some("Choose file…"))` | `ui.set_text(...)` to change button label | `UiEvent::SelectionChanged { selected: Some(path) }` on pick, `None` on cancel | Opens platform file chooser dialog (GTK file chooser / Win32 open-file dialog) |
| `AlertDialog` | `ui.create(WidgetKind::AlertDialog, Some("Message"))` | `ui.set_alert_level(..., AlertLevel::{Info\|Warning\|Error})` and `ui.set_text(...)` | No dedicated event; click shows dialog | Uses platform-native alert dialog with system icon for selected severity |

### Text input choices

- Use `TextInput` for single-line values (short fields and compact forms).
- Use `TextArea` for multiline editing with word wrap (notes, descriptions, and longer text).
- Both are updated with `Ui::set_text(...)` and emit `UiEvent::TextChanged`.

### Vulkan canvas

- Use `VulkanCanvas` as a native drawable host area for Vulkan rendering.
- Typical setup: create `VulkanCanvas`, size it with `Ui::set_size(...)`, then attach it to a container/window.
- Retrieve backend-native host handle info with `Ui::vulkan_canvas_handle(widget_id)`.
- See `examples/gui_widget_vulkan_canvas.rs` for embedded Vulkan cube-renderer code.
- Enable the example renderer code with feature flag `vulkan-demo`.

#### ash surface wiring sketch

```rust
use ash::vk;
use native_gui_rs::VulkanCanvasHandle;

let handle = ui.vulkan_canvas_handle(canvas_id)?;

match handle {
  VulkanCanvasHandle::Win32 { hwnd, hinstance } => {
    let create_info = vk::Win32SurfaceCreateInfoKHR::default()
      .hwnd(hwnd as vk::HWND)
      .hinstance(hinstance as vk::HINSTANCE);
    let _ = create_info;
  }
  VulkanCanvasHandle::Wayland { surface, display } => {
    let create_info = vk::WaylandSurfaceCreateInfoKHR::default()
      .surface(surface as *mut vk::wl_surface)
      .display(display as *mut vk::wl_display);
    let _ = create_info;
  }
  VulkanCanvasHandle::X11 { window, display } => {
    let create_info = vk::XlibSurfaceCreateInfoKHR::default()
      .window(window as vk::Window)
      .dpy(display as *mut vk::Display);
    let _ = create_info;
  }
  VulkanCanvasHandle::Mock { .. } => {
    // No native Vulkan surface on the mock backend.
  }
}
```

Notes:
- Win32 and Linux (Wayland/X11) are returned explicitly via `VulkanCanvasHandle` variants.
- The Vulkan demo example (`gui_widget_vulkan_canvas`) now sets up instance/surface/device/swapchain/pipeline and renders an animated cube when `vulkan-demo` is enabled.

### Menu shortcut formats

Use `Ui::add_menu_item_with_shortcut(menu_id, "Label", Some("Shortcut"))`.

Supported patterns:

- `Ctrl+Q`
- `Ctrl+Shift+S`
- `Alt+F4`
- `F5`

Supported modifiers: `Ctrl`, `Shift`, `Alt`.
Supported keys: letters/numbers, function keys (`F1`..`F24`), and named keys (`Enter`, `Escape`, `Tab`, `Space`, `Delete`).

## Quick start

### 1) Validate your environment

```bash
cargo test
```

### 2) Run portable mock demo

```bash
cargo run --example mock_demo
```

### 3) Run native GUI examples

Linux:

```bash
cargo run --features gtk-backend --example gui_widget_background_colors
```

Windows:

```bash
cargo run --features windows-backend --example gui_widget_background_colors
```

### 4) Run the GUI builder tool

Linux:

```bash
cargo run --features gtk-backend --bin gui_builder_app
```

Windows:

```bash
cargo run --features windows-backend --bin gui_builder_app
```

### 5) Follow the tutorial

- [Tutorial](docs/tutorial.md)

## Architecture

- `Ui<B: Backend>` is the cross-platform UI builder/manager.
- `Backend` trait defines native operations for widget/menu creation, updates (`set_text`, `set_checked`, `set_size`, `set_position`, `set_alert_level`, data list/grid setters), layout, and event polling.
- Native backends:
  - `backend::linux_gtk::GtkBackend` (Linux + `gtk-backend` feature)
  - `backend::windows_win32::Win32Backend` (Windows + `windows-backend` feature)
- `backend::mock::MockBackend` is used for tests and no-GUI examples.

## Build and run

## Example index

### Widget basics

- `gui_multi_widget` — generic multi-widget baseline
- `gui_widget_window`
- `gui_widget_container`
- `gui_widget_container_scroll`
- `gui_widget_container_directions`
- `gui_widget_label`
- `gui_widget_button`
- `gui_widget_radio_button`
- `gui_widget_slider`
- `gui_widget_spin_box`
- `gui_widget_separator`
- `gui_widget_group_box`
- `gui_widget_tabs`
- `gui_widget_image`
- `gui_widget_date_picker`
- `gui_widget_link_label`
- `gui_widget_list_view`
- `gui_widget_tree_view`
- `gui_widget_split_pane`
- `gui_widget_file_chooser_dialog`
- `gui_widget_alert_dialog`
- `gui_widget_text_input`
- `gui_widget_text_area`
- `gui_widget_checkbox`
- `gui_widget_combo_box`
- `gui_widget_progress_bar`
- `gui_spin_control` — checkbox + speed selector control pattern

### Data widgets

- `gui_widget_data_list`
- `gui_widget_data_grid`

### Rendering / graphics

- `gui_widget_vulkan_canvas`
  - Real Vulkan path: `cargo run --features <backend-feature>,vulkan-demo --example gui_widget_vulkan_canvas`

### Events and menus

- `gui_event_dispatch`
- `gui_menu_example`

### App-style demo

- `gui_calculator`

### Tool binary

- `gui_builder_app` — MVP WYSIWYG-style builder with live preview, generated code, and JSON save/load
  - Run: `cargo run --features <backend-feature> --bin gui_builder_app`

### Styling demo

- `gui_widget_background_colors`

### Mock / headless examples

- `mock_demo`
- `mock_widget_window`
- `mock_widget_container`
- `mock_widget_label`
- `mock_widget_button`
- `mock_widget_radio_button`
- `mock_widget_slider`
- `mock_widget_spin_box`
- `mock_widget_separator`
- `mock_widget_group_box`
- `mock_widget_tabs`
- `mock_widget_image`
- `mock_widget_date_picker`
- `mock_widget_link_label`
- `mock_widget_list_view`
- `mock_widget_tree_view`
- `mock_widget_split_pane`
- `mock_widget_text_input`
- `mock_widget_text_area`
- `mock_widget_vulkan_canvas`
- `mock_widget_checkbox`
- `mock_widget_combo_box`
- `mock_widget_alert_dialog`
- `mock_widget_progress_bar`
- `mock_widget_data_list`
- `mock_widget_data_grid`

Tip: run all native examples with `./scripts/run_widget_examples.sh`, and all mock examples with `./scripts/run_mock_widget_examples.sh`.

### Example matrix

| Example | Purpose | Backends |
|---|---|---|
| `gui_multi_widget` | Generic multi-widget baseline | GTK, Win32 |
| `gui_spin_control` | Spin checkbox + speed selector pattern | GTK, Win32 |
| `gui_widget_vulkan_canvas` | Vulkan host canvas and renderer integration | GTK, Win32 (`vulkan-demo` for animated cube) |
| `gui_builder_app` (`--bin`) | MVP GUI builder with live preview, generated Rust UI code, and JSON save/load | GTK, Win32 |
| `gui_event_dispatch` | Event polling and dispatch flow | GTK, Win32 |
| `gui_menu_example` | Native menu and menu-item callbacks | GTK, Win32 |
| `gui_widget_data_list` | Data list population/updates | GTK, Win32 |
| `gui_widget_data_grid` | Data grid row updates | GTK, Win32 |
| `mock_demo` | Headless shared API smoke/demo | Mock |

### Run tests (portable)

```bash
cargo test
```

### Run mock example (all widget types)

```bash
cargo run --example mock_demo
```

### Per-widget mock examples

```bash
cargo run --example mock_widget_window
cargo run --example mock_widget_container
cargo run --example mock_widget_label
cargo run --example mock_widget_button
cargo run --example mock_widget_radio_button
cargo run --example mock_widget_slider
cargo run --example mock_widget_spin_box
cargo run --example mock_widget_separator
cargo run --example mock_widget_group_box
cargo run --example mock_widget_tabs
cargo run --example mock_widget_image
cargo run --example mock_widget_date_picker
cargo run --example mock_widget_link_label
cargo run --example mock_widget_list_view
cargo run --example mock_widget_tree_view
cargo run --example mock_widget_split_pane
cargo run --example mock_widget_text_input
cargo run --example mock_widget_text_area
cargo run --example mock_widget_vulkan_canvas
cargo run --example mock_widget_checkbox
cargo run --example mock_widget_combo_box
cargo run --example mock_widget_alert_dialog
cargo run --example mock_widget_progress_bar
cargo run --example mock_widget_data_list
cargo run --example mock_widget_data_grid
```

Or run them all in sequence:

```bash
./scripts/run_mock_widget_examples.sh
```

### Automated screenshots for docs

Generate screenshots for every native `gui_widget_*` example and save them under `docs/screenshots/widgets`:

```bash
./scripts/capture_gui_widget_screenshots.sh
```

Useful options:

```bash
./scripts/capture_gui_widget_screenshots.sh --output-dir docs/screenshots/widgets --delay 3
./scripts/capture_gui_widget_screenshots.sh --feature gtk-backend
```

Notes:
- On headless Linux CI, the script auto-uses `xvfb-run` when `DISPLAY` is not set.
- Requires one screenshot tool: `import` (ImageMagick), `scrot`, or `gnome-screenshot`.
- For each example it runs `cargo run`, captures a screenshot, then sends a graceful stop signal automatically.

### Native examples (shared code)

```bash
cargo run --features windows-backend --example gui_widget_background_colors
cargo run --features gtk-backend --example gui_widget_background_colors
```

### Per-widget native examples (shared code)

Same example source works on both backends. Run with the feature for your platform:

```bash
cargo run --features windows-backend --example gui_multi_widget
cargo run --features windows-backend --example gui_widget_window
cargo run --features windows-backend --example gui_widget_container
cargo run --features windows-backend --example gui_widget_container_scroll
cargo run --features windows-backend --example gui_widget_label
cargo run --features windows-backend --example gui_widget_button
cargo run --features windows-backend --example gui_widget_radio_button
cargo run --features windows-backend --example gui_widget_slider
cargo run --features windows-backend --example gui_widget_spin_box
cargo run --features windows-backend --example gui_widget_separator
cargo run --features windows-backend --example gui_widget_group_box
cargo run --features windows-backend --example gui_widget_tabs
cargo run --features windows-backend --example gui_widget_image
cargo run --features windows-backend --example gui_widget_date_picker
cargo run --features windows-backend --example gui_widget_link_label
cargo run --features windows-backend --example gui_widget_list_view
cargo run --features windows-backend --example gui_widget_tree_view
cargo run --features windows-backend --example gui_widget_split_pane
cargo run --features windows-backend --example gui_widget_file_chooser_dialog
cargo run --features windows-backend --example gui_widget_alert_dialog
cargo run --features windows-backend --example gui_widget_text_input
cargo run --features windows-backend --example gui_widget_text_area
cargo run --features windows-backend --example gui_widget_vulkan_canvas
# Animated Vulkan cube renderer path:
cargo run --features windows-backend,vulkan-demo --example gui_widget_vulkan_canvas
cargo run --features windows-backend --example gui_widget_checkbox
cargo run --features windows-backend --example gui_widget_combo_box
cargo run --features windows-backend --example gui_spin_control
cargo run --features windows-backend --example gui_widget_progress_bar
cargo run --features windows-backend --example gui_widget_data_list
cargo run --features windows-backend --example gui_widget_data_grid
cargo run --features windows-backend --example gui_widget_container_directions
cargo run --features windows-backend --example gui_menu_example
cargo run --features windows-backend --example gui_event_dispatch
cargo run --features windows-backend --example gui_calculator
```

```bash
cargo run --features gtk-backend --example gui_multi_widget
cargo run --features gtk-backend --example gui_widget_window
cargo run --features gtk-backend --example gui_widget_container
cargo run --features gtk-backend --example gui_widget_container_scroll
cargo run --features gtk-backend --example gui_widget_label
cargo run --features gtk-backend --example gui_widget_button
cargo run --features gtk-backend --example gui_widget_radio_button
cargo run --features gtk-backend --example gui_widget_slider
cargo run --features gtk-backend --example gui_widget_spin_box
cargo run --features gtk-backend --example gui_widget_separator
cargo run --features gtk-backend --example gui_widget_group_box
cargo run --features gtk-backend --example gui_widget_tabs
cargo run --features gtk-backend --example gui_widget_image
cargo run --features gtk-backend --example gui_widget_date_picker
cargo run --features gtk-backend --example gui_widget_link_label
cargo run --features gtk-backend --example gui_widget_list_view
cargo run --features gtk-backend --example gui_widget_tree_view
cargo run --features gtk-backend --example gui_widget_split_pane
cargo run --features gtk-backend --example gui_widget_file_chooser_dialog
cargo run --features gtk-backend --example gui_widget_alert_dialog
cargo run --features gtk-backend --example gui_widget_text_input
cargo run --features gtk-backend --example gui_widget_text_area
cargo run --features gtk-backend --example gui_widget_vulkan_canvas
# Animated Vulkan cube renderer path:
cargo run --features gtk-backend,vulkan-demo --example gui_widget_vulkan_canvas
cargo run --features gtk-backend --example gui_widget_checkbox
cargo run --features gtk-backend --example gui_widget_combo_box
cargo run --features gtk-backend --example gui_spin_control
cargo run --features gtk-backend --example gui_widget_progress_bar
cargo run --features gtk-backend --example gui_widget_data_list
cargo run --features gtk-backend --example gui_widget_data_grid
cargo run --features gtk-backend --example gui_widget_container_directions
cargo run --features gtk-backend --example gui_menu_example
cargo run --features gtk-backend --example gui_event_dispatch
cargo run --features gtk-backend --example gui_calculator
```

Or run them all in sequence on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

```bat
scripts\run_windows_widget_examples.bat
```

Or run the event-dispatch example with platform auto-detection:

```bash
./scripts/run_event_dispatch_example.sh
```

### Run all per-widget native examples (current platform)

```bash
./scripts/run_widget_examples.sh
```

### Run all per-widget mock examples

```bash
./scripts/run_mock_widget_examples.sh
```

## CI coverage

The GitHub Actions matrix runs on Linux and Windows:

- **Linux**: `cargo test`, `cargo check --examples`, and `bash scripts/run_mock_widget_examples.sh`.
- **Windows**: `cargo test`, `cargo check --examples`, `cargo check --examples --features windows-backend`, and `cargo test --no-default-features --features windows-backend`.

## Contributing

Before opening a pull request, run the same checks locally where possible:

```bash
cargo test
cargo check --examples
bash scripts/run_mock_widget_examples.sh
```

On Windows, also run:

```bash
cargo check --examples --features windows-backend
cargo test --no-default-features --features windows-backend
```

And run all Windows per-widget examples:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

## Notes

- Native backends are feature-gated to keep default builds portable.
- The GTK backend requires GTK4 development libraries installed on Linux.
- The Win32 backend is compiled only on Windows targets.

## Additional docs

- [Changelog](CHANGELOG.md)
- [Tutorial](docs/tutorial.md)
- [User Stories](docs/user-stories.md)
- [Test Plan](docs/test-plan.md)
- [Widget Reference](docs/widget-reference.md)
- [Widget Screenshot Gallery](docs/widget-screenshot-gallery.md)
- [Widget Expansion Roadmap](docs/widget-expansion-roadmap.md)
- [Release Checklist](docs/release-checklist.md)
