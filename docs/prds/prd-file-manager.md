# PRD: native-gui File Manager Example

## 1. Product Overview

### 1.1 Document Title and Version

- PRD: native-gui file manager example
- Version: 1.0
- Date: 2026-09-07

User story IDs continue the canonical scheme in [prd-core.md](prd-core.md) (`GH-001`–`GH-019`) and start at `GH-020`.

### 1.2 Product Summary

This epic delivers a flagship example application for `native-gui`: a fully functioning, cross-platform file manager that a user could adopt as a daily replacement for Thunar on Linux or Windows Explorer on Windows. It is built exclusively on the shared, backend-agnostic API, so the same example source renders as genuine GTK4 controls on Linux and genuine Win32 controls on Windows, with no webview and no custom-drawn widgets.

The application covers the complete daily file-management loop: browse, open, search, copy, move, rename, create folders, and delete to the operating system's trash, with multi-tab browsing, a places sidebar, breadcrumbs, a folder tree, multi-select, and progress feedback. Every capability is driven through the existing `WidgetKind`, `Ui::set_*`, `UiEvent`, and menu APIs, and the small number of genuine library gaps (folder-tree data, multi-select metadata, context menus, drag-and-drop) are designed doc-first in the internal `widget-expansion-roadmap` doc and delivered with Mock, GTK, and Win32 parity.

Like the notepad and calculator, the file manager ships as a paired native and headless example (`gui_file_manager` and `mock_file_manager`). All application logic lives in a backend-agnostic core model behind an `Fs` trait, so the complete workflow is unit-testable and CI-testable through the Mock backend without a display.

## 2. Goals

### 2.1 Business Goals

- Prove that `native-gui` can build a real, daily-drivable application, not just per-widget demos.
- Create a showcase application for the README, the screenshot gallery, and launch materials.
- Exercise all 26 widgets in the initial catalog (now expanded to 34 in v1.0) in one realistic app, exposing library gaps as prioritized, doc-first roadmap items.
- Attract contributors and adopters by shipping a file manager that feels native and polished on Linux and Windows.

### 2.2 User Goals

- Browse, open, and manage files and folders with the same familiarity as Thunar or Windows Explorer.
- Perform common operations (open, copy, delete, rename, new folder) in a few clicks or a single shortcut.
- Navigate fast with breadcrumbs, a places sidebar, a folder tree, tabs, and keyboard shortcuts.
- Get native look and feel on every platform: GTK4 on Linux, Win32 on Windows.
- Never lose data accidentally: destructive operations confirm first and delete through the OS trash.

### 2.3 Non-Goals

- No rewrite or fork of Thunar, Explorer, or any existing file manager internals; no shell extensions, file-system watchers, or FUSE integration in v1.
- No webview, HTML/CSS rendering, or custom-drawn widget set; native controls only.
- No macOS Cocoa backend completion as part of this epic; the example must not block Cocoa adoption later.
- No network, cloud, or remote file-system integrations.
- No privilege elevation; the application operates with the current OS user's permissions.
- No packaged binary distribution in v1; the app ships as a cargo example.

## 3. User Personas

### 3.1 Key User Types

- Linux desktop user
- Windows desktop user
- Keyboard-driven power user
- Rust developer evaluating the library
- Library maintainer and contributor

### 3.2 Basic Persona Details

- **Linux desktop user**: Runs a GTK-based desktop and wants a Thunar-style manager with native dialogs, trash, and familiar shortcuts.
- **Windows desktop user**: Expects Explorer-style navigation with a menu bar, breadcrumbs, a tree pane, and the Windows recycle bin.
- **Keyboard-driven power user**: Operates the app almost entirely with shortcuts (F2 rename, Delete to trash, F5 refresh, Ctrl+T tab, Ctrl+C/Ctrl+V copy-paste).
- **Rust developer evaluating the library**: Reads the example to learn how to compose a real app from `WidgetKind`, `Ui::set_*`, `UiEvent`, menus, and the Mock backend.
- **Library maintainer and contributor**: Uses the epic to drive doc-first library additions through the Mock-first parity gate.

