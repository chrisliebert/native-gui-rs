# Reference Applications & Adopters

Reference applications that ship in this repository, and external applications built with Native GUI.

## First-Party Reference Applications

| Application | Description | Backends | Link |
|-------------|-------------|----------|------|
| **Native GUI Builder** | Visual widget explorer and layout designer for quick prototypes and code export | Win32, GTK, Cocoa (the `gui_wysiwyg_editor` example also runs on Mock, Web, TUI) | [apps/native-gui-builder](apps/native-gui-builder) |
| **CSV Workbench** | Bounded preview/indexing, filter/sort/validate/export of the indexed window, cell edit + undo/redo, TSV copy | Mock, Win32, GTK, Cocoa, TUI | [apps/native-gui-examples/examples/gui_csv_editor.rs](apps/native-gui-examples/examples/gui_csv_editor.rs) |
| **Drawing Board** | Raster editor on the Canvas API with rotation and cropping, live text placement, and an undo stack | Mock, Win32, GTK, Cocoa, TUI | [apps/native-gui-examples/examples/gui_drawing_board.rs](apps/native-gui-examples/examples/gui_drawing_board.rs) |

## External Production Adopters

None listed yet. Yours could be the first.

## Add your project

Open a PR adding one row under **External Production Adopters** with project name, one-line description, shipped backends (`Mock`, `GTK`, `Win32`, `Cocoa`, `Web`, `TUI`), link, and ship date. Maintainers review entries.
