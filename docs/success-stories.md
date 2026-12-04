# Success Stories & Case Studies

Applications built with Native GUI. So far these are the first-party reference apps in this repository; external projects will be listed as they ship.

## Internal / Dogfooding
- **Native GUI Builder (`apps/native-gui-builder` / `gui_wysiwyg_editor.rs`)**: Visual layout tool, WYSIWYG widget explorer, and code generator with live drag-and-drop hierarchy, inspector, theme switching, and collision-refusing Rust project export. Ships across Win32, GTK4, Cocoa, Web, and TUI.
- **Drawing Board (`gui_drawing_board.rs`)**: Cross-platform raster canvas (`WidgetKind::Canvas` with `CanvasSurface` + `CanvasScene`), 90°/180° rotation/crop, live text editing, undo stack, and file format import/export.
- **CSV Workbench & Spreadsheet (`gui_csv_editor.rs`, `gui_spreadsheet.rs`)**: Multi-column `DataGrid`, indexed filtering, bulk sort, derived row/grand totals, file drop, and undo/redo for high-density tabular data.
- **Log Viewer (`gui_log_viewer.rs`)**: Log viewer with 4 GiB+ sparse file chunk-windowed indexing, reverse scan, and real-time live-tail follow mode.
- **MarkPad / Markdown Editor (`gui_markdown_editor.rs`)**: Structured Markdown word processor with live heading outline, table formatting, clipboard image paste, spell-check integration, and HTML/PDF export.
- **Terminal-Native TUI Suite (`native-gui-tui`)**: Pure character-cell terminal execution across the example suite with RAII alternate screen buffer, raw mode terminal restoration on panic or exit, and full keyboard navigation.

## Community (add yours!)
- None listed yet. The PRD target is three external production adopters.

See the [Examples Index](examples-index.md) and [Claim-to-Evidence Ledger](quality/claim-evidence-ledger.md) for the matching example binaries, test suites, and current support status.

**Want to be featured?** Open a PR updating this file or contact https://github.com/chrisliebert/native-gui-rs/issues.
