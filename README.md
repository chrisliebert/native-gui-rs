# native-gui-rs

[![CI](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml)

A Rust GUI library with a shared widget API and native platform backends:

- **Windows** backend: `windows-rs` (Win32 API)
- **Linux** backend: `gtk4-rs`
- **Mock** backend: fast, headless testing and CI-friendly flows

Define UI once, then run the same widget graph on Linux and Windows.

## What you get

- Shared widget model (`Window`, `Container`, `Label`, `Button`, `TextInput`, `TextArea`, `VulkanCanvas`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`)
- Shared event model (`UiEvent`) with polling and dispatch
- Window callbacks (`on_window_close`, `on_window_resize`)
- Native menu APIs with selection callbacks
- Container direction control (`Vertical` / `Horizontal`)
- Container scroll control (`set_container_scroll` for vertical/horizontal scroll)
- Data widget content APIs (`set_data_list_items`, `set_data_grid_rows`)
- Clipboard APIs for data widgets (`copy_to_clipboard`, `paste_from_clipboard`)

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

### 4) Follow the tutorial

- [Tutorial](docs/tutorial.md)

## Architecture

- `Ui<B: Backend>` is the cross-platform UI builder/manager.
- `Backend` trait defines native operations for widget/menu creation, updates (`set_text`, `set_checked`, `set_size`, `set_position`, data list/grid setters), layout, and event polling.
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

### Styling demo

- `gui_widget_background_colors`

### Mock / headless examples

- `mock_demo`
- `mock_widget_window`
- `mock_widget_container`
- `mock_widget_label`
- `mock_widget_button`
- `mock_widget_text_input`
- `mock_widget_text_area`
- `mock_widget_vulkan_canvas`
- `mock_widget_checkbox`
- `mock_widget_combo_box`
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
cargo run --example mock_widget_text_input
cargo run --example mock_widget_text_area
cargo run --example mock_widget_vulkan_canvas
cargo run --example mock_widget_checkbox
cargo run --example mock_widget_combo_box
cargo run --example mock_widget_progress_bar
cargo run --example mock_widget_data_list
cargo run --example mock_widget_data_grid
```

Or run them all in sequence:

```bash
./scripts/run_mock_widget_examples.sh
```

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
- [Release Checklist](docs/release-checklist.md)
