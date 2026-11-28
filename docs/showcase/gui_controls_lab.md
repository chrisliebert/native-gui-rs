# Controls Lab — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_controls_lab`](../../apps/native-gui-examples/examples/gui_controls_lab.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_controls_lab`.

**Sample data.** Complete 31-control catalog covering Text, Input, Choice, Data, Layout, Feedback, and Drawing portable native widgets with runtime inspection.

## Actions

- [Controls catalog overview](#overview) — *Launch*
- [Filter by Input category](#filter-category) — *Category list › Input*
- [Select control for live inspection](#select-control) — *Controls list › Slider*
- [Search catalog by keyword](#search-catalog) — *Search input › Button*
- [Inspect and update control text](#inspect-text) — *Inspector › Text input*
- [Disable preview control](#toggle-disabled) — *Inspector › Enabled checkbox*
- [Reset inspector properties](#reset-preview) — *Inspector › Reset*

<a id="overview"></a>

## Controls catalog overview

**Trigger:** Launch · **Step id:** `overview`

Initial catalog listing all 31 portable widgets with category filters.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_controls_lab/overview.png"><img src="../screenshots/windows/showcase/gui_controls_lab/overview.png" width="480" alt="Controls Lab: Controls catalog overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_controls_lab/overview.png"><img src="../screenshots/macos/showcase/gui_controls_lab/overview.png" width="480" alt="Controls Lab: Controls catalog overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_controls_lab/overview.png"><img src="../screenshots/linux/showcase/gui_controls_lab/overview.png" width="480" alt="Controls Lab: Controls catalog overview (Linux)"></a> |

<a id="filter-category"></a>

## Filter by Input category

**Trigger:** Category list › Input · **Step id:** `filter-category`

Filters catalog to show Input controls (TextInput, Slider, DatePicker...).

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_controls_lab/filter-category.png"><img src="../screenshots/windows/showcase/gui_controls_lab/filter-category.png" width="480" alt="Controls Lab: Filter by Input category (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_controls_lab/filter-category.png"><img src="../screenshots/macos/showcase/gui_controls_lab/filter-category.png" width="480" alt="Controls Lab: Filter by Input category (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_controls_lab/filter-category.png"><img src="../screenshots/linux/showcase/gui_controls_lab/filter-category.png" width="480" alt="Controls Lab: Filter by Input category (Linux)"></a> |

<a id="select-control"></a>

## Select control for live inspection

**Trigger:** Controls list › Slider · **Step id:** `select-control`

Selects Slider displaying its description and inspector properties.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_controls_lab/select-control.png"><img src="../screenshots/windows/showcase/gui_controls_lab/select-control.png" width="480" alt="Controls Lab: Select control for live inspection (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_controls_lab/select-control.png"><img src="../screenshots/macos/showcase/gui_controls_lab/select-control.png" width="480" alt="Controls Lab: Select control for live inspection (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_controls_lab/select-control.png"><img src="../screenshots/linux/showcase/gui_controls_lab/select-control.png" width="480" alt="Controls Lab: Select control for live inspection (Linux)"></a> |

<a id="search-catalog"></a>

## Search catalog by keyword

**Trigger:** Search input › Button · **Step id:** `search-catalog`

Filters catalog to controls matching the query 'Button'.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_controls_lab/search-catalog.png"><img src="../screenshots/windows/showcase/gui_controls_lab/search-catalog.png" width="480" alt="Controls Lab: Search catalog by keyword (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_controls_lab/search-catalog.png"><img src="../screenshots/macos/showcase/gui_controls_lab/search-catalog.png" width="480" alt="Controls Lab: Search catalog by keyword (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_controls_lab/search-catalog.png"><img src="../screenshots/linux/showcase/gui_controls_lab/search-catalog.png" width="480" alt="Controls Lab: Search catalog by keyword (Linux)"></a> |

<a id="inspect-text"></a>

## Inspect and update control text

**Trigger:** Inspector › Text input · **Step id:** `inspect-text`

Updates preview control text and logs the property change.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_controls_lab/inspect-text.png"><img src="../screenshots/windows/showcase/gui_controls_lab/inspect-text.png" width="480" alt="Controls Lab: Inspect and update control text (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_controls_lab/inspect-text.png"><img src="../screenshots/macos/showcase/gui_controls_lab/inspect-text.png" width="480" alt="Controls Lab: Inspect and update control text (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_controls_lab/inspect-text.png"><img src="../screenshots/linux/showcase/gui_controls_lab/inspect-text.png" width="480" alt="Controls Lab: Inspect and update control text (Linux)"></a> |

<a id="toggle-disabled"></a>

## Disable preview control

**Trigger:** Inspector › Enabled checkbox · **Step id:** `toggle-disabled`

Toggles enabled state verifying disabled visual appearance.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_controls_lab/toggle-disabled.png"><img src="../screenshots/windows/showcase/gui_controls_lab/toggle-disabled.png" width="480" alt="Controls Lab: Disable preview control (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_controls_lab/toggle-disabled.png"><img src="../screenshots/macos/showcase/gui_controls_lab/toggle-disabled.png" width="480" alt="Controls Lab: Disable preview control (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_controls_lab/toggle-disabled.png"><img src="../screenshots/linux/showcase/gui_controls_lab/toggle-disabled.png" width="480" alt="Controls Lab: Disable preview control (Linux)"></a> |

<a id="reset-preview"></a>

## Reset inspector properties

**Trigger:** Inspector › Reset · **Step id:** `reset-preview`

Resets control preview state back to defaults.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_controls_lab/reset-preview.png"><img src="../screenshots/windows/showcase/gui_controls_lab/reset-preview.png" width="480" alt="Controls Lab: Reset inspector properties (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_controls_lab/reset-preview.png"><img src="../screenshots/macos/showcase/gui_controls_lab/reset-preview.png" width="480" alt="Controls Lab: Reset inspector properties (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_controls_lab/reset-preview.png"><img src="../screenshots/linux/showcase/gui_controls_lab/reset-preview.png" width="480" alt="Controls Lab: Reset inspector properties (Linux)"></a> |
