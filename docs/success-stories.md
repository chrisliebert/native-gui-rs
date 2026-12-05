# Success Stories & Case Studies

Applications built with Native GUI. Right now these are the reference apps in this repository. If you ship something with it, add it below.

## Internal / Dogfooding
- **Native GUI Builder (`apps/native-gui-builder` / `gui_wysiwyg_editor.rs`)**: Visual layout tool, WYSIWYG widget explorer, and code generator with live drag-and-drop hierarchy, inspector, theme switching, and Rust project export that refuses to overwrite existing files. The builder app runs on Win32, GTK4 and Cocoa, and the `gui_wysiwyg_editor` example also runs on Web and TUI.
- **Drawing Board (`gui_drawing_board.rs`)**: Cross-platform raster canvas (`WidgetKind::Canvas` with `CanvasSurface` + `CanvasScene`), 90°/180° rotation/crop, live text editing, undo stack, and file format import/export.
- **CSV Workbench & Spreadsheet (`gui_csv_editor.rs`, `gui_spreadsheet.rs`)**: Multi-column `DataGrid`, indexed filtering, bulk sort, derived row/grand totals, file drop, and undo/redo for high-density tabular data.
- **Log Viewer (`gui_log_viewer.rs`)**: Log viewer with 4 GiB+ sparse file chunk-windowed indexing, reverse scan, and real-time live-tail follow mode.
- **MarkPad / Markdown Editor (`gui_markdown_editor.rs`)**: Structured Markdown word processor with live heading outline, table formatting, clipboard image paste, native spell checking where the control has it, HTML export, and PDF through the browser's print dialog.
- **Terminal TUI Suite (`native-gui-tui`)**: the example suite drawn in terminal character cells, using the terminal's alternate screen, restoring the terminal's normal mode on exit or panic, and driven entirely from the keyboard.

## Community (add yours!)
- None listed yet.

See the [Examples Index](examples-index.md) and [Claim-to-Evidence Ledger](quality/claim-evidence-ledger.md) for the matching example binaries, test suites, and current support status.

**Want to be featured?** Open a PR updating this file or contact https://github.com/chrisliebert/native-gui-rs/issues.
