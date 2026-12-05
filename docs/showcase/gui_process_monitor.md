# Process Monitor — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_process_monitor`](../../apps/native-gui-examples/examples/gui_process_monitor.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_process_monitor`.

**Sample data.** the demo echo command's four output lines, a finished-job process tree, a clean exit status code 0, and the log tail scroll view.

## Actions

- [Process Monitor Overview](#overview) — *Launch*
- [Edit Command Line](#type-command) — *Command input*
- [Start Background Process](#start-process) — *Toolbar › Start*
- [Cancel Running Process](#cancel-process) — *Toolbar › Cancel*
- [Select a Process in the Job Tree](#select-process) — *Job process tree*
- [Kill the Selected Process](#kill-process) — *Toolbar › Kill*
- [Kill the Selected Process Tree](#kill-tree) — *Toolbar › Kill tree*

<a id="overview"></a>

## Process Monitor Overview

**Trigger:** Launch · **Step id:** `overview`

Populated output console showing captured lines and exited 0 status.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_process_monitor/overview.png"><img src="../screenshots/windows/showcase/gui_process_monitor/overview.png" width="480" alt="Process Monitor: Process monitor overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_process_monitor/overview.png"><img src="../screenshots/macos/showcase/gui_process_monitor/overview.png" width="480" alt="Process Monitor: Process monitor overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_process_monitor/overview.png"><img src="../screenshots/linux/showcase/gui_process_monitor/overview.png" width="480" alt="Process Monitor: Process monitor overview (Linux)"></a> |

<a id="type-command"></a>

## Edit Command Line

**Trigger:** Command input · **Step id:** `type-command`

Updates the subprocess command to execute.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_process_monitor/type-command.png"><img src="../screenshots/windows/showcase/gui_process_monitor/type-command.png" width="480" alt="Process Monitor: Edit command line (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_process_monitor/type-command.png"><img src="../screenshots/macos/showcase/gui_process_monitor/type-command.png" width="480" alt="Process Monitor: Edit command line (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_process_monitor/type-command.png"><img src="../screenshots/linux/showcase/gui_process_monitor/type-command.png" width="480" alt="Process Monitor: Edit command line (Linux)"></a> |

<a id="start-process"></a>

## Start Background Process

**Trigger:** Toolbar › Start · **Step id:** `start-process`

Spawns worker thread to stream subprocess output.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_process_monitor/start-process.png"><img src="../screenshots/windows/showcase/gui_process_monitor/start-process.png" width="480" alt="Process Monitor: Start background process (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_process_monitor/start-process.png"><img src="../screenshots/macos/showcase/gui_process_monitor/start-process.png" width="480" alt="Process Monitor: Start background process (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_process_monitor/start-process.png"><img src="../screenshots/linux/showcase/gui_process_monitor/start-process.png" width="480" alt="Process Monitor: Start background process (Linux)"></a> |

<a id="cancel-process"></a>

## Cancel Running Process

**Trigger:** Toolbar › Cancel · **Step id:** `cancel-process`

Kills the launched job's whole process tree and reaps the child.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_process_monitor/cancel-process.png"><img src="../screenshots/windows/showcase/gui_process_monitor/cancel-process.png" width="480" alt="Process Monitor: Cancel running process (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_process_monitor/cancel-process.png"><img src="../screenshots/macos/showcase/gui_process_monitor/cancel-process.png" width="480" alt="Process Monitor: Cancel running process (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_process_monitor/cancel-process.png"><img src="../screenshots/linux/showcase/gui_process_monitor/cancel-process.png" width="480" alt="Process Monitor: Cancel running process (Linux)"></a> |

<a id="select-process"></a>

## Select a Process in the Job Tree

**Trigger:** Job process tree · **Step id:** `select-process`

Picks the process that Kill / Kill tree target (default: the job root).

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_process_monitor/select-process.png"><img src="../screenshots/windows/showcase/gui_process_monitor/select-process.png" width="480" alt="Process Monitor: Select a process in the job tree (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_process_monitor/select-process.png"><img src="../screenshots/macos/showcase/gui_process_monitor/select-process.png" width="480" alt="Process Monitor: Select a process in the job tree (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_process_monitor/select-process.png"><img src="../screenshots/linux/showcase/gui_process_monitor/select-process.png" width="480" alt="Process Monitor: Select a process in the job tree (Linux)"></a> |

<a id="kill-process"></a>

## Kill the Selected Process

**Trigger:** Toolbar › Kill · **Step id:** `kill-process`

Confirms, then terminates the selected job process immediately (SIGKILL / TerminateProcess).

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_process_monitor/kill-process.png"><img src="../screenshots/windows/showcase/gui_process_monitor/kill-process.png" width="480" alt="Process Monitor: Kill the selected process (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_process_monitor/kill-process.png"><img src="../screenshots/macos/showcase/gui_process_monitor/kill-process.png" width="480" alt="Process Monitor: Kill the selected process (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_process_monitor/kill-process.png"><img src="../screenshots/linux/showcase/gui_process_monitor/kill-process.png" width="480" alt="Process Monitor: Kill the selected process (Linux)"></a> |

<a id="kill-tree"></a>

## Kill the Selected Process Tree

**Trigger:** Toolbar › Kill tree · **Step id:** `kill-tree`

Confirms, then kills the selected process and all descendants (process group / job object for the root).

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_process_monitor/kill-tree.png"><img src="../screenshots/windows/showcase/gui_process_monitor/kill-tree.png" width="480" alt="Process Monitor: Kill the selected process tree (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_process_monitor/kill-tree.png"><img src="../screenshots/macos/showcase/gui_process_monitor/kill-tree.png" width="480" alt="Process Monitor: Kill the selected process tree (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_process_monitor/kill-tree.png"><img src="../screenshots/linux/showcase/gui_process_monitor/kill-tree.png" width="480" alt="Process Monitor: Kill the selected process tree (Linux)"></a> |
