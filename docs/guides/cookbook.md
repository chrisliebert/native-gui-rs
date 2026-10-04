# Cookbook

You reach for these recipes after completing the full tutorial in `docs/guides/tutorial.md`. Each one builds on the core `App`/`Routes`/`Bindings`/`Ui` pattern.

## Widget Recipes (see tutorial for primary walkthrough)
- Button / Label / Container: `gui_widget_button.rs` / `mock_widget_button.rs`
- DataGrid with selection: `gui_widget_data_grid.rs`
- Color / Font dialogs: `gui_widget_color_dialog.rs` (full Mock injection)
- VulkanCanvas: `gui_widget_vulkan_canvas.rs` (with vulkan-demo feature)
- All others: dedicated `gui_widget_*` and `mock_widget_*` pairs listed in `examples-index.md`.

## Advanced Flows
- Background tasks and `UiProxy`: `gui_background_tasks.rs`
- Persistence with `app_data_dir()`: `window-persistence-recipe.md`
- WYSIWYG design load/export: `designer-export.md`
- i18n: `i18n-and-l10n-recipe.md`
- Custom canvas drawing: `custom-canvas-drawing-recipe.md`
- Accessibility: `accessibility-conformance-recipe.md`

The tutorial now provides the single source of truth for every widget's integration. All examples are verified on Mock (headless) and native backends where supported. See the [testing matrix](../quality/testing-matrix.md) and claim ledger for evidence.

Run the example browser for interactive discovery:
`cargo run --example gui_example_browser`
