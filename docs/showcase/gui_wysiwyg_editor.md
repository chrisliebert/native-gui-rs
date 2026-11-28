# WYSIWYG Visual Designer — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_wysiwyg_editor`](../../apps/native-gui-examples/examples/gui_wysiwyg_editor.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_wysiwyg_editor`.

**Sample data.** Pre-built dialog form design document with absolute coordinates: window frame, form container, text input fields, and action buttons.

## Actions

- [Design document overview](#overview) — *Launch*
- [Select node in widget tree](#select-node) — *Tree selection click*
- [Place widget from palette](#place-widget) — *Palette click + Canvas click*
- [Undo placement](#undo-placement) — *Edit › Undo*
- [Load template](#load-template) — *File › Templates › Calculator grid*
- [View tutorial tip](#tutorial-tip) — *View › Tutorial Tip*

<a id="overview"></a>

## Design document overview

**Trigger:** Launch · **Step id:** `overview`

The visual designer opened with a populated dialog form template, showing container and form controls in the canvas and tree.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wysiwyg_editor/overview.png"><img src="../screenshots/windows/showcase/gui_wysiwyg_editor/overview.png" width="480" alt="WYSIWYG Visual Designer: Design document overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wysiwyg_editor/overview.png"><img src="../screenshots/macos/showcase/gui_wysiwyg_editor/overview.png" width="480" alt="WYSIWYG Visual Designer: Design document overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wysiwyg_editor/overview.png"><img src="../screenshots/linux/showcase/gui_wysiwyg_editor/overview.png" width="480" alt="WYSIWYG Visual Designer: Design document overview (Linux)"></a> |

<a id="select-node"></a>

## Select node in widget tree

**Trigger:** Tree selection click · **Step id:** `select-node`

Selects a node from the document tree; property inspector updates with the node kind and id.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wysiwyg_editor/select-node.png"><img src="../screenshots/windows/showcase/gui_wysiwyg_editor/select-node.png" width="480" alt="WYSIWYG Visual Designer: Select node in widget tree (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wysiwyg_editor/select-node.png"><img src="../screenshots/macos/showcase/gui_wysiwyg_editor/select-node.png" width="480" alt="WYSIWYG Visual Designer: Select node in widget tree (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wysiwyg_editor/select-node.png"><img src="../screenshots/linux/showcase/gui_wysiwyg_editor/select-node.png" width="480" alt="WYSIWYG Visual Designer: Select node in widget tree (Linux)"></a> |

<a id="place-widget"></a>

## Place widget from palette

**Trigger:** Palette click + Canvas click · **Step id:** `place-widget`

Arms the Button widget kind in the palette and clicks the canvas to place it at absolute coordinates.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wysiwyg_editor/place-widget.png"><img src="../screenshots/windows/showcase/gui_wysiwyg_editor/place-widget.png" width="480" alt="WYSIWYG Visual Designer: Place widget from palette (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wysiwyg_editor/place-widget.png"><img src="../screenshots/macos/showcase/gui_wysiwyg_editor/place-widget.png" width="480" alt="WYSIWYG Visual Designer: Place widget from palette (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wysiwyg_editor/place-widget.png"><img src="../screenshots/linux/showcase/gui_wysiwyg_editor/place-widget.png" width="480" alt="WYSIWYG Visual Designer: Place widget from palette (Linux)"></a> |

<a id="undo-placement"></a>

## Undo placement

**Trigger:** Edit › Undo · **Step id:** `undo-placement`

Undoes the last action, restoring the document canvas and tree hierarchy.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wysiwyg_editor/undo-placement.png"><img src="../screenshots/windows/showcase/gui_wysiwyg_editor/undo-placement.png" width="480" alt="WYSIWYG Visual Designer: Undo placement (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wysiwyg_editor/undo-placement.png"><img src="../screenshots/macos/showcase/gui_wysiwyg_editor/undo-placement.png" width="480" alt="WYSIWYG Visual Designer: Undo placement (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wysiwyg_editor/undo-placement.png"><img src="../screenshots/linux/showcase/gui_wysiwyg_editor/undo-placement.png" width="480" alt="WYSIWYG Visual Designer: Undo placement (Linux)"></a> |

<a id="load-template"></a>

## Load template

**Trigger:** File › Templates › Calculator grid · **Step id:** `load-template`

Loads the calculator keypad template into a new tab.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wysiwyg_editor/load-template.png"><img src="../screenshots/windows/showcase/gui_wysiwyg_editor/load-template.png" width="480" alt="WYSIWYG Visual Designer: Load template (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wysiwyg_editor/load-template.png"><img src="../screenshots/macos/showcase/gui_wysiwyg_editor/load-template.png" width="480" alt="WYSIWYG Visual Designer: Load template (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wysiwyg_editor/load-template.png"><img src="../screenshots/linux/showcase/gui_wysiwyg_editor/load-template.png" width="480" alt="WYSIWYG Visual Designer: Load template (Linux)"></a> |

<a id="tutorial-tip"></a>

## View tutorial tip

**Trigger:** View › Tutorial Tip · **Step id:** `tutorial-tip`

Cycles through the in-app design walkthrough steps in the status line.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_wysiwyg_editor/tutorial-tip.png"><img src="../screenshots/windows/showcase/gui_wysiwyg_editor/tutorial-tip.png" width="480" alt="WYSIWYG Visual Designer: View tutorial tip (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_wysiwyg_editor/tutorial-tip.png"><img src="../screenshots/macos/showcase/gui_wysiwyg_editor/tutorial-tip.png" width="480" alt="WYSIWYG Visual Designer: View tutorial tip (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_wysiwyg_editor/tutorial-tip.png"><img src="../screenshots/linux/showcase/gui_wysiwyg_editor/tutorial-tip.png" width="480" alt="WYSIWYG Visual Designer: View tutorial tip (Linux)"></a> |
