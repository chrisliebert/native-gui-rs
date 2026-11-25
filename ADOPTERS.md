# Reference Applications & Adopters

Reference applications shipped in this workspace alongside external production applications built with Native GUI. Tracks PRD metric 7.2 (external adoption post-v1.0) and is updated with each release per `docs/quality/release-checklist.md`.

## First-Party Reference Applications

| Application | Description | Backends | Link | Since |
|-------------|-------------|----------|------|-------|
| **Native GUI Builder** | Visual widget explorer and layout designer for rapid prototyping and code export | Mock, Win32, GTK, Cocoa, Web, TUI | [apps/native-gui-builder](apps/native-gui-builder) | 2025-10 |
| **CSV Workbench** | Bounded preview/indexing, filter/sort/validate/export of the indexed window, cell edit + undo/redo, TSV copy | Mock, Win32, GTK, Cocoa, TUI | [apps/native-gui-examples/examples/gui_csv_editor.rs](apps/native-gui-examples/examples/gui_csv_editor.rs) | 2025-11 |
| **Drawing Board** | Raster editor with layers, Canvas API, background jobs, affine transforms, live text, and undo stack | Mock, Win32, GTK, Cocoa, TUI | [apps/native-gui-examples/examples/gui_drawing_board.rs](apps/native-gui-examples/examples/gui_drawing_board.rs) | 2026-01 |

## External Production Adopters

*Be the first external project listed here after v1.0 launch!*

## Add your project

Open a PR adding one row under **External Production Adopters** with project name, one-line description, shipped backends (`Mock`, `GTK`, `Win32`, `Cocoa`, `Web`, `TUI`), link, and ship date. Maintainers review entries.
