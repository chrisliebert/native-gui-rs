# Markdown Editor — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_markdown_editor`](../../apps/native-gui-examples/examples/gui_markdown_editor.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_markdown_editor`.

**Sample data.** Rich markdown document with level 1-3 headings, bold, italic, code, task list, table, and quote.

## Actions

- [Markdown document overview](#overview) — *Launch*
- [Toggle theme](#toggle-theme) — *View › Toggle Theme*
- [Insert table](#insert-table) — *Insert › Table (3x3)*
- [Insert horizontal rule](#insert-rule) — *Insert › Horizontal Rule*
- [Toggle word wrap](#word-wrap) — *View › Word Wrap*
- [About dialog](#about) — *Help › About Markdown Editor*

<a id="overview"></a>

## Markdown document overview

**Trigger:** Launch · **Step id:** `overview`

Markdown Editor opened with rich formatted markdown text, showing word count and styled headings/lists.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_markdown_editor/overview.png"><img src="../screenshots/windows/showcase/gui_markdown_editor/overview.png" width="480" alt="Markdown Editor: Markdown document overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_markdown_editor/overview.png"><img src="../screenshots/macos/showcase/gui_markdown_editor/overview.png" width="480" alt="Markdown Editor: Markdown document overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_markdown_editor/overview.png"><img src="../screenshots/linux/showcase/gui_markdown_editor/overview.png" width="480" alt="Markdown Editor: Markdown document overview (Linux)"></a> |

<a id="toggle-theme"></a>

## Toggle theme

**Trigger:** View › Toggle Theme · **Step id:** `toggle-theme`

Toggles between Light and Dark themes, updating rich text runs with theme styling.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_markdown_editor/toggle-theme.png"><img src="../screenshots/windows/showcase/gui_markdown_editor/toggle-theme.png" width="480" alt="Markdown Editor: Toggle theme (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_markdown_editor/toggle-theme.png"><img src="../screenshots/macos/showcase/gui_markdown_editor/toggle-theme.png" width="480" alt="Markdown Editor: Toggle theme (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_markdown_editor/toggle-theme.png"><img src="../screenshots/linux/showcase/gui_markdown_editor/toggle-theme.png" width="480" alt="Markdown Editor: Toggle theme (Linux)"></a> |

<a id="insert-table"></a>

## Insert table

**Trigger:** Insert › Table (3x3) · **Step id:** `insert-table`

Inserts a 3x3 markdown table template, recomputing text spans and word count.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_markdown_editor/insert-table.png"><img src="../screenshots/windows/showcase/gui_markdown_editor/insert-table.png" width="480" alt="Markdown Editor: Insert table (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_markdown_editor/insert-table.png"><img src="../screenshots/macos/showcase/gui_markdown_editor/insert-table.png" width="480" alt="Markdown Editor: Insert table (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_markdown_editor/insert-table.png"><img src="../screenshots/linux/showcase/gui_markdown_editor/insert-table.png" width="480" alt="Markdown Editor: Insert table (Linux)"></a> |

<a id="insert-rule"></a>

## Insert horizontal rule

**Trigger:** Insert › Horizontal Rule · **Step id:** `insert-rule`

Appends a horizontal divider rule to the document.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_markdown_editor/insert-rule.png"><img src="../screenshots/windows/showcase/gui_markdown_editor/insert-rule.png" width="480" alt="Markdown Editor: Insert horizontal rule (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_markdown_editor/insert-rule.png"><img src="../screenshots/macos/showcase/gui_markdown_editor/insert-rule.png" width="480" alt="Markdown Editor: Insert horizontal rule (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_markdown_editor/insert-rule.png"><img src="../screenshots/linux/showcase/gui_markdown_editor/insert-rule.png" width="480" alt="Markdown Editor: Insert horizontal rule (Linux)"></a> |

<a id="word-wrap"></a>

## Toggle word wrap

**Trigger:** View › Word Wrap · **Step id:** `word-wrap`

Toggles word wrapping in the editor view.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_markdown_editor/word-wrap.png"><img src="../screenshots/windows/showcase/gui_markdown_editor/word-wrap.png" width="480" alt="Markdown Editor: Toggle word wrap (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_markdown_editor/word-wrap.png"><img src="../screenshots/macos/showcase/gui_markdown_editor/word-wrap.png" width="480" alt="Markdown Editor: Toggle word wrap (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_markdown_editor/word-wrap.png"><img src="../screenshots/linux/showcase/gui_markdown_editor/word-wrap.png" width="480" alt="Markdown Editor: Toggle word wrap (Linux)"></a> |

<a id="about"></a>

## About dialog

**Trigger:** Help › About Markdown Editor · **Step id:** `about`

Shows product version and summary in the status bar.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_markdown_editor/about.png"><img src="../screenshots/windows/showcase/gui_markdown_editor/about.png" width="480" alt="Markdown Editor: About dialog (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_markdown_editor/about.png"><img src="../screenshots/macos/showcase/gui_markdown_editor/about.png" width="480" alt="Markdown Editor: About dialog (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_markdown_editor/about.png"><img src="../screenshots/linux/showcase/gui_markdown_editor/about.png" width="480" alt="Markdown Editor: About dialog (Linux)"></a> |
