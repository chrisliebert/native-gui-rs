# Log Viewer — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_log_viewer`](../../apps/native-gui-examples/examples/gui_log_viewer.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_log_viewer`.

**Sample data.** native-gui-cluster-api.log: 26 realistic multi-level log entries from a distributed cluster manager and API gateway with Info, Warn, and Error severities and detailed stack traces.

## Actions

- [Live tail overview](#overview) — *Launch*
- [Inspect multiline error detail](#select-entry) — *Log entries › Row selection*
- [Copy entry details to clipboard](#copy-details) — *Copy Details*
- [Filter by Error severity](#filter-error) — *Toolbar › Error*
- [Filter by Warn severity](#filter-warn) — *Toolbar › Warn*
- [Filter by Info severity](#filter-info) — *Toolbar › Info*
- [Reset severity filter](#filter-all) — *Toolbar › All*
- [Search logs by text](#filter-text) — *Toolbar › Filter input*
- [Pause live tail](#pause-stream) — *Toolbar › Pause*
- [Seek to start of file](#nav-start) — *Toolbar › Start*
- [Page to older lines](#nav-older) — *Toolbar › Older*
- [Page to newer lines](#nav-newer) — *Toolbar › Newer*
- [Jump to live tail](#nav-tail) — *Toolbar › Tail*

<a id="overview"></a>

## Live tail overview

**Trigger:** Launch · **Step id:** `overview`

Multi-level log entries loaded into the live-tail buffer with status bar summary.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/overview.png"><img src="../screenshots/windows/showcase/gui_log_viewer/overview.png" width="480" alt="Log Viewer: Live tail overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/overview.png"><img src="../screenshots/macos/showcase/gui_log_viewer/overview.png" width="480" alt="Log Viewer: Live tail overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/overview.png"><img src="../screenshots/linux/showcase/gui_log_viewer/overview.png" width="480" alt="Log Viewer: Live tail overview (Linux)"></a> |

<a id="select-entry"></a>

## Inspect multiline error detail

**Trigger:** Log entries › Row selection · **Step id:** `select-entry`

Selecting a database timeout error displays the full multiline stack trace in the detail panel.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/select-entry.png"><img src="../screenshots/windows/showcase/gui_log_viewer/select-entry.png" width="480" alt="Log Viewer: Inspect multiline error detail (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/select-entry.png"><img src="../screenshots/macos/showcase/gui_log_viewer/select-entry.png" width="480" alt="Log Viewer: Inspect multiline error detail (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/select-entry.png"><img src="../screenshots/linux/showcase/gui_log_viewer/select-entry.png" width="480" alt="Log Viewer: Inspect multiline error detail (Linux)"></a> |

<a id="copy-details"></a>

## Copy entry details to clipboard

**Trigger:** Copy Details · **Step id:** `copy-details`

Copies the selected entry's multiline content to the system clipboard.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/copy-details.png"><img src="../screenshots/windows/showcase/gui_log_viewer/copy-details.png" width="480" alt="Log Viewer: Copy entry details to clipboard (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/copy-details.png"><img src="../screenshots/macos/showcase/gui_log_viewer/copy-details.png" width="480" alt="Log Viewer: Copy entry details to clipboard (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/copy-details.png"><img src="../screenshots/linux/showcase/gui_log_viewer/copy-details.png" width="480" alt="Log Viewer: Copy entry details to clipboard (Linux)"></a> |

<a id="filter-error"></a>

## Filter by Error severity

**Trigger:** Toolbar › Error · **Step id:** `filter-error`

Limits displayed log entries strictly to Error severity.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/filter-error.png"><img src="../screenshots/windows/showcase/gui_log_viewer/filter-error.png" width="480" alt="Log Viewer: Filter by Error severity (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/filter-error.png"><img src="../screenshots/macos/showcase/gui_log_viewer/filter-error.png" width="480" alt="Log Viewer: Filter by Error severity (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/filter-error.png"><img src="../screenshots/linux/showcase/gui_log_viewer/filter-error.png" width="480" alt="Log Viewer: Filter by Error severity (Linux)"></a> |

<a id="filter-warn"></a>

## Filter by Warn severity

**Trigger:** Toolbar › Warn · **Step id:** `filter-warn`

Limits displayed log entries strictly to Warning severity.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/filter-warn.png"><img src="../screenshots/windows/showcase/gui_log_viewer/filter-warn.png" width="480" alt="Log Viewer: Filter by Warn severity (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/filter-warn.png"><img src="../screenshots/macos/showcase/gui_log_viewer/filter-warn.png" width="480" alt="Log Viewer: Filter by Warn severity (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/filter-warn.png"><img src="../screenshots/linux/showcase/gui_log_viewer/filter-warn.png" width="480" alt="Log Viewer: Filter by Warn severity (Linux)"></a> |

<a id="filter-info"></a>

## Filter by Info severity

**Trigger:** Toolbar › Info · **Step id:** `filter-info`

Limits displayed log entries strictly to Informational severity.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/filter-info.png"><img src="../screenshots/windows/showcase/gui_log_viewer/filter-info.png" width="480" alt="Log Viewer: Filter by Info severity (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/filter-info.png"><img src="../screenshots/macos/showcase/gui_log_viewer/filter-info.png" width="480" alt="Log Viewer: Filter by Info severity (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/filter-info.png"><img src="../screenshots/linux/showcase/gui_log_viewer/filter-info.png" width="480" alt="Log Viewer: Filter by Info severity (Linux)"></a> |

<a id="filter-all"></a>

## Reset severity filter

**Trigger:** Toolbar › All · **Step id:** `filter-all`

Clears severity filtering to show all log lines.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/filter-all.png"><img src="../screenshots/windows/showcase/gui_log_viewer/filter-all.png" width="480" alt="Log Viewer: Reset severity filter (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/filter-all.png"><img src="../screenshots/macos/showcase/gui_log_viewer/filter-all.png" width="480" alt="Log Viewer: Reset severity filter (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/filter-all.png"><img src="../screenshots/linux/showcase/gui_log_viewer/filter-all.png" width="480" alt="Log Viewer: Reset severity filter (Linux)"></a> |

<a id="filter-text"></a>

## Search logs by text

**Trigger:** Toolbar › Filter input · **Step id:** `filter-text`

Filters logs matching the query substring 'timed out'.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/filter-text.png"><img src="../screenshots/windows/showcase/gui_log_viewer/filter-text.png" width="480" alt="Log Viewer: Search logs by text (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/filter-text.png"><img src="../screenshots/macos/showcase/gui_log_viewer/filter-text.png" width="480" alt="Log Viewer: Search logs by text (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/filter-text.png"><img src="../screenshots/linux/showcase/gui_log_viewer/filter-text.png" width="480" alt="Log Viewer: Search logs by text (Linux)"></a> |

<a id="pause-stream"></a>

## Pause live tail

**Trigger:** Toolbar › Pause · **Step id:** `pause-stream`

Pauses live stream consumption; toolbar button reflects Resume state.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/pause-stream.png"><img src="../screenshots/windows/showcase/gui_log_viewer/pause-stream.png" width="480" alt="Log Viewer: Pause live tail (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/pause-stream.png"><img src="../screenshots/macos/showcase/gui_log_viewer/pause-stream.png" width="480" alt="Log Viewer: Pause live tail (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/pause-stream.png"><img src="../screenshots/linux/showcase/gui_log_viewer/pause-stream.png" width="480" alt="Log Viewer: Pause live tail (Linux)"></a> |

<a id="nav-start"></a>

## Seek to start of file

**Trigger:** Toolbar › Start · **Step id:** `nav-start`

Re-windows to the first lines of the open log without loading the whole file.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/nav-start.png"><img src="../screenshots/windows/showcase/gui_log_viewer/nav-start.png" width="480" alt="Log Viewer: Seek to start of file (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/nav-start.png"><img src="../screenshots/macos/showcase/gui_log_viewer/nav-start.png" width="480" alt="Log Viewer: Seek to start of file (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/nav-start.png"><img src="../screenshots/linux/showcase/gui_log_viewer/nav-start.png" width="480" alt="Log Viewer: Seek to start of file (Linux)"></a> |

<a id="nav-older"></a>

## Page to older lines

**Trigger:** Toolbar › Older · **Step id:** `nav-older`

Moves the loaded window one page toward earlier lines in the file.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/nav-older.png"><img src="../screenshots/windows/showcase/gui_log_viewer/nav-older.png" width="480" alt="Log Viewer: Page to older lines (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/nav-older.png"><img src="../screenshots/macos/showcase/gui_log_viewer/nav-older.png" width="480" alt="Log Viewer: Page to older lines (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/nav-older.png"><img src="../screenshots/linux/showcase/gui_log_viewer/nav-older.png" width="480" alt="Log Viewer: Page to older lines (Linux)"></a> |

<a id="nav-newer"></a>

## Page to newer lines

**Trigger:** Toolbar › Newer · **Step id:** `nav-newer`

Moves the loaded window one page toward later lines in the file.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/nav-newer.png"><img src="../screenshots/windows/showcase/gui_log_viewer/nav-newer.png" width="480" alt="Log Viewer: Page to newer lines (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/nav-newer.png"><img src="../screenshots/macos/showcase/gui_log_viewer/nav-newer.png" width="480" alt="Log Viewer: Page to newer lines (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/nav-newer.png"><img src="../screenshots/linux/showcase/gui_log_viewer/nav-newer.png" width="480" alt="Log Viewer: Page to newer lines (Linux)"></a> |

<a id="nav-tail"></a>

## Jump to live tail

**Trigger:** Toolbar › Tail · **Step id:** `nav-tail`

Jumps to the end of the file and resumes following newly appended lines.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_log_viewer/nav-tail.png"><img src="../screenshots/windows/showcase/gui_log_viewer/nav-tail.png" width="480" alt="Log Viewer: Jump to live tail (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_log_viewer/nav-tail.png"><img src="../screenshots/macos/showcase/gui_log_viewer/nav-tail.png" width="480" alt="Log Viewer: Jump to live tail (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_log_viewer/nav-tail.png"><img src="../screenshots/linux/showcase/gui_log_viewer/nav-tail.png" width="480" alt="Log Viewer: Jump to live tail (Linux)"></a> |
