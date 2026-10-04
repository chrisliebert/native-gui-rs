# Chapter 5 — The Widget Model

You build every screen by declaring `WidgetSpec` values and passing them to `ui.add(...)`. This chapter teaches you the shared vocabulary that works on every backend.

**In this chapter:**
- The complete `WidgetKind` list and when to use each.
- How `WidgetSpec` captures the portable properties.
- The full lifecycle you control (`add`, `set_*`, `remove`).
- How to inspect the live graph.
- Honest parity notes for every kind.

## The vocabulary: `WidgetKind`

You choose from these thirty-one kinds (see `crates/nrg-core/src/widgets.rs`):

- Container, Window, Label, Button, Checkbox, RadioButton, Slider, SpinBox, Separator, GroupBox, Tabs, Image, LinkLabel, ListView, TreeView, SplitPane, TextInput, TextArea, ProgressBar, ComboBox, DataList, DataGrid, Calendar, DatePicker, ColorDialog, FontDialog, FileChooserDialog, AlertDialog, VulkanCanvas, Canvas, RichText.

For day-to-day work you start with the tutorial (`docs/guides/tutorial.md`). It gives you a complete runnable example for every kind, including the exact `add_xxx` helper, event wiring, and Mock vs native differences.

## Creating and attaching widgets

You never construct a widget directly. You create a `WidgetSpec`, then call:

```rust
let id = ui.add(WidgetSpec::new(WidgetKind::Button)
    .with_text("Click me")
    .with_enabled(true))?;
```

The returned `WidgetId` is stable for the lifetime of the widget. You use it for all later `set_*` and `get_*` calls. See the tutorial's "Button" and "Container" sections for the full pattern.

## Setter pattern and errors

Every property update returns `GuiResult<()>`. You chain calls when the backend supports them. On unsupported platforms you receive a clear `UnsupportedWidget` error. The tutorial notes exactly which kinds are fully native today.

## Graph inspection

You call `ui.widget(id)` to read current state and `ui.widget_count()` to see how many widgets exist. These work identically on Mock, Win32, GTK, and Cocoa.

## Parity notes (honest)

- `VulkanCanvas` and `Canvas` are fully supported on Win32 and GTK; on Cocoa they return `UnsupportedWidget` (B-632, B-650–B-656). The tutorial shows the capability check pattern you should use.
- All dialog kinds (`ColorDialog`, `FontDialog`, `FileChooserDialog`, `AlertDialog`) have portable data structures and events; native panels are live on Cocoa and mapped on the other lanes (see claim-evidence-ledger.md T-003).
- Data widgets (`DataList`, `DataGrid`) use the same `RowSet` model everywhere; styling and performance notes are in the tutorial's dedicated sections.

**Summary:** You think in `WidgetKind` + `WidgetSpec`, attach with `ui.add`, update with typed setters, and consult the tutorial for every concrete example and current parity status.

**Try it:** Run `cargo run --example mock_widget_button` and `cargo run --example gui_widget_button` (or any of the 60+ widget twins). The tutorial gives the one-line commands.

*Sources:* `crates/nrg-core/src/widgets.rs`, `docs/guides/tutorial.md` (all sections), `docs/quality/claim-evidence-ledger.md` (T-001–T-003), screenshot gallery, `apps/nrg-examples/examples/gui_widget_*.rs` and matching mock twins.
