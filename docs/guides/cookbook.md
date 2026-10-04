# Cookbook

Task-oriented recipes for the shipped developer-experience APIs. Snippets are
fragments: they assume the widget ids from the [complete widget tutorial series](tutorial.md).

**This cookbook now complements the full tutorial that covers every widget integration.**

Use the tutorial for step-by-step learning; come here for quick patterns.

## Bootstrap, Routes, Bindings (from tutorial)
(See tutorial sections 0 and Keeping widgets in sync.)

## Menus
```rust
let menu = ui.create_menu()?;
let item = ui.add_menu_item(menu, "Save")?;
ui.attach_menu_to_window(window, menu)?;
routes.on_menu(item, Msg::Save);
```

## Dialogs and Pickers
(See tutorial section 6 for full step-by-step on FileChooserDialog, AlertDialog, ColorDialog, FontDialog.)

## Data Widgets
(See tutorial section 4 for DataList, DataGrid, TreeView with full code.)

## Canvas and Toolbar
(See tutorial section 7.)

## Full list of covered widgets in tutorial
- All layout, basic controls, text, data, media, dialogs, advanced (Toolbar, VulkanCanvas, etc.)

Run `cargo run --example gui_example_browser` to explore all.

Updated to point to the complete tutorial set.
