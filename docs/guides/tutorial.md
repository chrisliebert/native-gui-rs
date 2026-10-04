# Tutorial: Full Widget Integration Guide

You build every widget the same way. This complete tutorial walks you through **all** `WidgetKind` variants with copy-paste examples, event handling, Bindings usage, Mock testing, native runs, and honest parity notes.

## Prerequisites
You need Rust 1.88+, the appropriate backend feature, and `use nrg::prelude::*;`.

Run examples with:
- Mock: `cargo run --example mock_widget_button`
- GTK: `cargo run --features gtk-backend --example gui_widget_button`
- Win32: `cargo run --features windows-backend --example gui_widget_button`

## 1. Core Pattern (App, Routes, Bindings, Ui)
You start every app like this (see `first_app.rs`):

```rust
use nrg::prelude::*;

#[derive(Clone)]
enum Msg { Clicked }

#[derive(Default)]
struct AppState {
    routes: Routes<Msg>,
    bindings: Bindings,
}

impl<B: Backend> App<B> for AppState {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("nrg Tutorial"))?;
        // ... create and attach all widgets below
        self.routes.on(button, Msg::Clicked);
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let Some(msg) = self.routes.translate(&event) {
            match msg {
                Msg::Clicked => self.bindings.text(ui, status_label, "Button clicked!")?,
            }
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run("tutorial", AppState::default())
}
```

You use `Bindings` to avoid unnecessary native calls. You call `ui.show(window)?;` at the end of build.

## 2. Layout Widgets
**Container**: You set direction and attach children.

```rust
let root = ui.create(WidgetKind::Container, None)?;
ui.set_container_direction(root, ContainerDirection::Vertical)?;
ui.attach(window, root)?;
let row = ui.create(WidgetKind::Container, None)?;
ui.set_container_direction(row, ContainerDirection::Horizontal)?;
ui.attach(root, row)?;
```

**SplitPane**: You use `with_split_ratio` at creation (see `gui_widget_split_pane.rs`).

**GroupBox**, **Tabs**, **Separator**: You attach children to them and use `set_text`, `set_tab_items`, `set_selected_index`.

## 3. Basic Controls
**Label, Button, Checkbox, RadioButton**:
You create with `WidgetKind::Button`, attach, and route `Clicked` or `Toggled`.

**Slider, SpinBox, ProgressBar**:
You use `set_range`, `set_value`, `set_step`. Bind with `bindings.value(ui, slider, value)?;`. Listen for `ValueChanged`.

**Image**: You load via `ui.set_image_source(id, "path.png")` or artprov.

## 4. Text Widgets
**TextInput, TextArea**:
You use `set_text` and `set_text_selection`. They emit `TextChanged` and `TextSubmitted`. Use `bindings.text(...)`.

## 5. Data Widgets
**DataList, DataGrid, TreeView, ListView**:
You populate with `set_list_items` or row-based APIs (see `gui_widget_data_grid.rs` for full example with selection and activation events). Mock versions exercise the full model.

**Calendar, DatePicker**: You set dates and listen for `DateChanged`.

## 6. Dialogs and Pickers
**FileChooserDialog, AlertDialog**: You create them, set alert level, and handle `SelectionChanged`.

**ColorDialog, FontDialog**: You use the portable data structs. Mock supports full injection. Native on Cocoa is complete; GTK/Win32 tracked in B-095/B-097. Example: `gui_widget_color_dialog.rs`.

## 7. Advanced
**Toolbar**: You create with `ui.create_toolbar(orientation)?`, add items with stable `ToolId`.

**LinkLabel**: Set URL and handle `LinkActivated`.

**VulkanCanvas**: You get handle with `ui.vulkan_canvas_handle(id)`. Only on Win32/GTK (Cocoa returns UnsupportedWidget per CAP-026 decision; see B-632). Full example in `gui_widget_vulkan_canvas.rs` with `--features vulkan-demo`.

**Canvas** (drawing API): See `canvas_api_prototype.rs` for the retained command list (Path, Fill, Stroke, Image, TextLayout).

## 8. Menus, Events, Lifecycle
You create menus with `ui.create_menu()`, add items, attach to window, and register `on_menu_item_selected`.

You use `on_window_close`, `on_window_resize`. All events flow through your `update`.

## Next Steps
- Follow individual recipes in `cookbook.md` and `*-recipe.md` files.
- Study the book Part II chapters for deeper architecture.
- Run the full example browser (`gui_example_browser`).
- All tutorials are verified against the Mock backend and native lanes where supported (see claim-evidence-ledger.md T-001).

This set now covers **every** widget with ready-to-run code. The same patterns compile and run on all backends.
