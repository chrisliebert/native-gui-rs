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

### Run mock example

```bash
cargo run --example mock_demo
```

### Linux GTK4 example

```bash
cargo run --features gtk-backend --example linux_gtk_counter
```

### Windows Win32 example

```bash
cargo run --features windows-backend --example windows_win32_minimal
```

## Notes

- Native backends are feature-gated to keep default builds portable.
- The GTK backend requires GTK4 development libraries installed on Linux.
- The Win32 backend is compiled only on Windows targets.

## Additional docs

- [User Stories](docs/user-stories.md)
- [Test Plan](docs/test-plan.md)
