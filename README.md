# native-gui-rs

[![CI](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/chris/native-gui-rs/actions/workflows/ci.yml)

A Rust GUI library that uses native platform APIs:

- **Windows** backend uses `windows-rs` (Win32 API)
- **Linux** backend uses `gtk4-rs`

This crate provides an abstraction layer over a common set of widget types and delegates rendering/behavior to platform-native controls.

## Abstract widget types

The following widget types map cleanly to both Win32 controls and GTK4 widgets and are included in the abstraction API:

1. `Window`
2. `Container`
3. `Label`
4. `Button`
5. `TextInput`
6. `Checkbox`
7. `ComboBox`
8. `ProgressBar`

## Architecture

- `Ui<B: Backend>` is the cross-platform UI builder/manager.
- `Backend` trait defines native operations (`create_widget`, `set_text`, `set_checked`, `add_child`, `show`).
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
```

Or run them all in sequence:

```bash
./scripts/run_mock_widget_examples.sh
```

### Native example (all widget types, shared code)

```bash
cargo run --features gtk-backend --example linux_gtk_counter
cargo run --features windows-backend --example linux_gtk_counter
```

### Native example (all widget types, shared code)

```bash
cargo run --features windows-backend --example gui_win32_minimal
cargo run --features gtk-backend --example gui_win32_minimal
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
```

Or run them all in sequence on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

```bat
scripts\run_windows_widget_examples.bat
```

Or run all native GUI examples on your current platform (opens real windows):

```bash
./scripts/run_widget_examples.sh
```

### Native event dispatch example (shared code)

```bash
cargo run --features gtk-backend --example gui_event_dispatch
cargo run --features windows-backend --example gui_event_dispatch
```

Or run the event dispatch example with platform auto-detection:

```bash
./scripts/run_event_dispatch_example.sh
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

- [User Stories](docs/user-stories.md)
- [Test Plan](docs/test-plan.md)
