# Example Browser — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_example_browser`](../../apps/native-gui-examples/examples/gui_example_browser.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_example_browser`.

**Sample data.** Complete catalog of native GUI examples and widgets with category chips, keyword filter, screenshot gallery previews, and cargo launch commands.

## Actions

- [Example catalog overview](#overview) — *Launch*
- [Filter to App examples](#filter-apps) — *Category chips › Apps*
- [Search for calculator example](#search-example) — *Search input › calculator*
- [Inspect example details](#select-detail) — *Examples list › Row 0*
- [Copy launch command to clipboard](#copy-command) — *Action buttons › Copy command*
- [Filter to Widget demos](#filter-widgets) — *Category chips › Widgets*
- [Reset filter to All examples](#reset-filter) — *Category chips › All*

<a id="overview"></a>

## Example catalog overview

**Trigger:** Launch · **Step id:** `overview`

Initial catalog listing all native apps and demos with category chips.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="filter-apps"></a>

## Filter to App examples

**Trigger:** Category chips › Apps · **Step id:** `filter-apps`

Filters catalog display strictly to end-to-end applications.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="search-example"></a>

## Search for calculator example

**Trigger:** Search input › calculator · **Step id:** `search-example`

Filters example catalog locating the Calculator application.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="select-detail"></a>

## Inspect example details

**Trigger:** Examples list › Row 0 · **Step id:** `select-detail`

Loads the Calculator detail card with screenshot preview and description.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="copy-command"></a>

## Copy launch command to clipboard

**Trigger:** Action buttons › Copy command · **Step id:** `copy-command`

Copies cargo run command to clipboard in dry run mode.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="filter-widgets"></a>

## Filter to Widget demos

**Trigger:** Category chips › Widgets · **Step id:** `filter-widgets`

Filters catalog to individual widget reference examples.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="reset-filter"></a>

## Reset filter to All examples

**Trigger:** Category chips › All · **Step id:** `reset-filter`

Restores catalog view displaying all examples.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |
