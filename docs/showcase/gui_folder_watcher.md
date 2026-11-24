# Folder Watcher Action Tour — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_folder_watcher`](../../apps/native-gui-examples/examples/gui_folder_watcher.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_folder_watcher`.

**Sample data.** Deterministic directory with initial log/config/lock files and debounced change streaming.

## Actions

- [Initial Directory Watch](#initial-watching) — *Startup*
- [Add Sample File](#add-sample-file) — *Add sample file button*
- [Pause Watch Stream](#pause-watcher) — *Pause button*
- [Resume Watch Stream](#resume-watcher) — *Resume button*
- [Clear Activity Log](#clear-log) — *Clear button*

<a id="initial-watching"></a>

## Initial Directory Watch

**Trigger:** Startup · **Step id:** `initial-watching`

Watch live filesystem events streamed into the activity log.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="add-sample-file"></a>

## Add Sample File

**Trigger:** Add sample file button · **Step id:** `add-sample-file`

Simulate a live file creation in the target directory and observe event log update.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="pause-watcher"></a>

## Pause Watch Stream

**Trigger:** Pause button · **Step id:** `pause-watcher`

Pause event polling stream so incoming file modifications are safely dropped.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="resume-watcher"></a>

## Resume Watch Stream

**Trigger:** Resume button · **Step id:** `resume-watcher`

Resume background filesystem monitoring stream.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="clear-log"></a>

## Clear Activity Log

**Trigger:** Clear button · **Step id:** `clear-log`

Purge all historical lines from the activity text area.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |
