# Text Editor — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_text_editor`](../../apps/native-gui-examples/examples/gui_text_editor.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_text_editor`.

**Sample data.** Multi-paragraph technical document covering native-gui architecture and features with frequent occurrences of 'native', 'platform', and 'Rust'.

## Actions

- [Document Overview](#overview) — *Launch*
- [Find First Match](#find-first) — *Edit › Find…*
- [Find Next Match](#find-next) — *Edit › Find Next*
- [Replace All Occurrences](#replace-all) — *Edit › Replace All*
- [Undo Replacement](#undo-replace) — *Edit › Undo*
- [Open Recent Dialog](#open-recent-dialog) — *File › Open Recent…*

<a id="overview"></a>

## Document Overview

**Trigger:** Launch · **Step id:** `overview`

The editor window with multi-paragraph sample text loaded, showing character count and ready status.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_text_editor/overview.png"><img src="../screenshots/windows/showcase/gui_text_editor/overview.png" width="480" alt="Text Editor: Document overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_text_editor/overview.png"><img src="../screenshots/macos/showcase/gui_text_editor/overview.png" width="480" alt="Text Editor: Document overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_text_editor/overview.png"><img src="../screenshots/linux/showcase/gui_text_editor/overview.png" width="480" alt="Text Editor: Document overview (Linux)"></a> |

<a id="find-first"></a>

## Find First Match

**Trigger:** Edit › Find… · **Step id:** `find-first`

Finds the first occurrence of 'native' in the document, reporting byte offset and match 1 of 4.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_text_editor/find-first.png"><img src="../screenshots/windows/showcase/gui_text_editor/find-first.png" width="480" alt="Text Editor: Find first match (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_text_editor/find-first.png"><img src="../screenshots/macos/showcase/gui_text_editor/find-first.png" width="480" alt="Text Editor: Find first match (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_text_editor/find-first.png"><img src="../screenshots/linux/showcase/gui_text_editor/find-first.png" width="480" alt="Text Editor: Find first match (Linux)"></a> |

<a id="find-next"></a>

## Find Next Match

**Trigger:** Edit › Find Next · **Step id:** `find-next`

Advances the find cursor to the second occurrence of 'native' (match 2 of 4).

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_text_editor/find-next.png"><img src="../screenshots/windows/showcase/gui_text_editor/find-next.png" width="480" alt="Text Editor: Find next match (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_text_editor/find-next.png"><img src="../screenshots/macos/showcase/gui_text_editor/find-next.png" width="480" alt="Text Editor: Find next match (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_text_editor/find-next.png"><img src="../screenshots/linux/showcase/gui_text_editor/find-next.png" width="480" alt="Text Editor: Find next match (Linux)"></a> |

<a id="replace-all"></a>

## Replace All Occurrences

**Trigger:** Edit › Replace All · **Step id:** `replace-all`

Replaces all occurrences of 'native' with 'NATIVE-GUI', updating dirty state and text area.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_text_editor/replace-all.png"><img src="../screenshots/windows/showcase/gui_text_editor/replace-all.png" width="480" alt="Text Editor: Replace all occurrences (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_text_editor/replace-all.png"><img src="../screenshots/macos/showcase/gui_text_editor/replace-all.png" width="480" alt="Text Editor: Replace all occurrences (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_text_editor/replace-all.png"><img src="../screenshots/linux/showcase/gui_text_editor/replace-all.png" width="480" alt="Text Editor: Replace all occurrences (Linux)"></a> |

<a id="undo-replace"></a>

## Undo Replacement

**Trigger:** Edit › Undo · **Step id:** `undo-replace`

Undoes the batch replacement, reverting the document text to its original content.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_text_editor/undo-replace.png"><img src="../screenshots/windows/showcase/gui_text_editor/undo-replace.png" width="480" alt="Text Editor: Undo replacement (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_text_editor/undo-replace.png"><img src="../screenshots/macos/showcase/gui_text_editor/undo-replace.png" width="480" alt="Text Editor: Undo replacement (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_text_editor/undo-replace.png"><img src="../screenshots/linux/showcase/gui_text_editor/undo-replace.png" width="480" alt="Text Editor: Undo replacement (Linux)"></a> |

<a id="open-recent-dialog"></a>

## Open Recent Dialog

**Trigger:** File › Open Recent… · **Step id:** `open-recent-dialog`

Opens the Open Recent prompt dialog showing the MRU document list.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_text_editor/open-recent-dialog.png"><img src="../screenshots/windows/showcase/gui_text_editor/open-recent-dialog.png" width="480" alt="Text Editor: Open Recent dialog (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_text_editor/open-recent-dialog.png"><img src="../screenshots/macos/showcase/gui_text_editor/open-recent-dialog.png" width="480" alt="Text Editor: Open Recent dialog (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_text_editor/open-recent-dialog.png"><img src="../screenshots/linux/showcase/gui_text_editor/open-recent-dialog.png" width="480" alt="Text Editor: Open Recent dialog (Linux)"></a> |
