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
| [SQLite Explorer](gui_sqlite_explorer.md) | 21 | 21 / 21 / 21 |
| [CSV Workbench](gui_csv_editor.md) | 15 | 15 / 15 / 15 |
| [Log Viewer](gui_log_viewer.md) | 13 | 13 / 13 / 13 |
| [HTTP Inspector](gui_http_inspector.md) | 18 | 18 / 18 / 18 |
| [Job Runner Dashboard](gui_job_runner.md) | 12 | 12 / 12 / 12 |
| [Spreadsheet](gui_spreadsheet.md) | 6 | 6 / 6 / 6 |
| [Process Monitor](gui_process_monitor.md) | 7 | 7 / 7 / 7 |
| [File Manager Action Tour](gui_file_manager.md) | 8 | 8 / 8 / 8 |
| [Batch Renamer Action Tour](gui_batch_renamer.md) | 5 | 5 / 5 / 5 |
| [Photo Gallery Action Tour](gui_photo_gallery.md) | 7 | 7 / 7 / 7 |
| [Folder Watcher Action Tour](gui_folder_watcher.md) | 5 | 5 / 5 / 5 |
| [Download Manager Action Tour](gui_download_manager.md) | 5 | 5 / 5 / 5 |
| [Calculator](gui_calculator.md) | 9 | 9 / 9 / 9 |
| [Calendar Planner](gui_calendar_planner.md) | 7 | 7 / 7 / 7 |
| [Preferences](gui_preferences.md) | 8 | 8 / 8 / 8 |
| [Setup Wizard](gui_wizard.md) | 8 | 8 / 8 / 8 |
| [Controls Lab](gui_controls_lab.md) | 7 | 7 / 7 / 7 |
| [Example Browser](gui_example_browser.md) | 7 | 7 / 7 / 7 |
| [Socket Chat](gui_socket_chat.md) | 5 | 5 / 5 / 5 |
| [Text Editor](gui_text_editor.md) | 6 | 6 / 6 / 6 |
| [Markdown Editor](gui_markdown_editor.md) | 6 | 6 / 6 / 6 |
| [WYSIWYG Visual Designer](gui_wysiwyg_editor.md) | 6 | 6 / 6 / 6 |
| [Drawing Board](gui_drawing_board.md) | 7 | 7 / 7 / 7 |
| [Task Board](gui_todo_board.md) | 6 | 6 / 6 / 6 |
