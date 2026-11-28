# Download Manager Action Tour — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_download_manager`](../../apps/native-gui-examples/examples/gui_download_manager.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_download_manager`.

**Sample data.** Deterministic downloads directory and completed history with simulated byte/percent progress.

## Actions

- [Idle State](#idle-state) — *Startup*
- [Start Download](#start-download) — *Download button*
- [Cancel Transfer](#cancel-download) — *Cancel button*
- [Retry Download](#retry-download) — *Retry last button*
- [Select History Entry](#history-selection) — *Completed list click*

<a id="idle-state"></a>

## Idle State

**Trigger:** Startup · **Step id:** `idle-state`

Initial download manager window awaiting target URL and download trigger.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_download_manager/idle-state.png"><img src="../screenshots/windows/showcase/gui_download_manager/idle-state.png" width="480" alt="Download Manager Action Tour: Idle State (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_download_manager/idle-state.png"><img src="../screenshots/macos/showcase/gui_download_manager/idle-state.png" width="480" alt="Download Manager Action Tour: Idle State (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_download_manager/idle-state.png"><img src="../screenshots/linux/showcase/gui_download_manager/idle-state.png" width="480" alt="Download Manager Action Tour: Idle State (Linux)"></a> |

<a id="start-download"></a>

## Start Download

**Trigger:** Download button · **Step id:** `start-download`

Start HTTP transfer stream with percentage progress and byte counter.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_download_manager/start-download.png"><img src="../screenshots/windows/showcase/gui_download_manager/start-download.png" width="480" alt="Download Manager Action Tour: Start Download (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_download_manager/start-download.png"><img src="../screenshots/macos/showcase/gui_download_manager/start-download.png" width="480" alt="Download Manager Action Tour: Start Download (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_download_manager/start-download.png"><img src="../screenshots/linux/showcase/gui_download_manager/start-download.png" width="480" alt="Download Manager Action Tour: Start Download (Linux)"></a> |

<a id="cancel-download"></a>

## Cancel Transfer

**Trigger:** Cancel button · **Step id:** `cancel-download`

Cancel active download, discard partially downloaded .part payload, and enable retry.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_download_manager/cancel-download.png"><img src="../screenshots/windows/showcase/gui_download_manager/cancel-download.png" width="480" alt="Download Manager Action Tour: Cancel Transfer (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_download_manager/cancel-download.png"><img src="../screenshots/macos/showcase/gui_download_manager/cancel-download.png" width="480" alt="Download Manager Action Tour: Cancel Transfer (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_download_manager/cancel-download.png"><img src="../screenshots/linux/showcase/gui_download_manager/cancel-download.png" width="480" alt="Download Manager Action Tour: Cancel Transfer (Linux)"></a> |

<a id="retry-download"></a>

## Retry Download

**Trigger:** Retry last button · **Step id:** `retry-download`

Resume or retry last failed or cancelled download URL from scratch.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_download_manager/retry-download.png"><img src="../screenshots/windows/showcase/gui_download_manager/retry-download.png" width="480" alt="Download Manager Action Tour: Retry Download (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_download_manager/retry-download.png"><img src="../screenshots/macos/showcase/gui_download_manager/retry-download.png" width="480" alt="Download Manager Action Tour: Retry Download (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_download_manager/retry-download.png"><img src="../screenshots/linux/showcase/gui_download_manager/retry-download.png" width="480" alt="Download Manager Action Tour: Retry Download (Linux)"></a> |

<a id="history-selection"></a>

## Select History Entry

**Trigger:** Completed list click · **Step id:** `history-selection`

Select past completed download record from the persisted log.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_download_manager/history-selection.png"><img src="../screenshots/windows/showcase/gui_download_manager/history-selection.png" width="480" alt="Download Manager Action Tour: Select History Entry (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_download_manager/history-selection.png"><img src="../screenshots/macos/showcase/gui_download_manager/history-selection.png" width="480" alt="Download Manager Action Tour: Select History Entry (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_download_manager/history-selection.png"><img src="../screenshots/linux/showcase/gui_download_manager/history-selection.png" width="480" alt="Download Manager Action Tour: Select History Entry (Linux)"></a> |
