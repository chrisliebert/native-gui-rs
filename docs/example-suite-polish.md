# Example-suite polish

These additions build on the existing sample controllers; no native backend or third-party service is required for the Mock regression tests.

| Example | Added workflow |
| --- | --- |
| Batch Renamer | Conflict-free Preview enables Apply in normal writable mode. Apply asks for confirmation, rechecks file/directory identities, and uses the guarded journal engine. Cancellation/errors restore staged names (including swaps/cycles). **Roll back interrupted batch** asks before recovering the selected folder's journal; no existing file is overwritten. Sample/showcase mode stays read-only. |
| Calculator | A bounded 200-entry history tape, M+, M−, MR, MC, and Copy result (copies the computed display rather than a selected substring). |
| Calendar Planner | Optional HH:MM time (blank = all day); Import ICS and Export ICS file pickers. Plain-text floating-local-time / all-day VEVENT subset, UTF-8 folding and escaped text; no recurrence, timezone conversion, or UTC DTSTART. Unsupported imports fail atomically. Existing v1 appointment files migrate to v2 with all-day times. |
| Download Manager | Paste URL, Retry last (including failed transfers), select a completed download and Open or Reveal its containing folder. HTTP only; no new TLS support. Missing/deleted files are reported rather than opened. |
| HTTP Inspector | Save/delete/duplicate persist collections in `native-gui/http-inspector/collections.json` under the platform app-data directory during normal interactive runs. Duplicate assigns a fresh ID. Copy response copies the raw response body. Showcase/test fixtures stay ephemeral. Malformed saved JSON fails closed and is left untouched; persistence failures appear in the status line. Collections include request headers/body in plain text, so do not save secrets on an untrusted/shared machine. |
| CSV Workbench | Drop one CSV onto the window to start the existing import preview/confirmation flow. Dirty edits block replacement. |
| SQLite Explorer | Drop one .db/.sqlite/.sqlite3 or select a recent database. Imports a read-only bounded snapshot through the **optional `sqlite3` CLI on PATH** (JSON support required); missing CLI/errors keep the current database. Limits: 64 MiB file, 100 tables, 128 columns, 10,000 rows/table; queries still use the existing demo SELECT subset and 500-row result cap. Ten most-recent paths persist in app data. Existing Export Results as CSV writes the current result in display order and reports its temporary path. The merged canvas ER diagram and uncrossed routing remain intact. |
| Log Viewer | Drop one file to follow it; Reveal opens its containing folder. No large-file seek/window engine is included here. |
| Folder Watcher | Drop one folder to switch watchers; Reveal opens the current folder. Sample-file creation is disabled and guarded after a user-folder drop. |
| Text Editor | Edit → Go to line / Ctrl+G uses one-based line numbers and character offsets. Polls disk metadata once per second: clean documents reload; dirty documents ask before discarding edits. Declining keeps local edits. Failed reads never erase the current document. |
| Spreadsheet | Open CSV / Save CSV using the existing `csv` crate; columns are `item,qty,price,taxable`. Validates rows, recomputes totals, and refuses Open while unsaved edits exist. No formula engine. |
| Job Runner | Copy or Save selected log and Rerun last job. Rerun is guarded until active/queued jobs finish (or are cleared), resets only that job, and preserves other logs. |

## Validation

Mock tests exercise confirmation cancellation/stale tokens, identity/stale-preview checks, swaps/cycles, rollback after partial commit and a destination collision, interrupted journal recovery, calculator tape/memory, appointment migration and ICS/UI round trips, HTTP collection persistence/duplication/clipboard, CSV drop dirty guards, database drop error retention and recent-path persistence, ER/export regressions, spreadsheet CSV/dirty guards, file/folder drop targets, local HTTP failure/retry/success, and job log/rerun actions. TUI-feature checks compile the native examples' runnable controller paths without GTK.

The real SQLite CLI round-trip test is explicitly ignored by default; run it on a host with `sqlite3` installed:

```sh
cargo test --offline -p native-gui-examples --features tui-backend --example gui_sqlite_explorer real_sqlite_drop_preserves_bytes_foreign_keys_and_csv_export -- --ignored
```

Native desktop presentation, actual desktop file-browser/application launches, and platform-specific drag transports require a desktop smoke test. No screenshot recapture is part of this change. Process Monitor kill/tree and Log Viewer large-file windowing are separate work.
