# Action Showcase

Every user-facing action of the showcased example apps, each with its own screenshot
taken on rich sample data. A capture is the app's window right after that single action
ran, so each image documents exactly one result.

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

How it works: each app declares a *tour* (`apps/native-gui-examples/examples/common/showcase_<app>.rs`),
an ordered list of steps that dispatch the same `UiEvent`s a user would. The headless suite
replays every step on Mock, checks its expected result, and fails when a menu item or button
has no step. Native lanes replay one step per launch (`NATIVE_GUI_SHOWCASE_STEP=<id>`) and capture it:
`bash scripts/capture_macos_screenshots.sh --showcase`.

| App | Actions | Captured (macOS / Linux / Windows) |
|---|---|---|
| [SQLite Explorer](gui_sqlite_explorer.md) | 21 | 21 / 1 / 21 |
| [CSV Workbench](gui_csv_editor.md) | 15 | 15 / 0 / 15 |