### 3.3 Role-Based Access

- **End user**: Uses the app with OS user permissions; can read, create, rename, and trash files they have access to, and gets clear errors when the OS denies an operation.
- **Developer**: Uses the public backend-agnostic API and the paired examples; can swap the `Fs` implementation for tests.
- **Maintainer**: Owns any new `WidgetKind` metadata, `Ui` accessors, and `UiEvent` variants, and enforces Mock + GTK + Win32 parity for each addition.

There is no authentication model; the application inherits the operating system account's permissions, and no operation is performed under elevated privileges.

## 4. Functional Requirements

- **File browsing and navigation** (Priority: P0)
  - List the current folder in a tabular view with name, size, type, and modified time, sorted by name ascending by default with column sorting.
  - Navigate into folders by double-click or Enter; navigate up, back, and forward through a history stack.
  - Show an explicit empty-folder state and an error alert (no crash) on permission-denied or missing folders.
- **Open with the default application** (Priority: P0)
  - Launch the OS default handler for a selected file through a cross-platform opener, dispatched from the core model so the Mock backend can verify the command without launching anything.
- **File operations: new folder, rename, delete to trash** (Priority: P0)
  - Create a folder and rename entries through an in-app prompt window built from existing widgets (`Window`, `Label`, `TextInput`, `Button`).
  - Delete through the operating system's trash on all platforms, with a confirmation dialog first and a permanent-delete fallback confirmation if trash is unavailable.
- **Copy, move, and progress reporting** (Priority: P0)
  - Copy and move entries via menu items and shortcuts (Ctrl+C, Ctrl+X, Ctrl+V) using a path clipboard held in the core model.
  - Report copy progress through `ProgressBar` using chunked transfers with event-loop pumping so the UI stays responsive.
  - On name collision, offer overwrite or skip instead of silently destroying data.
- **Filter-as-you-type and recursive search** (Priority: P0 for filter, P1 for recursive search)
  - Filter the current listing as the user types.
  - Recursive search from the current folder with a results view, incremental progress, and a cancel action.
- **Places sidebar, breadcrumbs, and status bar** (Priority: P0)
  - Show Home, Documents, Downloads, Desktop, and filesystem roots as quick places resolved through a user-directories helper.
  - Render breadcrumb segments as clickable buttons plus an editable path text input.
  - Status bar shows entry count, selected count and size, and the current operation state.
- **Multi-tab browsing** (Priority: P1)
  - Open, close, and duplicate tabs through the `Tabs` widget, each tab keeping its own folder, selection, and history.
- **Hierarchical folder tree** (Priority: P1)
  - Populate the sidebar `TreeView` with a new shared `TreeItem` model and `Ui::set_tree_items` accessor, with lazy expansion and selection synchronized to the file list.
- **Multi-select and bulk operations** (Priority: P1)
  - Select multiple entries and apply copy, move, delete, and property reporting to the selection.
- **Properties and metadata** (Priority: P1)
  - A properties dialog showing name, path, type, size, and modified time for files, and item counts for folders.
- **Hidden-file toggle** (Priority: P1)
  - Show or hide hidden files with a menu toggle that persists for the session.
- **Context menus** (Priority: P2)
  - Right-click menus on the file list and tree with the same actions as the menu bar, backed by a new popup-menu library capability.
- **Drag-and-drop** (Priority: P2)
  - Move entries within the app by dragging onto folders, with best-effort OS file drag-and-drop on native backends.
- **Dual-pane mode** (Priority: P2)
  - Optional side-by-side two-pane view for copy/move workflows, switchable from the View menu.
- **Bookmarks and favorites with persistence** (Priority: P2)
  - Pin and unpin folders, persisted as JSON in the platform configuration directory and restored on launch.
- **Native file-type icons** (Priority: P2)
  - Resolve per-type icons from the platform's native icon sources for a polished, native look.
