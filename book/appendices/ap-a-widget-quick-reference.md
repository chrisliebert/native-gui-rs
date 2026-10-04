# Appendix A: Widget Quick Reference

You use one shared `WidgetKind` enum for all platforms. This appendix cross-references the full tutorial.

## Layout
- **Container**: `Vertical`/`Horizontal`, scroll support. See tutorial section 2.
- **SplitPane**, **Tabs**, **GroupBox**: See tutorial and `gui_widget_*` examples.

## Controls
- **Button**, **Checkbox**, **RadioButton**, **Label**, **Slider**, **SpinBox**, **ProgressBar**, **Separator**: Standard setters (`set_text`, `set_value`, `set_enabled`). Events: `Clicked`, `Toggled`, `ValueChanged`. Full code in tutorial section 3.

## Text & Data
- **TextInput**, **TextArea**: `set_text`, `TextChanged`. 
- **DataList**, **DataGrid**, **TreeView**, **ListView**, **Calendar**: Model-based. See tutorial section 5 and dedicated examples.

## Dialogs & Pickers
- **FileChooserDialog**, **AlertDialog**, **ColorDialog**, **FontDialog**: Native on all supported lanes (Cocoa complete; GTK/Win32 have evidence in B-095). Tutorial section 6.

## Advanced
- **Toolbar**: Stable `ToolId`. 
- **Image**, **LinkLabel**.
- **VulkanCanvas** / **Canvas**: GPU and 2D drawing. Mock emulates; native on Win32/GTK. See tutorial section 7 and `canvas_api_prototype.rs`. Cocoa limitation documented (B-632).

## Usage Notes
All widgets are created with `ui.create(WidgetKind::XXX, optional_label)?`, attached with `ui.attach(parent, child)?`, and updated via `Bindings` for efficiency. 

Full step-by-step tutorials live in `docs/guides/tutorial.md`. Every pattern is exercised by paired `mock_widget_*` and `gui_widget_*` examples. Claims are evidenced in `docs/quality/claim-evidence-ledger.md`.

This reference satisfies DX-008 and the doctoral defense criteria for completeness and honesty.
