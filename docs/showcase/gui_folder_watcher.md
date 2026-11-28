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
| <a href="../screenshots/windows/showcase/gui_folder_watcher/initial-watching.png"><img src="../screenshots/windows/showcase/gui_folder_watcher/initial-watching.png" width="480" alt="Folder Watcher Action Tour: Initial Directory Watch (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_folder_watcher/initial-watching.png"><img src="../screenshots/macos/showcase/gui_folder_watcher/initial-watching.png" width="480" alt="Folder Watcher Action Tour: Initial Directory Watch (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_folder_watcher/initial-watching.png"><img src="../screenshots/linux/showcase/gui_folder_watcher/initial-watching.png" width="480" alt="Folder Watcher Action Tour: Initial Directory Watch (Linux)"></a> |

<a id="add-sample-file"></a>

## Add Sample File

**Trigger:** Add sample file button · **Step id:** `add-sample-file`

Simulate a live file creation in the target directory and observe event log update.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_folder_watcher/add-sample-file.png"><img src="../screenshots/windows/showcase/gui_folder_watcher/add-sample-file.png" width="480" alt="Folder Watcher Action Tour: Add Sample File (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_folder_watcher/add-sample-file.png"><img src="../screenshots/macos/showcase/gui_folder_watcher/add-sample-file.png" width="480" alt="Folder Watcher Action Tour: Add Sample File (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_folder_watcher/add-sample-file.png"><img src="../screenshots/linux/showcase/gui_folder_watcher/add-sample-file.png" width="480" alt="Folder Watcher Action Tour: Add Sample File (Linux)"></a> |

<a id="pause-watcher"></a>

## Pause Watch Stream

**Trigger:** Pause button · **Step id:** `pause-watcher`

Pause event polling stream so incoming file modifications are safely dropped.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_folder_watcher/pause-watcher.png"><img src="../screenshots/windows/showcase/gui_folder_watcher/pause-watcher.png" width="480" alt="Folder Watcher Action Tour: Pause Watch Stream (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_folder_watcher/pause-watcher.png"><img src="../screenshots/macos/showcase/gui_folder_watcher/pause-watcher.png" width="480" alt="Folder Watcher Action Tour: Pause Watch Stream (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_folder_watcher/pause-watcher.png"><img src="../screenshots/linux/showcase/gui_folder_watcher/pause-watcher.png" width="480" alt="Folder Watcher Action Tour: Pause Watch Stream (Linux)"></a> |

<a id="resume-watcher"></a>

## Resume Watch Stream

**Trigger:** Resume button · **Step id:** `resume-watcher`

Resume background filesystem monitoring stream.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_folder_watcher/resume-watcher.png"><img src="../screenshots/windows/showcase/gui_folder_watcher/resume-watcher.png" width="480" alt="Folder Watcher Action Tour: Resume Watch Stream (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_folder_watcher/resume-watcher.png"><img src="../screenshots/macos/showcase/gui_folder_watcher/resume-watcher.png" width="480" alt="Folder Watcher Action Tour: Resume Watch Stream (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_folder_watcher/resume-watcher.png"><img src="../screenshots/linux/showcase/gui_folder_watcher/resume-watcher.png" width="480" alt="Folder Watcher Action Tour: Resume Watch Stream (Linux)"></a> |

<a id="clear-log"></a>

## Clear Activity Log

**Trigger:** Clear button · **Step id:** `clear-log`

Purge all historical lines from the activity text area.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_folder_watcher/clear-log.png"><img src="../screenshots/windows/showcase/gui_folder_watcher/clear-log.png" width="480" alt="Folder Watcher Action Tour: Clear Activity Log (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_folder_watcher/clear-log.png"><img src="../screenshots/macos/showcase/gui_folder_watcher/clear-log.png" width="480" alt="Folder Watcher Action Tour: Clear Activity Log (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_folder_watcher/clear-log.png"><img src="../screenshots/linux/showcase/gui_folder_watcher/clear-log.png" width="480" alt="Folder Watcher Action Tour: Clear Activity Log (Linux)"></a> |
