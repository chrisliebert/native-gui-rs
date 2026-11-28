# CSV Workbench — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_csv_editor`](../../apps/native-gui-examples/examples/gui_csv_editor.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_csv_editor`.

**Sample data.** sales_pipeline.csv: 120 sales deals with deal id, company, contact, country, stage, amount, close date, and owner. Company names contain quoted commas, and three blank amounts plus one `TBD` give the validator real findings.

## Actions

- [Open a CSV and preview the import](#open-preview) — *Open CSV…*
- [Confirm the import](#confirm-import) — *Confirm import*
- [Next page](#next-page) — *Next / index*
- [Previous page](#previous-page) — *Previous page*
- [Inspect a cell](#select-cell) — *Click a grid cell*
- [Filter records](#filter) — *Filter*
- [Reset the view](#reset-view) — *Reset view*
- [Sort by the selected column](#sort) — *Sort col*
- [Validate a column](#validate) — *Validate*
- [Edit a cell](#apply-cell) — *Apply cell*
- [Undo an edit](#undo) — *Undo*
- [Redo an edit](#redo) — *Redo*
- [Copy cells](#copy) — *Copy*
- [Paste cells](#paste) — *Paste*
- [Export the visible records](#export) — *Export visible…*

<a id="open-preview"></a>

## Open a CSV and preview the import

**Trigger:** Open CSV… · **Step id:** `open-preview`

The sniffed import proposal: detected delimiter, header row, and a preview page of records, waiting for confirmation.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/open-preview.png"><img src="../screenshots/windows/showcase/gui_csv_editor/open-preview.png" width="480" alt="CSV Workbench: Open a CSV and preview the import (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/open-preview.png"><img src="../screenshots/macos/showcase/gui_csv_editor/open-preview.png" width="480" alt="CSV Workbench: Open a CSV and preview the import (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/open-preview.png"><img src="../screenshots/linux/showcase/gui_csv_editor/open-preview.png" width="480" alt="CSV Workbench: Open a CSV and preview the import (Linux)"></a> |

<a id="confirm-import"></a>

## Confirm the import

**Trigger:** Confirm import · **Step id:** `confirm-import`

The confirmed document, indexed and shown one page at a time in the grid.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/confirm-import.png"><img src="../screenshots/windows/showcase/gui_csv_editor/confirm-import.png" width="480" alt="CSV Workbench: Confirm the import (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/confirm-import.png"><img src="../screenshots/macos/showcase/gui_csv_editor/confirm-import.png" width="480" alt="CSV Workbench: Confirm the import (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/confirm-import.png"><img src="../screenshots/linux/showcase/gui_csv_editor/confirm-import.png" width="480" alt="CSV Workbench: Confirm the import (Linux)"></a> |

<a id="next-page"></a>

## Next page

**Trigger:** Next / index · **Step id:** `next-page`

Page two of the indexed records; indexing continues on demand as you page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/next-page.png"><img src="../screenshots/windows/showcase/gui_csv_editor/next-page.png" width="480" alt="CSV Workbench: Next page (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/next-page.png"><img src="../screenshots/macos/showcase/gui_csv_editor/next-page.png" width="480" alt="CSV Workbench: Next page (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/next-page.png"><img src="../screenshots/linux/showcase/gui_csv_editor/next-page.png" width="480" alt="CSV Workbench: Next page (Linux)"></a> |

<a id="previous-page"></a>

## Previous page

**Trigger:** Previous page · **Step id:** `previous-page`

Back to the first page, header row included.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/previous-page.png"><img src="../screenshots/windows/showcase/gui_csv_editor/previous-page.png" width="480" alt="CSV Workbench: Previous page (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/previous-page.png"><img src="../screenshots/macos/showcase/gui_csv_editor/previous-page.png" width="480" alt="CSV Workbench: Previous page (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/previous-page.png"><img src="../screenshots/linux/showcase/gui_csv_editor/previous-page.png" width="480" alt="CSV Workbench: Previous page (Linux)"></a> |

<a id="select-cell"></a>

## Inspect a cell

**Trigger:** Click a grid cell · **Step id:** `select-cell`

Selecting a cell loads its value into the inspector below the grid.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/select-cell.png"><img src="../screenshots/windows/showcase/gui_csv_editor/select-cell.png" width="480" alt="CSV Workbench: Inspect a cell (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/select-cell.png"><img src="../screenshots/macos/showcase/gui_csv_editor/select-cell.png" width="480" alt="CSV Workbench: Inspect a cell (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/select-cell.png"><img src="../screenshots/linux/showcase/gui_csv_editor/select-cell.png" width="480" alt="CSV Workbench: Inspect a cell (Linux)"></a> |

<a id="filter"></a>

## Filter records

**Trigger:** Filter · **Step id:** `filter`

Every record that mentions Germany in any column.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/filter.png"><img src="../screenshots/windows/showcase/gui_csv_editor/filter.png" width="480" alt="CSV Workbench: Filter records (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/filter.png"><img src="../screenshots/macos/showcase/gui_csv_editor/filter.png" width="480" alt="CSV Workbench: Filter records (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/filter.png"><img src="../screenshots/linux/showcase/gui_csv_editor/filter.png" width="480" alt="CSV Workbench: Filter records (Linux)"></a> |

<a id="reset-view"></a>

## Reset the view

**Trigger:** Reset view · **Step id:** `reset-view`

Clears the filter and sort and returns to all document records.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/reset-view.png"><img src="../screenshots/windows/showcase/gui_csv_editor/reset-view.png" width="480" alt="CSV Workbench: Reset the view (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/reset-view.png"><img src="../screenshots/macos/showcase/gui_csv_editor/reset-view.png" width="480" alt="CSV Workbench: Reset the view (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/reset-view.png"><img src="../screenshots/linux/showcase/gui_csv_editor/reset-view.png" width="480" alt="CSV Workbench: Reset the view (Linux)"></a> |

<a id="sort"></a>

## Sort by the selected column

**Trigger:** Sort col · **Step id:** `sort`

Deals sorted by stage, the column of the selected cell.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/sort.png"><img src="../screenshots/windows/showcase/gui_csv_editor/sort.png" width="480" alt="CSV Workbench: Sort by the selected column (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/sort.png"><img src="../screenshots/macos/showcase/gui_csv_editor/sort.png" width="480" alt="CSV Workbench: Sort by the selected column (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/sort.png"><img src="../screenshots/linux/showcase/gui_csv_editor/sort.png" width="480" alt="CSV Workbench: Sort by the selected column (Linux)"></a> |

<a id="validate"></a>

## Validate a column

**Trigger:** Validate · **Step id:** `validate`

Validate counts blanks once and applies the type the column fits (number here), flagging the 3 blank amounts and the TBD one.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/validate.png"><img src="../screenshots/windows/showcase/gui_csv_editor/validate.png" width="480" alt="CSV Workbench: Validate a column (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/validate.png"><img src="../screenshots/macos/showcase/gui_csv_editor/validate.png" width="480" alt="CSV Workbench: Validate a column (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/validate.png"><img src="../screenshots/linux/showcase/gui_csv_editor/validate.png" width="480" alt="CSV Workbench: Validate a column (Linux)"></a> |

<a id="apply-cell"></a>

## Edit a cell

**Trigger:** Apply cell · **Step id:** `apply-cell`

A deal moved to Closed Won through the inspector, committed as an undoable transaction.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/apply-cell.png"><img src="../screenshots/windows/showcase/gui_csv_editor/apply-cell.png" width="480" alt="CSV Workbench: Edit a cell (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/apply-cell.png"><img src="../screenshots/macos/showcase/gui_csv_editor/apply-cell.png" width="480" alt="CSV Workbench: Edit a cell (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/apply-cell.png"><img src="../screenshots/linux/showcase/gui_csv_editor/apply-cell.png" width="480" alt="CSV Workbench: Edit a cell (Linux)"></a> |

<a id="undo"></a>

## Undo an edit

**Trigger:** Undo · **Step id:** `undo`

The previous edit rolled back.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/undo.png"><img src="../screenshots/windows/showcase/gui_csv_editor/undo.png" width="480" alt="CSV Workbench: Undo an edit (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/undo.png"><img src="../screenshots/macos/showcase/gui_csv_editor/undo.png" width="480" alt="CSV Workbench: Undo an edit (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/undo.png"><img src="../screenshots/linux/showcase/gui_csv_editor/undo.png" width="480" alt="CSV Workbench: Undo an edit (Linux)"></a> |

<a id="redo"></a>

## Redo an edit

**Trigger:** Redo · **Step id:** `redo`

The undone edit re-applied.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/redo.png"><img src="../screenshots/windows/showcase/gui_csv_editor/redo.png" width="480" alt="CSV Workbench: Redo an edit (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/redo.png"><img src="../screenshots/macos/showcase/gui_csv_editor/redo.png" width="480" alt="CSV Workbench: Redo an edit (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/redo.png"><img src="../screenshots/linux/showcase/gui_csv_editor/redo.png" width="480" alt="CSV Workbench: Redo an edit (Linux)"></a> |

<a id="copy"></a>

## Copy cells

**Trigger:** Copy · **Step id:** `copy`

The selected cell copied to the clipboard as quoted TSV.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/copy.png"><img src="../screenshots/windows/showcase/gui_csv_editor/copy.png" width="480" alt="CSV Workbench: Copy cells (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/copy.png"><img src="../screenshots/macos/showcase/gui_csv_editor/copy.png" width="480" alt="CSV Workbench: Copy cells (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/copy.png"><img src="../screenshots/linux/showcase/gui_csv_editor/copy.png" width="480" alt="CSV Workbench: Copy cells (Linux)"></a> |

<a id="paste"></a>

## Paste cells

**Trigger:** Paste · **Step id:** `paste`

A copied company name pasted into another deal as one edit transaction.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/paste.png"><img src="../screenshots/windows/showcase/gui_csv_editor/paste.png" width="480" alt="CSV Workbench: Paste cells (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/paste.png"><img src="../screenshots/macos/showcase/gui_csv_editor/paste.png" width="480" alt="CSV Workbench: Paste cells (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/paste.png"><img src="../screenshots/linux/showcase/gui_csv_editor/paste.png" width="480" alt="CSV Workbench: Paste cells (Linux)"></a> |

<a id="export"></a>

## Export the visible records

**Trigger:** Export visible… · **Step id:** `export`

The filtered German deals written to a new CSV file.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_csv_editor/export.png"><img src="../screenshots/windows/showcase/gui_csv_editor/export.png" width="480" alt="CSV Workbench: Export the visible records (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_csv_editor/export.png"><img src="../screenshots/macos/showcase/gui_csv_editor/export.png" width="480" alt="CSV Workbench: Export the visible records (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_csv_editor/export.png"><img src="../screenshots/linux/showcase/gui_csv_editor/export.png" width="480" alt="CSV Workbench: Export the visible records (Linux)"></a> |