- **Headless Mock and testable core** (Priority: P0)
  - All application logic lives in a backend-agnostic core behind an `Fs` trait with real and in-memory implementations, exercised through `mock_file_manager` and functional tests.

## 5. User Experience

### 5.1 Entry Points & First-Time User Flow

- Run `cargo run --features gtk-backend --example gui_file_manager` on Linux or `cargo run --features windows-backend --example gui_file_manager` on Windows.
- Run `cargo run --example mock_file_manager` headlessly anywhere for the Mock walkthrough.
- On first launch the app opens at the user's home folder with the places sidebar and an empty selection.

### 5.2 Core Experience

- **Land in a familiar layout**: Menu bar, places sidebar, file list in a resizable split pane, breadcrumb bar, and status bar.
  - Matches Explorer and Thunar layout expectations, so users are productive immediately.
- **Navigate**: Double-click to enter a folder, click breadcrumb segments to jump up, use Back/Forward/Up and the history stack.
  - Every path is reachable in two or three interactions.
- **Operate**: Right-click or use the menu and shortcuts for open, new folder, rename, copy, cut, paste, and delete; deletions confirm and go to the trash.
  - Destructive actions are always recoverable or explicitly confirmed.
- **Get feedback**: Copy and search show progress bars; the status bar reflects the selection; errors appear as native alert dialogs.
  - The user always knows what the app is doing and whether it succeeded.

### 5.3 Advanced Features & Edge Cases

- Empty folders show a clear empty state; permission-denied and missing folders show a native error alert without crashing.
- Hidden files respect the toggle; Unicode and spaced filenames work end-to-end.
- Name collisions on copy and new-folder prompt for overwrite or skip, never silent loss.
- Very large folders render the first 10,000 entries and keep the UI responsive.
- Deleting falls back to a confirmed permanent delete when the OS trash is unavailable.
- Symlink loops are guarded during recursive operations.
- Tabs preserve independent state; closing the last tab keeps one tab open.

### 5.4 UI/UX Highlights

- Genuine native fidelity: real GTK4 and Win32 controls, menus, dialogs, and icons, with no custom-drawn decorations.
- Keyboard-first: shortcuts for open, refresh, rename, delete, copy, cut, paste, new folder, and new tab.
- Sleek defaults with zero configuration: native theme, native fonts, and a split-pane layout that adapts to the window.
- Continuous feedback: progress bars for copy and search, a live status bar, and clear empty and error states.

## 6. Narrative

A Linux user launches the file manager and lands in their home folder with a familiar sidebar, breadcrumbs, and file list. They filter as they type, jump to Downloads through the places sidebar, and copy a large folder with a progress bar that never freezes the window. They rename a file with F2, open a document with a double-click, and delete junk into the trash with a single confirmation. The same binary-quality experience runs unchanged on Windows with native Win32 controls and the recycle bin, because every behavior is expressed through the shared widget and event API. The app doubles as the library's flagship example: developers read it to learn real application composition, and the maintainers run its headless Mock twin in CI to prove the entire workflow without a display.

## 7. Success Metrics

### 7.1 User-Centric Metrics

- Open a file in two interactions or fewer from launch; navigate to any visited folder in two or fewer steps.
- Copy, delete, rename, and new-folder each complete in three interactions or fewer.
- A folder of 10,000 entries lists within one second on an SSD, with sorting and filtering remaining responsive.
- Large copies show progress updates at least once per second and keep the UI interactive.

### 7.2 Business Metrics

- The file manager becomes the README's flagship example with screenshots in the gallery and launch material.
- All P0 and P1 acceptance criteria pass on Linux GTK4 and Windows Win32 before milestone close.
- At least one external demo or article features the example.

### 7.3 Technical Metrics

- `cargo check --examples` passes with default features and with the GTK backend enabled.
- `mock_file_manager` runs headlessly and the functional tests cover at least 10 file-manager scenarios via the Mock backend and in-memory `Fs`.
- Every library addition follows the doc-first rule and ships with Mock, GTK, and Win32 parity plus paired tests.
- Core model unit-test coverage of at least 90% for filesystem and clipboard logic.
- No new runtime dependencies beyond `open`, `trash`, and `dirs` added as dev-dependencies for examples.

