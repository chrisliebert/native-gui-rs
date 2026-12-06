# native-gui

**Native cross-platform GUI framework in Rust using real operating-system controls.**

Write one Rust application against `native_gui::prelude::*` and compile directly to **Win32** (Windows), **GTK4** (Linux), **Cocoa/AppKit** (macOS), **Web/DOM** (`wasm32-unknown-unknown`), **TUI** (headless cell grid), or the deterministic **Mock** backend for unit and end-to-end testing—with no JavaScript runtime or custom software rasterizer bundled into desktop builds. An opt-in `webview` feature (off by default) hosts the system engine (WebView2, WKWebView, or WebKitGTK).

<p align="center">
  <img src="https://raw.githubusercontent.com/chrisliebert/native-gui-rs/1.0.0/docs/screenshots/comparisons/showcase_hero.png" alt="Native GUI: one Rust codebase across Windows 11 Win32, macOS Cocoa, and Linux GTK4" width="100%">
</p>

## Installation

```toml
[dependencies]
native-gui = "1.0"
```

Default features include the core widget set and the headless `MockBackend` so `cargo test` runs everywhere out of the box. Enable the native backend feature for your target platform when building desktop binaries:

- Linux (GTK4): `--features gtk-backend`
- Windows (Win32): `--features windows-backend`
- macOS (Cocoa / AppKit): `--features cocoa-backend`
- WebAssembly DOM: `--features web-backend` (`wasm32-unknown-unknown`)
- Headless cell-grid TUI: `--features tui-backend`

Optional widgets are off by default: `--features property-grid`, `--features styled-text`, and `--features webview` (`advanced-controls` turns on the first two).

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

The guides are part of these docs on docs.rs:

- [Tutorial](https://docs.rs/native-gui/latest/native_gui/guide/tutorial/index.html): a complete app in under 30 lines, then each layer of the API
- [Cookbook](https://docs.rs/native-gui/latest/native_gui/guide/cookbook/index.html): recipes for dialogs, persistence, background work, menus, and theming
- [Widget Reference](https://docs.rs/native-gui/latest/native_gui/guide/widget_reference/index.html): every widget with its options, events, and screenshots on each platform
- [E2E Guide](https://docs.rs/native-gui/latest/native_gui/guide/e2e_guide/index.html): driving a UI from tests

<p align="center">
  <a href="https://docs.rs/native-gui/latest/native_gui/guide/widget_reference/index.html"><img src="https://raw.githubusercontent.com/chrisliebert/native-gui-rs/1.0.0/docs/screenshots/comparisons/showcase_controls_lab.png" alt="Native Controls Lab on Windows Win32, macOS Cocoa, and Linux GTK4" width="100%"></a>
</p>

The widget parity matrix, screenshot gallery, and runnable examples live in the [Native GUI repository](https://github.com/chrisliebert/native-gui-rs).

## License

Licensed under the [MIT License](https://github.com/chrisliebert/native-gui-rs/blob/main/LICENSE).
