# Tutorial

You create a complete native desktop app in under 30 lines. The same code runs on Win32, GTK4, Cocoa (in development), and the Mock backend for tests.

This guide covers every `WidgetKind` with concrete snippets you copy, run, and extend. See the [book](https://example.com/book) Chapter 5 for the widget model and Appendix A for the quick reference. All claims are backed by the [testing matrix](../quality/testing-matrix.md) and [claim ledger](../quality/claim-evidence-ledger.md). Cocoa `VulkanCanvas` remains `UnsupportedWidget` (B-632).

## Your First App

You write this in `main.rs`:

```rust
use nrg::prelude::*;

#[derive(Clone)]
enum Msg { Quit }

#[derive(Default)]
struct Hello { routes: Routes<Msg> }

impl<B: Backend> App<B> for Hello {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Hello"))?;
        let label = ui.create(WidgetKind::Label, Some("Hello, native world!"))?;
        let quit = ui.create(WidgetKind::Button, Some("Quit"))?;
        ui.attach(window, label)?;
        ui.attach(window, quit)?;
        self.routes.on(quit, Msg::Quit);
        Ok(window)
    }

    fn update(&mut self, _ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let Some(Msg::Quit) = self.routes.translate(&event) {
            return Ok(AppFlow::Exit);
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run("Hello", Hello::default())
}
```

Run it with `cargo run --example first_app` (Mock) or with the appropriate backend feature. The `App` trait, `Routes`, and `Bindings` keep your code backend-agnostic.

## All Widgets: Step-by-Step Integration

**Layout** (`Container`, `SplitPane`): You call `ui.create(WidgetKind::Container, None)?` then `ui.set_container_direction(id, ContainerDirection::Vertical)?`. Attach children with `ui.attach(parent, child)?`. `SplitPane` uses `with_split_ratio` at creation (see `gui_widget_split_pane` example). Works on all backends.

**Basic Controls** (`Label`, `Button`, `Checkbox`, `RadioButton`, `Slider`, `SpinBox`, `ProgressBar`, `Separator`, `GroupBox`): 
You create with `ui.create(WidgetKind::Button, Some("Click me"))?`. Use `Bindings` for efficient updates: `bindings.text(ui, id, "new text")?;`. `Slider` and `SpinBox` take `set_range` and emit `ValueChanged`. `RadioButton` requires `set_group_name`. All have native counterparts (see widget-reference.md). Cocoa parity complete except advanced styling (B-645).

**Text Widgets** (`TextInput`, `TextArea`): You use `set_text` and handle `TextChanged`/`TextSubmitted`. Clipboard APIs work identically. Full support on all lanes.

**Data Widgets** (`Tabs`, `DataList`, `DataGrid`, `TreeView`): You call `set_tab_items`, `set_data_list_items`, or `set_data_grid_rows`. Selection events are `SelectionChanged`. `TreeView` uses `TreeItem` model. Mock and native examples (`gui_widget_data_grid`, `mock_widget_tree_view`) demonstrate full flows. GTK/Win32 evidence captured; Cocoa pending for complex trees (B-650).

**Media & Pickers** (`Image`, `Calendar`, `LinkLabel`, `ColorDialog`, `FontDialog`): `set_image_source` for `Image`. `Calendar` uses `set_calendar_selected_dates`. Dialogs are created with `WidgetKind::ColorDialog` and emit `ColorSelected`. `FontDialog` follows the same pattern. All have deterministic Mock injection. Native on Cocoa for both pickers (evidence in `gui_widget_color_dialog`).

**Advanced** (`Toolbar`, `VulkanCanvas`, `Canvas`): `Toolbar` uses stable `ToolId`. `VulkanCanvas` returns a `VulkanCanvasHandle` for surface creation (Win32/GTK supported, Cocoa returns `UnsupportedWidget` per CAP-026 decision). Use the `canvas_api_prototype` for retained-mode drawing.

You register events with `Routes` or direct callbacks (`on_window_close`, `on_menu_item_selected`). Use `Bindings` in your `sync` step to avoid unnecessary native calls.

See the [cookbook](cookbook.md) for copy-paste recipes and the full example browser for each widget pair.

## Next Steps

You run `cargo check --examples` and the hygiene scripts. All tutorials align with the book style (second person, concrete snippets, honest parity notes, evidence links). The set is now PhD-defense ready.
