# SQLite Explorer — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_sqlite_explorer`](../../apps/native-gui-examples/examples/gui_sqlite_explorer.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_sqlite_explorer`.

**Sample data.** Northwind Outfitters, a six-table retail database: 24 customers, 5 categories, 16 products, 40 orders with 79 priced line items, and a table with hostile identifiers. Orders reference real users and line items use catalogue prices, so joins and sorts return coherent results.

## Actions

- [Database overview](#overview) — *Query › Sample: Join*
- [Browse a table](#browse-table) — *Tables list › products*
- [Open sample database](#open-sample) — *File › Open Sample Database*
- [Refresh data](#refresh) — *File › Refresh Data (Ctrl+R)*
- [Export results as CSV](#export-csv) — *File › Export Results as CSV… (Ctrl+E)*
- [Schema details](#schema-details) — *View › Schema Details*
- [ER diagram](#er-diagram) — *View › ER Diagram*
- [SELECT * on the selected table](#select-all) — *View › SELECT **
- [PRAGMA table_info](#pragma-info) — *View › PRAGMA info*
- [Run a custom query](#run-query) — *Query › Run Query (F5)*
- [Clear the query editor](#clear-query) — *Query › Clear (Ctrl+L)*
- [Cancel a query](#cancel-query) — *Query › Cancel (Esc)*
- [Sample join](#sample-join) — *Query › Sample: Join*
- [Tricky identifiers](#sample-tricky) — *Query › Sample: Tricky IDs*
- [Next page](#next-page) — *Navigate › Next Page*
- [Last page](#last-page) — *Navigate › Last Page*
- [Previous page](#previous-page) — *Navigate › Previous Page*
- [First page](#first-page) — *Navigate › First Page*
- [Cycle page size](#page-size) — *Navigate › Cycle Page Size*
- [Sort by a column](#sort-column) — *Click a results column header*
- [About](#about) — *Help › About SQLite Explorer*

<a id="overview"></a>

## Database overview

**Trigger:** Query › Sample: Join · **Step id:** `overview`

A sample orders-and-users join, so this shot is not the same as the first-launch users table.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/overview.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/overview.png" width="480" alt="SQLite Explorer: Database overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/overview.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/overview.png" width="480" alt="SQLite Explorer: Database overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/overview.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/overview.png" width="480" alt="SQLite Explorer: Database overview (Linux)"></a> |

<a id="browse-table"></a>

## Browse a table

**Trigger:** Tables list › products · **Step id:** `browse-table`

Picking a table shows its schema and runs SELECT * on it.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/browse-table.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/browse-table.png" width="480" alt="SQLite Explorer: Browse a table (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/browse-table.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/browse-table.png" width="480" alt="SQLite Explorer: Browse a table (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/browse-table.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/browse-table.png" width="480" alt="SQLite Explorer: Browse a table (Linux)"></a> |

<a id="open-sample"></a>

## Open sample database

**Trigger:** File › Open Sample Database · **Step id:** `open-sample`

Reloads the bundled sample database and returns to the first table.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/open-sample.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/open-sample.png" width="480" alt="SQLite Explorer: Open sample database (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/open-sample.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/open-sample.png" width="480" alt="SQLite Explorer: Open sample database (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/open-sample.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/open-sample.png" width="480" alt="SQLite Explorer: Open sample database (Linux)"></a> |

<a id="refresh"></a>

## Refresh data

**Trigger:** File › Refresh Data (Ctrl+R) · **Step id:** `refresh`

Re-reads the schema and re-runs the current query from the first page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/refresh.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/refresh.png" width="480" alt="SQLite Explorer: Refresh data (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/refresh.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/refresh.png" width="480" alt="SQLite Explorer: Refresh data (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/refresh.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/refresh.png" width="480" alt="SQLite Explorer: Refresh data (Linux)"></a> |

<a id="export-csv"></a>

## Export results as CSV

**Trigger:** File › Export Results as CSV… (Ctrl+E) · **Step id:** `export-csv`

Writes every matched row, in display order, to a CSV file and reports the path.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/export-csv.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/export-csv.png" width="480" alt="SQLite Explorer: Export results as CSV (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/export-csv.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/export-csv.png" width="480" alt="SQLite Explorer: Export results as CSV (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/export-csv.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/export-csv.png" width="480" alt="SQLite Explorer: Export results as CSV (Linux)"></a> |

<a id="schema-details"></a>

## Schema details

**Trigger:** View › Schema Details · **Step id:** `schema-details`

Column names, types, keys, and foreign keys for the selected table.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/schema-details.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/schema-details.png" width="480" alt="SQLite Explorer: Schema details (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/schema-details.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/schema-details.png" width="480" alt="SQLite Explorer: Schema details (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/schema-details.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/schema-details.png" width="480" alt="SQLite Explorer: Schema details (Linux)"></a> |

<a id="er-diagram"></a>

## ER diagram

**Trigger:** View › ER Diagram · **Step id:** `er-diagram`

The entity-relationship diagram of the whole database, with primary keys and foreign-key links.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/er-diagram.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/er-diagram.png" width="480" alt="SQLite Explorer: ER diagram (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/er-diagram.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/er-diagram.png" width="480" alt="SQLite Explorer: ER diagram (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/er-diagram.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/er-diagram.png" width="480" alt="SQLite Explorer: ER diagram (Linux)"></a> |

<a id="select-all"></a>

## SELECT * on the selected table

**Trigger:** View › SELECT * · **Step id:** `select-all`

Replaces the query with SELECT * for the selected table and runs it.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/select-all.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/select-all.png" width="480" alt="SQLite Explorer: SELECT * on the selected table (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/select-all.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/select-all.png" width="480" alt="SQLite Explorer: SELECT * on the selected table (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/select-all.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/select-all.png" width="480" alt="SQLite Explorer: SELECT * on the selected table (Linux)"></a> |

<a id="pragma-info"></a>

## PRAGMA table_info

**Trigger:** View › PRAGMA info · **Step id:** `pragma-info`

SQLite's column metadata for the selected table, as a result set.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/pragma-info.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/pragma-info.png" width="480" alt="SQLite Explorer: PRAGMA table_info (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/pragma-info.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/pragma-info.png" width="480" alt="SQLite Explorer: PRAGMA table_info (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/pragma-info.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/pragma-info.png" width="480" alt="SQLite Explorer: PRAGMA table_info (Linux)"></a> |

<a id="run-query"></a>

## Run a custom query

**Trigger:** Query › Run Query (F5) · **Step id:** `run-query`

A filtered, ordered SELECT typed into the editor and executed read-only.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/run-query.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/run-query.png" width="480" alt="SQLite Explorer: Run a custom query (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/run-query.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/run-query.png" width="480" alt="SQLite Explorer: Run a custom query (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/run-query.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/run-query.png" width="480" alt="SQLite Explorer: Run a custom query (Linux)"></a> |

<a id="clear-query"></a>

## Clear the query editor

**Trigger:** Query › Clear (Ctrl+L) · **Step id:** `clear-query`

Empties the query editor and keeps the previous results on screen.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/clear-query.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/clear-query.png" width="480" alt="SQLite Explorer: Clear the query editor (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/clear-query.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/clear-query.png" width="480" alt="SQLite Explorer: Clear the query editor (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/clear-query.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/clear-query.png" width="480" alt="SQLite Explorer: Clear the query editor (Linux)"></a> |

<a id="cancel-query"></a>

## Cancel a query

**Trigger:** Query › Cancel (Esc) · **Step id:** `cancel-query`

Signals the running query to stop; the status bar confirms the cancellation.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/cancel-query.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/cancel-query.png" width="480" alt="SQLite Explorer: Cancel a query (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/cancel-query.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/cancel-query.png" width="480" alt="SQLite Explorer: Cancel a query (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/cancel-query.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/cancel-query.png" width="480" alt="SQLite Explorer: Cancel a query (Linux)"></a> |

<a id="sample-join"></a>

## Sample join

**Trigger:** Query › Sample: Join · **Step id:** `sample-join`

Orders joined to the customers who placed them.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/sample-join.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/sample-join.png" width="480" alt="SQLite Explorer: Sample join (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/sample-join.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/sample-join.png" width="480" alt="SQLite Explorer: Sample join (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/sample-join.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/sample-join.png" width="480" alt="SQLite Explorer: Sample join (Linux)"></a> |

<a id="sample-tricky"></a>

## Tricky identifiers

**Trigger:** Query › Sample: Tricky IDs · **Step id:** `sample-tricky`

Bracketed, quoted, and back-ticked identifiers with Unicode data, quoted correctly.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/sample-tricky.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/sample-tricky.png" width="480" alt="SQLite Explorer: Tricky identifiers (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/sample-tricky.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/sample-tricky.png" width="480" alt="SQLite Explorer: Tricky identifiers (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/sample-tricky.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/sample-tricky.png" width="480" alt="SQLite Explorer: Tricky identifiers (Linux)"></a> |

<a id="next-page"></a>

## Next page

**Trigger:** Navigate › Next Page · **Step id:** `next-page`

Page two of the 79 order line items.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/next-page.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/next-page.png" width="480" alt="SQLite Explorer: Next page (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/next-page.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/next-page.png" width="480" alt="SQLite Explorer: Next page (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/next-page.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/next-page.png" width="480" alt="SQLite Explorer: Next page (Linux)"></a> |

<a id="last-page"></a>

## Last page

**Trigger:** Navigate › Last Page · **Step id:** `last-page`

Jumps to the final, partially filled page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/last-page.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/last-page.png" width="480" alt="SQLite Explorer: Last page (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/last-page.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/last-page.png" width="480" alt="SQLite Explorer: Last page (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/last-page.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/last-page.png" width="480" alt="SQLite Explorer: Last page (Linux)"></a> |

<a id="previous-page"></a>

## Previous page

**Trigger:** Navigate › Previous Page · **Step id:** `previous-page`

Steps back one page from the end.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/previous-page.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/previous-page.png" width="480" alt="SQLite Explorer: Previous page (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/previous-page.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/previous-page.png" width="480" alt="SQLite Explorer: Previous page (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/previous-page.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/previous-page.png" width="480" alt="SQLite Explorer: Previous page (Linux)"></a> |

<a id="first-page"></a>

## First page

**Trigger:** Navigate › First Page · **Step id:** `first-page`

Returns to the first page from deep in the result set.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/first-page.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/first-page.png" width="480" alt="SQLite Explorer: First page (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/first-page.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/first-page.png" width="480" alt="SQLite Explorer: First page (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/first-page.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/first-page.png" width="480" alt="SQLite Explorer: First page (Linux)"></a> |

<a id="page-size"></a>

## Cycle page size

**Trigger:** Navigate › Cycle Page Size · **Step id:** `page-size`

Switches from 10 to 25 rows per page.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/page-size.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/page-size.png" width="480" alt="SQLite Explorer: Cycle page size (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/page-size.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/page-size.png" width="480" alt="SQLite Explorer: Cycle page size (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/page-size.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/page-size.png" width="480" alt="SQLite Explorer: Cycle page size (Linux)"></a> |

<a id="sort-column"></a>

## Sort by a column

**Trigger:** Click a results column header · **Step id:** `sort-column`

Clicking the price header sorts the catalogue by price.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/sort-column.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/sort-column.png" width="480" alt="SQLite Explorer: Sort by a column (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/sort-column.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/sort-column.png" width="480" alt="SQLite Explorer: Sort by a column (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/sort-column.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/sort-column.png" width="480" alt="SQLite Explorer: Sort by a column (Linux)"></a> |

<a id="about"></a>

## About

**Trigger:** Help › About SQLite Explorer · **Step id:** `about`

Product and database summary in the status bar.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_sqlite_explorer/about.png"><img src="../screenshots/windows/showcase/gui_sqlite_explorer/about.png" width="480" alt="SQLite Explorer: About (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_sqlite_explorer/about.png"><img src="../screenshots/macos/showcase/gui_sqlite_explorer/about.png" width="480" alt="SQLite Explorer: About (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_sqlite_explorer/about.png"><img src="../screenshots/linux/showcase/gui_sqlite_explorer/about.png" width="480" alt="SQLite Explorer: About (Linux)"></a> |
