# Photo Gallery Action Tour — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_photo_gallery`](../../apps/native-gui-examples/examples/gui_photo_gallery.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_photo_gallery`.

**Sample data.** Deterministic collection of 6 landscape and nature photos with metadata and ratings.

## Actions

- [Browse Photo Gallery](#browse-gallery) — *Startup*
- [Search by Name](#search-photos) — *Search input*
- [Filter Favorites](#filter-favorites) — *Filter combo › Favorites*
- [Sort by Rating](#sort-by-rating) — *Sort combo › Rating*
- [Select Photo for Inspection](#select-photo) — *Grid tile select*
- [Start Slideshow](#slideshow-mode) — *Slideshow button*
- [Toggle photo favorite](#toggle-favorite) — *Favorite button*

<a id="browse-gallery"></a>

## Browse Photo Gallery

**Trigger:** Startup · **Step id:** `browse-gallery`

Initial grid view of scanned photo library with thumbnail previews and ratings.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="search-photos"></a>

## Search by Name

**Trigger:** Search input · **Step id:** `search-photos`

Type search query 'alps' to filter the collection to matching alpine shots.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="filter-favorites"></a>

## Filter Favorites

**Trigger:** Filter combo › Favorites · **Step id:** `filter-favorites`

Filter photo grid to show only favorited items.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="sort-by-rating"></a>

## Sort by Rating

**Trigger:** Sort combo › Rating · **Step id:** `sort-by-rating`

Sort photos in descending order of 5-star user rating.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="select-photo"></a>

## Select Photo for Inspection

**Trigger:** Grid tile select · **Step id:** `select-photo`

Select the first photo tile to display image metadata in the inspector pane.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="slideshow-mode"></a>

## Start Slideshow

**Trigger:** Slideshow button · **Step id:** `slideshow-mode`

Enter full-window presentation slideshow mode with timed interval transitions.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |

<a id="toggle-favorite"></a>

## Toggle photo favorite

**Trigger:** Favorite button · **Step id:** `toggle-favorite`

Marks the selected photo as a favorite in the gallery.

| Windows | macOS | Linux |
|---|---|---|
| *Pending capture (Win32)* | *Pending capture (Cocoa)* | *Pending capture (GTK4)* |
