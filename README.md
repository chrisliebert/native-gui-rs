# native-gui-rs

[![CI](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml)

A Rust GUI library with a shared widget API and native platform backends:

- **Windows** backend: `windows-rs` (Win32 API)
- **Linux** backend: `gtk4-rs`
- **Mock** backend: fast, headless testing and CI-friendly flows

Define UI once, then run the same widget graph on Linux and Windows.

## What you get

- Shared widget model (`Window`, `Container`, `Label`, `Button`, `TextInput`, `Checkbox`, `ComboBox`, `ProgressBar`, `DataList`, `DataGrid`)
- Shared event model (`UiEvent`) with polling and dispatch
- Window callbacks (`on_window_close`, `on_window_resize`)
- Native menu APIs with selection callbacks
- Container direction control (`Vertical` / `Horizontal`)
- Data list/grid content APIs (`set_data_list_items`, `set_data_grid_rows`)
- Cross-widget clipboard APIs for data widgets (`copy_to_clipboard`, `paste_from_clipboard`)

### Menu shortcut format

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
cargo run --features windows-backend --example gui_widget_window
cargo run --features windows-backend --example gui_widget_container
cargo run --features windows-backend --example gui_widget_label
cargo run --features windows-backend --example gui_widget_button
cargo run --features windows-backend --example gui_widget_text_input
cargo run --features windows-backend --example gui_widget_checkbox
cargo run --features windows-backend --example gui_widget_combo_box
cargo run --features windows-backend --example gui_widget_progress_bar
cargo run --features windows-backend --example gui_widget_data_list
cargo run --features windows-backend --example gui_widget_data_grid
cargo run --features windows-backend --example gui_widget_container_directions
cargo run --features windows-backend --example gui_menu_example
cargo run --features windows-backend --example gui_event_dispatch
cargo run --features windows-backend --example gui_calculator
```

```bash
cargo run --features gtk-backend --example gui_widget_window
cargo run --features gtk-backend --example gui_widget_container
cargo run --features gtk-backend --example gui_widget_label
cargo run --features gtk-backend --example gui_widget_button
cargo run --features gtk-backend --example gui_widget_text_input
cargo run --features gtk-backend --example gui_widget_checkbox
cargo run --features gtk-backend --example gui_widget_combo_box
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

- [Tutorial](docs/tutorial.md)
- [User Stories](docs/user-stories.md)
- [Test Plan](docs/test-plan.md)
