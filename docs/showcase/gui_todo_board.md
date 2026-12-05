# Task Board — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_todo_board`](../../apps/native-gui-examples/examples/gui_todo_board.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_todo_board`.

**Sample data.** Populated sprint board with 8 tasks across To Do, In Progress, and Done with progress percentage.

## Actions

- [Board Overview](#overview) — *Launch*
- [Add Task](#add-task) — *Type task + Click Add Task*
- [Move Task to In Progress](#move-task-forward) — *Select card in To Do › Click →*
- [Move Task to Done](#move-task-to-done) — *Select card in In Progress › Click →*
- [Delete Task](#delete-task) — *Select card › Click ×*
- [Clear Completed Tasks](#clear-done) — *Click Clear Done*

<a id="overview"></a>

## Board Overview

**Trigger:** Launch · **Step id:** `overview`

The Kanban board opens with 8 populated tasks across columns and progress indicator.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_todo_board/overview.png"><img src="../screenshots/windows/showcase/gui_todo_board/overview.png" width="480" alt="Task Board: Board overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_todo_board/overview.png"><img src="../screenshots/macos/showcase/gui_todo_board/overview.png" width="480" alt="Task Board: Board overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_todo_board/overview.png"><img src="../screenshots/linux/showcase/gui_todo_board/overview.png" width="480" alt="Task Board: Board overview (Linux)"></a> |

<a id="add-task"></a>

## Add Task

**Trigger:** Type task + Click Add Task · **Step id:** `add-task`

Adds a new task to the To Do column.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_todo_board/add-task.png"><img src="../screenshots/windows/showcase/gui_todo_board/add-task.png" width="480" alt="Task Board: Add task (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_todo_board/add-task.png"><img src="../screenshots/macos/showcase/gui_todo_board/add-task.png" width="480" alt="Task Board: Add task (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_todo_board/add-task.png"><img src="../screenshots/linux/showcase/gui_todo_board/add-task.png" width="480" alt="Task Board: Add task (Linux)"></a> |

<a id="move-task-forward"></a>

## Move Task to In Progress

**Trigger:** Select card in To Do › Click → · **Step id:** `move-task-forward`

Moves a selected task from To Do to In Progress.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_todo_board/move-task-forward.png"><img src="../screenshots/windows/showcase/gui_todo_board/move-task-forward.png" width="480" alt="Task Board: Move task to In Progress (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_todo_board/move-task-forward.png"><img src="../screenshots/macos/showcase/gui_todo_board/move-task-forward.png" width="480" alt="Task Board: Move task to In Progress (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_todo_board/move-task-forward.png"><img src="../screenshots/linux/showcase/gui_todo_board/move-task-forward.png" width="480" alt="Task Board: Move task to In Progress (Linux)"></a> |

<a id="move-task-to-done"></a>

## Move Task to Done

**Trigger:** Select card in In Progress › Click → · **Step id:** `move-task-to-done`

Moves a task from In Progress to Done.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_todo_board/move-task-to-done.png"><img src="../screenshots/windows/showcase/gui_todo_board/move-task-to-done.png" width="480" alt="Task Board: Move task to Done (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_todo_board/move-task-to-done.png"><img src="../screenshots/macos/showcase/gui_todo_board/move-task-to-done.png" width="480" alt="Task Board: Move task to Done (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_todo_board/move-task-to-done.png"><img src="../screenshots/linux/showcase/gui_todo_board/move-task-to-done.png" width="480" alt="Task Board: Move task to Done (Linux)"></a> |

<a id="delete-task"></a>

## Delete Task

**Trigger:** Select card › Click × · **Step id:** `delete-task`

Deletes a task from the board.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_todo_board/delete-task.png"><img src="../screenshots/windows/showcase/gui_todo_board/delete-task.png" width="480" alt="Task Board: Delete task (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_todo_board/delete-task.png"><img src="../screenshots/macos/showcase/gui_todo_board/delete-task.png" width="480" alt="Task Board: Delete task (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_todo_board/delete-task.png"><img src="../screenshots/linux/showcase/gui_todo_board/delete-task.png" width="480" alt="Task Board: Delete task (Linux)"></a> |

<a id="clear-done"></a>

## Clear Completed Tasks

**Trigger:** Click Clear Done · **Step id:** `clear-done`

Removes all completed cards from the Done column.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_todo_board/clear-done.png"><img src="../screenshots/windows/showcase/gui_todo_board/clear-done.png" width="480" alt="Task Board: Clear completed tasks (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_todo_board/clear-done.png"><img src="../screenshots/macos/showcase/gui_todo_board/clear-done.png" width="480" alt="Task Board: Clear completed tasks (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_todo_board/clear-done.png"><img src="../screenshots/linux/showcase/gui_todo_board/clear-done.png" width="480" alt="Task Board: Clear completed tasks (Linux)"></a> |
