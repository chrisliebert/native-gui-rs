# nrg Tutorial — Your First Native Desktop App (Updated)

**New in this refresh**: 25-line "Hello World" that runs on Mock, Win32, GTK, and Cocoa. Stronger emphasis on testing with Mock from day one.

This tutorial starts with a complete app in under 30 lines and expands to containers, events, dialogs, menus, and testing.

## Quick Start (copy-paste)

```rust
use nrg::{Backend, MockBackend, Ui, WidgetKind, ContainerDirection, GuiResult};

fn main() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::new())?; // Swap to Win32Backend, GtkBackend, or MacosBackend
    let root = ui.root_container();
    let label = ui.add_label(root, "Hello, native Rust!")?;
    ui.set_text(label, "Hello from nrg — real controls, zero webview")?;
    ui.run_event_loop()
}
```

Run with `cargo run --example gui_widget_label --features mock` (or your backend).

Continue with full tutorial for containers, buttons, file dialogs, menus, background tasks, Canvas, DataGrid, and E2E testing patterns using the Mock backend.

See also the new [Why nrg?](../why-nrg.md) and [ADOPTERS.md](../../ADOPTERS.md).
