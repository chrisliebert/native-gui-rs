# Spreadsheet — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_spreadsheet`](../../apps/native-gui-examples/examples/gui_spreadsheet.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_spreadsheet`.

**Sample data.** Office equipment procurement budget sheet with standing desks, monitor arms, USB-C docks, and keyboards. Includes quantities, unit prices, taxable status flags, line totals, and grand total.

## Actions

- [Procurement Budget Sheet](#overview) — *Launch*
- [Select Table Cell](#select-cell) — *Grid › Click cell A2*
- [Select Quantity Cell](#select-qty) — *Grid › Click cell B2*
- [Select Price Cell](#select-price) — *Grid › Click cell C2*
- [Select Grand Total](#select-total) — *Grid › Click cell E6*
- [Copy Selected Cells as TSV](#copy-cells) — *Toolbar › Copy cells*

<a id="overview"></a>

## Procurement Budget Sheet

**Trigger:** Launch · **Step id:** `overview`

Populated spreadsheet grid with line items, formatted prices, and live totals.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_spreadsheet/overview.png"><img src="../screenshots/windows/showcase/gui_spreadsheet/overview.png" width="480" alt="Spreadsheet: Procurement budget sheet (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_spreadsheet/overview.png"><img src="../screenshots/macos/showcase/gui_spreadsheet/overview.png" width="480" alt="Spreadsheet: Procurement budget sheet (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_spreadsheet/overview.png"><img src="../screenshots/linux/showcase/gui_spreadsheet/overview.png" width="480" alt="Spreadsheet: Procurement budget sheet (Linux)"></a> |

<a id="select-cell"></a>

## Select Table Cell

**Trigger:** Grid › Click cell A2 · **Step id:** `select-cell`

Selects the 'Standing desk' line item description cell.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_spreadsheet/select-cell.png"><img src="../screenshots/windows/showcase/gui_spreadsheet/select-cell.png" width="480" alt="Spreadsheet: Select table cell (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_spreadsheet/select-cell.png"><img src="../screenshots/macos/showcase/gui_spreadsheet/select-cell.png" width="480" alt="Spreadsheet: Select table cell (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_spreadsheet/select-cell.png"><img src="../screenshots/linux/showcase/gui_spreadsheet/select-cell.png" width="480" alt="Spreadsheet: Select table cell (Linux)"></a> |

<a id="select-qty"></a>

## Select Quantity Cell

**Trigger:** Grid › Click cell B2 · **Step id:** `select-qty`

Selects the editable quantity cell for Standing desk.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_spreadsheet/select-qty.png"><img src="../screenshots/windows/showcase/gui_spreadsheet/select-qty.png" width="480" alt="Spreadsheet: Select quantity cell (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_spreadsheet/select-qty.png"><img src="../screenshots/macos/showcase/gui_spreadsheet/select-qty.png" width="480" alt="Spreadsheet: Select quantity cell (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_spreadsheet/select-qty.png"><img src="../screenshots/linux/showcase/gui_spreadsheet/select-qty.png" width="480" alt="Spreadsheet: Select quantity cell (Linux)"></a> |

<a id="select-price"></a>

## Select Price Cell

**Trigger:** Grid › Click cell C2 · **Step id:** `select-price`

Selects the unit price cell ($449.00).

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_spreadsheet/select-price.png"><img src="../screenshots/windows/showcase/gui_spreadsheet/select-price.png" width="480" alt="Spreadsheet: Select price cell (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_spreadsheet/select-price.png"><img src="../screenshots/macos/showcase/gui_spreadsheet/select-price.png" width="480" alt="Spreadsheet: Select price cell (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_spreadsheet/select-price.png"><img src="../screenshots/linux/showcase/gui_spreadsheet/select-price.png" width="480" alt="Spreadsheet: Select price cell (Linux)"></a> |

<a id="select-total"></a>

## Select Grand Total

**Trigger:** Grid › Click cell E6 · **Step id:** `select-total`

Inspects computed grand total cell in the bottom row.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_spreadsheet/select-total.png"><img src="../screenshots/windows/showcase/gui_spreadsheet/select-total.png" width="480" alt="Spreadsheet: Select grand total (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_spreadsheet/select-total.png"><img src="../screenshots/macos/showcase/gui_spreadsheet/select-total.png" width="480" alt="Spreadsheet: Select grand total (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_spreadsheet/select-total.png"><img src="../screenshots/linux/showcase/gui_spreadsheet/select-total.png" width="480" alt="Spreadsheet: Select grand total (Linux)"></a> |

<a id="copy-cells"></a>

## Copy Selected Cells as TSV

**Trigger:** Toolbar › Copy cells · **Step id:** `copy-cells`

Copies the selected cell range formatted as tab-separated values to the clipboard.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_spreadsheet/copy-cells.png"><img src="../screenshots/windows/showcase/gui_spreadsheet/copy-cells.png" width="480" alt="Spreadsheet: Copy selected cells as TSV (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_spreadsheet/copy-cells.png"><img src="../screenshots/macos/showcase/gui_spreadsheet/copy-cells.png" width="480" alt="Spreadsheet: Copy selected cells as TSV (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_spreadsheet/copy-cells.png"><img src="../screenshots/linux/showcase/gui_spreadsheet/copy-cells.png" width="480" alt="Spreadsheet: Copy selected cells as TSV (Linux)"></a> |
