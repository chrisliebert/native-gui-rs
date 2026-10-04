# Appendix A — Widget Quick Reference

This appendix is deliberately short. The canonical, PhD-defense-reviewed resource for every widget is `docs/guides/tutorial.md`.

You should start there. It contains a complete runnable example, event wiring, Mock and native commands, honest parity notes, and cross-references to the matching `gui_widget_*` and `mock_widget_*` examples for every `WidgetKind`.

For a one-line reminder:

- **Layout:** `Container` (directions, scroll, split), `Tabs`, `GroupBox`.
- **Controls:** `Button`, `Checkbox`, `RadioButton`, `Slider`, `SpinBox`, `ProgressBar`, `ComboBox`.
- **Text:** `Label`, `TextInput`, `TextArea`, `LinkLabel`.
- **Data:** `DataList`, `DataGrid`, `ListView`, `TreeView`, `Calendar`, `DatePicker`.
- **Dialogs:** `AlertDialog`, `FileChooserDialog`, `ColorDialog`, `FontDialog`.
- **Advanced:** `Image`, `Canvas`, `VulkanCanvas`, `Separator`.

See the tutorial for exact `WidgetSpec` construction, event handling, and current native support per platform.

**Sources:** `docs/guides/tutorial.md` (primary), `crates/nrg-core/src/widgets.rs`, `docs/quality/claim-evidence-ledger.md` (T-001–T-008), screenshot gallery, all `apps/nrg-examples/examples/*widget*.rs` files. This appendix was updated during the serial /phd-defense wave (2026-10-04).
