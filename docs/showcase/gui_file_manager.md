# File Manager Action Tour — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_file_manager`](../../apps/native-gui-examples/examples/gui_file_manager.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_file_manager`.

**Sample data.** Deterministic directory with sample Documents, Photos, Source code, and Archive folders.

## Actions

- [Initial Workspace Root](#browse-root) — *Launch*
- [Navigate to Documents](#navigate-documents) — *Places › Documents*
- [Filter by Keyword](#filter-documents) — *Search input*
- [Select File Entry](#select-file) — *File Grid click*
- [Navigate to Photos](#navigate-photos) — *Places › Photos*
- [Navigate to Source](#navigate-source) — *Places › Source*
- [Navigate to Parent Folder](#navigate-up) — *Toolbar › Up*
- [Refresh Folder Contents](#refresh-folder) — *Toolbar › Refresh*

<a id="browse-root"></a>

## Initial Workspace Root

**Trigger:** Launch · **Step id:** `browse-root`

Initial file manager view of sandboxed workspace root directory.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/browse-root.png"><img src="../screenshots/windows/showcase/gui_file_manager/browse-root.png" width="480" alt="File Manager Action Tour: Initial Workspace Root (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/browse-root.png"><img src="../screenshots/macos/showcase/gui_file_manager/browse-root.png" width="480" alt="File Manager Action Tour: Initial Workspace Root (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/browse-root.png"><img src="../screenshots/linux/showcase/gui_file_manager/browse-root.png" width="480" alt="File Manager Action Tour: Initial Workspace Root (Linux)"></a> |

<a id="navigate-documents"></a>

## Navigate to Documents

**Trigger:** Places › Documents · **Step id:** `navigate-documents`

Navigate into the Documents directory containing proposals, notes, and budgets.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/navigate-documents.png"><img src="../screenshots/windows/showcase/gui_file_manager/navigate-documents.png" width="480" alt="File Manager Action Tour: Navigate to Documents (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/navigate-documents.png"><img src="../screenshots/macos/showcase/gui_file_manager/navigate-documents.png" width="480" alt="File Manager Action Tour: Navigate to Documents (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/navigate-documents.png"><img src="../screenshots/linux/showcase/gui_file_manager/navigate-documents.png" width="480" alt="File Manager Action Tour: Navigate to Documents (Linux)"></a> |

<a id="filter-documents"></a>

## Filter by Keyword

**Trigger:** Search input · **Step id:** `filter-documents`

Filter Documents directory by keyword 'Proposal' to isolate the target PDF.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/filter-documents.png"><img src="../screenshots/windows/showcase/gui_file_manager/filter-documents.png" width="480" alt="File Manager Action Tour: Filter by Keyword (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/filter-documents.png"><img src="../screenshots/macos/showcase/gui_file_manager/filter-documents.png" width="480" alt="File Manager Action Tour: Filter by Keyword (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/filter-documents.png"><img src="../screenshots/linux/showcase/gui_file_manager/filter-documents.png" width="480" alt="File Manager Action Tour: Filter by Keyword (Linux)"></a> |

<a id="select-file"></a>

## Select File Entry

**Trigger:** File Grid click · **Step id:** `select-file`

Select an entry in the file grid to view file details and metadata.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/select-file.png"><img src="../screenshots/windows/showcase/gui_file_manager/select-file.png" width="480" alt="File Manager Action Tour: Select File Entry (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/select-file.png"><img src="../screenshots/macos/showcase/gui_file_manager/select-file.png" width="480" alt="File Manager Action Tour: Select File Entry (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/select-file.png"><img src="../screenshots/linux/showcase/gui_file_manager/select-file.png" width="480" alt="File Manager Action Tour: Select File Entry (Linux)"></a> |

<a id="navigate-photos"></a>

## Navigate to Photos

**Trigger:** Places › Photos · **Step id:** `navigate-photos`

Navigate to the Photos subfolder containing PNG captures.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/navigate-photos.png"><img src="../screenshots/windows/showcase/gui_file_manager/navigate-photos.png" width="480" alt="File Manager Action Tour: Navigate to Photos (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/navigate-photos.png"><img src="../screenshots/macos/showcase/gui_file_manager/navigate-photos.png" width="480" alt="File Manager Action Tour: Navigate to Photos (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/navigate-photos.png"><img src="../screenshots/linux/showcase/gui_file_manager/navigate-photos.png" width="480" alt="File Manager Action Tour: Navigate to Photos (Linux)"></a> |

<a id="navigate-source"></a>

## Navigate to Source

**Trigger:** Places › Source · **Step id:** `navigate-source`

Navigate to the Source subfolder containing Rust and Cargo configuration files.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/navigate-source.png"><img src="../screenshots/windows/showcase/gui_file_manager/navigate-source.png" width="480" alt="File Manager Action Tour: Navigate to Source (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/navigate-source.png"><img src="../screenshots/macos/showcase/gui_file_manager/navigate-source.png" width="480" alt="File Manager Action Tour: Navigate to Source (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/navigate-source.png"><img src="../screenshots/linux/showcase/gui_file_manager/navigate-source.png" width="480" alt="File Manager Action Tour: Navigate to Source (Linux)"></a> |

<a id="navigate-up"></a>

## Navigate to Parent Folder

**Trigger:** Toolbar › Up · **Step id:** `navigate-up`

Returns from Documents to the workspace root using the Up control.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/navigate-up.png"><img src="../screenshots/windows/showcase/gui_file_manager/navigate-up.png" width="480" alt="File Manager Action Tour: Navigate to parent folder (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/navigate-up.png"><img src="../screenshots/macos/showcase/gui_file_manager/navigate-up.png" width="480" alt="File Manager Action Tour: Navigate to parent folder (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/navigate-up.png"><img src="../screenshots/linux/showcase/gui_file_manager/navigate-up.png" width="480" alt="File Manager Action Tour: Navigate to parent folder (Linux)"></a> |

<a id="refresh-folder"></a>

## Refresh Folder Contents

**Trigger:** Toolbar › Refresh · **Step id:** `refresh-folder`

Rescans the current workspace directory.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_file_manager/refresh-folder.png"><img src="../screenshots/windows/showcase/gui_file_manager/refresh-folder.png" width="480" alt="File Manager Action Tour: Refresh folder contents (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_file_manager/refresh-folder.png"><img src="../screenshots/macos/showcase/gui_file_manager/refresh-folder.png" width="480" alt="File Manager Action Tour: Refresh folder contents (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_file_manager/refresh-folder.png"><img src="../screenshots/linux/showcase/gui_file_manager/refresh-folder.png" width="480" alt="File Manager Action Tour: Refresh folder contents (Linux)"></a> |