## 8. Technical Considerations

### 8.1 Integration Points

- `apps/native-gui-examples/examples/common/platform_backend.rs` for backend selection and the event loop, following the notepad/calculator pattern.
- Existing shared model: `WidgetKind`, `WidgetSpec`, `Ui` accessors (`set_data_grid_rows`, `set_data_list_items`, `set_selected_index`, `set_text`, `set_value`, clipboard), `UiEvent`, and `menus.rs` for the menu bar and shortcuts.
- Library additions for P1 and P2, designed doc-first in the internal `widget-expansion-roadmap` doc: a `TreeItem` model with `Ui::set_tree_items` for the folder tree; `selected_indices` metadata with a multi-selection event for bulk operations; a popup/context-menu capability; drag-and-drop events.
- Backends: implementations live in `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, and `crates/native-gui-cocoa/src/lib.rs`.
- Tests follow `crates/native-gui/tests/functional_flow.rs` conventions, and the example pair follows the `gui_*` / `mock_*` naming convention.

### 8.2 Data Storage & Privacy

- The application reads the local file system only and performs no telemetry, no network calls, and no logging of file contents.
- Deletions go through the OS trash via a cross-platform trash crate so they remain recoverable.
- Only paths are held in memory and on the clipboard; file contents are never buffered whole during copy.
- Bookmarks and window state (P2) persist as JSON in the platform configuration directory via a user-directories helper.

### 8.3 Scalability & Performance

- Folder listings cap at 10,000 entries with incremental population; sorting and filtering run in the core model without blocking native calls.
- Copy and recursive search operate in chunks with progress updates and event-loop pumping between chunks.
- File handles are opened per chunk and closed immediately; directory traversal uses iterators instead of collecting the whole tree into memory.

### 8.4 Potential Challenges

- Parity drift for the new tree, multi-select, and popup-menu APIs across Mock, GTK4, and Win32; mitigated by the doc-first parity gate and functional tests.
- GTK4 and Win32 differ in list-view columns, icons, and selection models; differences must be contained inside backends.
- Windows long-path and symlink edge cases require careful path normalization in the core model.
- Keeping the event loop pumping during long copies requires the chunked-operation design from day one.
- The example must remain backend-agnostic so the Mock twin and Cocoa adoption stay possible.

## 9. Milestones & Sequencing

### 9.1 Project Estimate

- Large: about 8 weeks for the full epic scope across all three milestones.

### 9.2 Team Size & Composition

- One Rust engineer plus a part-time reviewer, with the maintainer approving library API additions.

### 9.3 Suggested Phases

- **Phase 1**: Browsing core and headless foundation, about 3 weeks.
  - Key deliverables: `gui_file_manager` v0.1 on GTK4 and Win32 with navigation, places, breadcrumbs, open, new folder, rename, trash delete, copy/move, filter, status bar, and shortcuts; the backend-agnostic core model with an `Fs` trait and in-memory implementation; `mock_file_manager`; functional tests.
- **Phase 2**: Daily-driver capabilities, about 3 weeks.
  - Key deliverables: multi-tab browsing, folder tree via `set_tree_items`, multi-select and bulk operations, recursive search, properties dialog, hidden-file toggle, and copy progress polish, each with doc-first library additions at Mock + GTK + Win32 parity.
- **Phase 3**: Replacement polish, about 2 weeks.
  - Key deliverables: context menus, drag-and-drop, dual-pane mode, bookmarks persistence, native file-type icons, screenshot gallery refresh, and README and launch material updates.

## 10. User Stories

### 10.1. Browse Folders and Navigate

- **ID**: GH-020
- **Description**: As a desktop user, I want to see the contents of any folder with name, size, type, and modified time, and navigate with double-click, Enter, breadcrumbs, and history, so I can find my files quickly.
- **Acceptance criteria**:
  - Launching the app opens the user's home folder in the file list.
  - Entries render with name, size, type, and modified time and sort by name ascending by default; clicking a column header toggles sorting.
  - Double-clicking a folder or pressing Enter enters it; Up, Back, and Forward move through the history stack.
  - Empty folders show a clear empty state, and inaccessible folders show an error alert without crashing.
  - The same behavior is verifiable headlessly through `mock_file_manager`.

### 10.2. Open Files with the Default Application

- **ID**: GH-021
- **Description**: As a desktop user, I want to open a file with the operating system's default application, so I can work with documents immediately.
- **Acceptance criteria**:
  - Double-clicking a file or choosing Open launches the OS default handler on Linux and Windows.
  - The open command is dispatched from the core model, so the Mock backend verifies the correct command without launching anything.
  - Opening a folder enters it rather than launching an external handler.

### 10.3. Create, Rename, and Delete to Trash

- **ID**: GH-022
- **Description**: As a desktop user, I want to create folders, rename entries, and delete to the operating system's trash, so I can organize my files without losing data.
- **Acceptance criteria**:
  - New Folder prompts for a name through an in-app dialog and creates the folder in the current location.
  - Rename (F2) prompts with the current name pre-filled and updates the entry.
  - Delete shows a confirmation and moves the entry to the OS trash on Linux and Windows.
  - If the trash is unavailable, a separate confirmation for permanent deletion appears before anything is removed.
  - Failed operations surface a native error alert and leave the file system unchanged.

### 10.4. Copy and Move Files with Progress

- **ID**: GH-023
- **Description**: As a desktop user, I want to copy and move files with visible progress, so large transfers stay informative and safe.
- **Acceptance criteria**:
  - Copy and Cut store the selected paths in the core clipboard, and Paste copies or moves them into the current folder.
  - A `ProgressBar` reflects transfer progress and the UI stays responsive during large copies.
  - Name collisions prompt for overwrite or skip and never silently destroy data.
  - Cancelling mid-operation leaves no partial target files behind.
  - The full copy, move, and collision flow is testable headlessly with the in-memory `Fs`.

### 10.5. Filter and Search Files

- **ID**: GH-024
- **Description**: As a desktop user, I want to filter as I type and run a recursive search from the current folder, so I can find files fast.
- **Acceptance criteria**:
  - Typing in the filter box immediately narrows the current listing by name.
  - A search action performs a recursive search with a results view, incremental progress, and a cancel action.
  - Search respects hidden-file visibility and does not block the UI.
  - The search pipeline is implemented in the core model and covered by headless tests.

### 10.6. Use Places, Breadcrumbs, and the Status Bar

- **ID**: GH-025
- **Description**: As a desktop user, I want a places sidebar, breadcrumb navigation, and a status bar, so navigation matches the Explorer and Thunar experience.
- **Acceptance criteria**:
  - Home, Documents, Downloads, Desktop, and filesystem roots appear as quick places and navigate on click.
  - Breadcrumb segments are clickable buttons, and an editable path text input navigates on Enter.
  - The status bar shows the entry count, the selection size, and the current operation state.

### 10.7. Browse with Multiple Tabs

- **ID**: GH-026
- **Description**: As a power user, I want multiple tabs with independent folders and history, so I can work across locations.
- **Acceptance criteria**:
  - Ctrl+T opens a new tab at the home folder; tabs close via a close control or Ctrl+W, with at least one tab always remaining.
  - Each tab keeps its own folder, selection, and history.
  - Duplicating a tab opens the same folder in a new tab.
  - Tab state is part of the core model and verifiable in the Mock twin.

### 10.8. Browse a Hierarchical Folder Tree

- **ID**: GH-027
- **Description**: As a desktop user, I want a hierarchical folder tree in the sidebar, so I can jump across the file system quickly.
- **Acceptance criteria**:
  - The sidebar `TreeView` populates from a new shared `TreeItem` model through `Ui::set_tree_items`, delivered doc-first in the roadmap.
  - Folders expand lazily on demand; selecting a tree node updates the file list.
  - The current folder's tree node is highlighted and expands to follow navigation.
  - `set_tree_items` works on Mock, GTK4, and Win32, and its behavior is covered by functional tests.

### 10.9. Select Multiple Entries for Bulk Operations

- **ID**: GH-028
- **Description**: As a power user, I want to select multiple entries and run operations on the selection, so I can manage files in bulk.
- **Acceptance criteria**:
  - The list supports multi-select, and the selection is represented in shared widget metadata.
  - Copy, move, delete, and property reporting apply to the full selection.
  - The status bar shows the combined count and size of the selection.
  - The multi-select metadata and event are implemented at Mock, GTK, and Win32 parity with functional tests.

### 10.10. Inspect Properties and Metadata

- **ID**: GH-029
- **Description**: As a desktop user, I want a properties dialog, so I can inspect names, paths, types, sizes, and dates.
- **Acceptance criteria**:
  - A properties dialog shows name, full path, type, size, and modified time for a file.
  - For folders it additionally shows the contained item count.
  - The dialog is built from existing widgets and is driven entirely by core model data.

### 10.11. Use Context Menus

- **ID**: GH-030
- **Description**: As a desktop user, I want right-click context menus with the same actions as the menu bar, so I can operate on the thing I clicked.
- **Acceptance criteria**:
  - Right-clicking an entry or an empty area opens a native popup menu with open, new folder, rename, copy, cut, paste, delete, and properties.
  - The popup-menu capability is a documented library addition implemented at Mock, GTK, and Win32 parity.
  - Menu actions behave identically to their menu-bar and shortcut equivalents.

### 10.12. Use Drag-and-Drop

- **ID**: GH-031
- **Description**: As a desktop user, I want to move entries by dragging them onto folders, so organizing files feels direct.
- **Acceptance criteria**:
  - Dragging entries onto a folder within the app moves them and refreshes both locations.
  - Native OS file drag-and-drop works on GTK4 and Win32 on a best-effort basis and never blocks the app.
  - Invalid drop targets show no action rather than failing.

### 10.13. Operate the App by Keyboard Alone

- **ID**: GH-032
- **Description**: As a keyboard-driven user, I want full keyboard operation with shortcuts and visible focus, so I can work without a mouse.
- **Acceptance criteria**:
  - Shortcuts exist for open, refresh (F5), rename (F2), delete, copy, cut, paste, new folder, and new tab.
  - Arrow keys and Enter navigate the file list, and focus is visible throughout.
  - Every interactive element exposes an assistive label for screen readers.
  - The same shortcuts work on Linux and Windows through the shared menu shortcut parser.

### 10.14. Verify Everything Headlessly and Protect User Data

- **ID**: GH-033
- **Description**: As a maintainer, I want the file manager's complete workflow testable headlessly, and as a user I want destructive operations confirmed, so correctness is proven and data is never lost accidentally.
- **Acceptance criteria**:
  - The core model is backend-agnostic behind an `Fs` trait with real and in-memory implementations.
  - `mock_file_manager` runs without a display and exercises navigation, create, rename, delete, copy, move, and collisions.
  - Functional tests cover at least 10 scenarios using the Mock backend and the in-memory `Fs`.
  - Every destructive operation requires an explicit confirmation, and deletes go through the OS trash.

### 10.15. Stay Native and Cross-Platform

- **ID**: GH-034
- **Description**: As a cross-platform user, I want the same file manager to look and feel native on Linux and Windows, so it can replace Thunar or Explorer.
- **Acceptance criteria**:
  - The identical example source runs on GTK4 (Linux) and Win32 (Windows) with no platform-specific code outside `apps/native-gui-examples/examples/common` and the library backends.
  - All features work at Mock, GTK, and Win32 parity; Cocoa remains deferred without blocking it.
  - `cargo check --examples` passes with default features and with the GTK backend enabled.
  - The README widget and example tables and the screenshot gallery include the file manager.
