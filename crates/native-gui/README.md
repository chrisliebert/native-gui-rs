# native-gui

**Native cross-platform GUI framework in Rust using real operating-system controls.**

Write one Rust application against `native_gui::prelude::*` and compile directly to **Win32** (Windows), **GTK4** (Linux), **Cocoa/AppKit** (macOS), **Web/DOM** (`wasm32-unknown-unknown`), **TUI** (headless cell grid), or the deterministic **Mock** backend for unit and end-to-end testing—with no JavaScript runtime, browser engine, or custom software rasterizer bundled into desktop builds.

## Installation

```toml
[dependencies]
native-gui = "1.0"
```

> **Not on crates.io yet.** The 1.0 release has not been published. Until it is, add the git dependency instead: `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs`.

Default features include the core widget set and the headless `MockBackend` so `cargo test` runs everywhere out of the box. Enable the native backend feature for your target platform when building desktop binaries:

- Linux (GTK4): `--features gtk-backend`
- Windows (Win32): `--features windows-backend`
- macOS (Cocoa / AppKit): `--features cocoa-backend`
- WebAssembly DOM: `--features web-backend` (`wasm32-unknown-unknown`)
- Headless cell-grid TUI: `--features tui-backend`

## Quick Start

```rust,no_run
use native_gui::prelude::*;

#[derive(Default)]
struct Counter {
    count: i32,
    label: Option<WidgetId>,
}

impl<B: Backend> App<B> for Counter {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Counter"))?;
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 8)?;
        ui.set_container_padding(root, 12)?;
        let label = ui.create(WidgetKind::Label, Some("Count: 0"))?;
        let button = ui.create(WidgetKind::Button, Some("+1"))?;
        ui.attach(window, root)?;
        ui.attach(root, label)?;
        ui.attach(root, button)?;
        self.label = Some(label);
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if matches!(event, UiEvent::Clicked { .. }) {
            self.count += 1;
            if let Some(label) = self.label {
                ui.set_text(label, &format!("Count: {}", self.count))?;
            }
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run("Counter", Counter::default())
}
```

## Documentation

Full guides, widget parity matrix, screenshots, and examples live in the [Native GUI repository](https://github.com/chrisliebert/native-gui-rs).

## License

Licensed under the [MIT License](LICENSE).
