# Drawing Board — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_drawing_board`](../../apps/native-gui-examples/examples/gui_drawing_board.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_drawing_board`.

**Sample data.** 800×600 canvas initialized with pre-drawn landscape illustration (sky, grass, house, sun, trees).

## Actions

- [Canvas overview](#overview) — *Launch*
- [Select brush tool](#select-brush) — *Toolbar › Brush tool*
- [Select color swatch](#select-color) — *Palette › Color swatch*
- [Draw stroke](#draw-stroke) — *Canvas drag*
- [Undo stroke](#undo-stroke) — *Edit › Undo*
- [Save As dialog](#save-as-dialog) — *File › Save As…*
- [About dialog](#about) — *Help › About Paint*

<a id="overview"></a>

## Canvas overview

**Trigger:** Launch · **Step id:** `overview`

Paint opened with the pre-drawn landscape illustration on an 800×600 canvas.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_drawing_board/overview.png"><img src="../screenshots/windows/showcase/gui_drawing_board/overview.png" width="480" alt="Drawing Board: Canvas overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_drawing_board/overview.png"><img src="../screenshots/macos/showcase/gui_drawing_board/overview.png" width="480" alt="Drawing Board: Canvas overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_drawing_board/overview.png"><img src="../screenshots/linux/showcase/gui_drawing_board/overview.png" width="480" alt="Drawing Board: Canvas overview (Linux)"></a> |

<a id="select-brush"></a>

## Select brush tool

**Trigger:** Toolbar › Brush tool · **Step id:** `select-brush`

Selects the freehand brush tool from the toolbar.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_drawing_board/select-brush.png"><img src="../screenshots/windows/showcase/gui_drawing_board/select-brush.png" width="480" alt="Drawing Board: Select brush tool (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_drawing_board/select-brush.png"><img src="../screenshots/macos/showcase/gui_drawing_board/select-brush.png" width="480" alt="Drawing Board: Select brush tool (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_drawing_board/select-brush.png"><img src="../screenshots/linux/showcase/gui_drawing_board/select-brush.png" width="480" alt="Drawing Board: Select brush tool (Linux)"></a> |

<a id="select-color"></a>

## Select color swatch

**Trigger:** Palette › Color swatch · **Step id:** `select-color`

Selects a color from the 16-color palette row.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_drawing_board/select-color.png"><img src="../screenshots/windows/showcase/gui_drawing_board/select-color.png" width="480" alt="Drawing Board: Select color swatch (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_drawing_board/select-color.png"><img src="../screenshots/macos/showcase/gui_drawing_board/select-color.png" width="480" alt="Drawing Board: Select color swatch (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_drawing_board/select-color.png"><img src="../screenshots/linux/showcase/gui_drawing_board/select-color.png" width="480" alt="Drawing Board: Select color swatch (Linux)"></a> |

<a id="draw-stroke"></a>

## Draw stroke

**Trigger:** Canvas drag · **Step id:** `draw-stroke`

Applies a brush stroke across canvas coordinates.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_drawing_board/draw-stroke.png"><img src="../screenshots/windows/showcase/gui_drawing_board/draw-stroke.png" width="480" alt="Drawing Board: Draw stroke (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_drawing_board/draw-stroke.png"><img src="../screenshots/macos/showcase/gui_drawing_board/draw-stroke.png" width="480" alt="Drawing Board: Draw stroke (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_drawing_board/draw-stroke.png"><img src="../screenshots/linux/showcase/gui_drawing_board/draw-stroke.png" width="480" alt="Drawing Board: Draw stroke (Linux)"></a> |

<a id="undo-stroke"></a>

## Undo stroke

**Trigger:** Edit › Undo · **Step id:** `undo-stroke`

Undoes the last stroke from history.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_drawing_board/undo-stroke.png"><img src="../screenshots/windows/showcase/gui_drawing_board/undo-stroke.png" width="480" alt="Drawing Board: Undo stroke (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_drawing_board/undo-stroke.png"><img src="../screenshots/macos/showcase/gui_drawing_board/undo-stroke.png" width="480" alt="Drawing Board: Undo stroke (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_drawing_board/undo-stroke.png"><img src="../screenshots/linux/showcase/gui_drawing_board/undo-stroke.png" width="480" alt="Drawing Board: Undo stroke (Linux)"></a> |

<a id="save-as-dialog"></a>

## Save As dialog

**Trigger:** File › Save As… · **Step id:** `save-as-dialog`

Opens the modal Save As prompt with filename input.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_drawing_board/save-as-dialog.png"><img src="../screenshots/windows/showcase/gui_drawing_board/save-as-dialog.png" width="480" alt="Drawing Board: Save As dialog (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_drawing_board/save-as-dialog.png"><img src="../screenshots/macos/showcase/gui_drawing_board/save-as-dialog.png" width="480" alt="Drawing Board: Save As dialog (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_drawing_board/save-as-dialog.png"><img src="../screenshots/linux/showcase/gui_drawing_board/save-as-dialog.png" width="480" alt="Drawing Board: Save As dialog (Linux)"></a> |

<a id="about"></a>

## About dialog

**Trigger:** Help › About Paint · **Step id:** `about`

Displays product and canvas dimensions in the status bar.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_drawing_board/about.png"><img src="../screenshots/windows/showcase/gui_drawing_board/about.png" width="480" alt="Drawing Board: About dialog (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_drawing_board/about.png"><img src="../screenshots/macos/showcase/gui_drawing_board/about.png" width="480" alt="Drawing Board: About dialog (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_drawing_board/about.png"><img src="../screenshots/linux/showcase/gui_drawing_board/about.png" width="480" alt="Drawing Board: About dialog (Linux)"></a> |
