# Success Stories & Case Studies

Real usage of Native GUI in production and advanced prototypes. (Expanded as part of marketing refresh.)

## Internal / Dogfooding
- **Native GUI Builder (`gui_builder_app`)**: Visual layout tool, WYSIWYG widget explorer, and code generator with live drag-and-drop hierarchy, inspector, theme switching, and collision-refusing Rust project export. Ships across Win32, GTK4, Cocoa, Web, and TUI.
- **Drawing Board (`gui_drawing_board.rs`)**: Cross-platform raster canvas with `MetalCanvas` on macOS and `VulkanCanvas` on Linux/Windows, affine rotation/crop, live text editing, undo stack, and file format import/export.
- **CSV Workbench & Spreadsheet (`gui_csv_editor.rs`, `gui_spreadsheet.rs`)**: Multi-column `DataGrid`, indexed filtering, bulk sort, formula recalculation, file drop, and undo/redo for high-density tabular data.
- **Log Viewer (`gui_log_viewer.rs`)**: High-performance log stream viewer with 4 GiB+ sparse file chunk-windowed indexing, reverse scan, and real-time live-tail follow mode.
- **MarkPad / Markdown Editor (`gui_markdown_editor.rs`)**: Structured Markdown word processor with live heading outline, table formatting, clipboard image paste, spell-check integration, and HTML/PDF export.
- **Terminal-Native TUI Suite (`native-gui-tui`)**: Pure character-cell terminal execution across the example suite with RAII alternate screen buffer, raw mode terminal restoration on panic or exit, and full keyboard navigation.

## Community (add yours!)
- Community adopters in developer tools, creative tooling, data engineering, and internal systems where genuine native OS integration and headless CI determinism are required. Target PRD milestone: 3 production adopters.

Each story links to corresponding example, test suite, and claim-evidence-ledger.md rows.

**Want to be featured?** Open a PR updating this file or contact https://github.com/chrisliebert/native-gui-rs/issues. Your story helps close the adopter metric and builds momentum.
