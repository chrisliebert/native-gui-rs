# Cross-Platform Drag-and-Drop Recipe

> Normative specification: [CAP-009 Drag-and-Drop Completion Contract](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-009-drag-mime-preview-contract.md), [Widget Reference](../reference/widget-reference.md)  
> API Reference: [`Ui::set_file_drop_target`](../../crates/native-gui-core/src/ui.rs), [`Ui::set_row_drag`](../../crates/native-gui-core/src/ui.rs), [`UiEvent::FilesDropped`](../../crates/native-gui-core/src/events.rs) (file drop target event, often referred to as `FileDropped`), [`UiEvent::DragStarted`](../../crates/native-gui-core/src/events.rs), [`UiEvent::Dropped`](../../crates/native-gui-core/src/events.rs)  
> Tracking Item: `B-626`

Desktop graphical environments rely heavily on intuitive direct-manipulation gestures. Drag-and-drop (DnD) allows users to seamlessly transfer data between separate applications—such as dragging images from an OS file manager into a workspace—or manipulate hierarchies and orders within a single window, such as reordering task lists or organizing files into folder categories.

In `native-gui`, drag-and-drop is modeled through a lightweight, platform-agnostic, and deterministic event-driven API. Rather than forcing developers into fragile, platform-specific OLE COM objects or low-level X11/Wayland protocols, `native-gui` exposes two clean high-level capabilities:

1. **External File Drop Targets** (`Ui::set_file_drop_target`, `FileDropped` / `FilesDropped`): Enables a window, panel, or collection widget to accept files and directories dragged directly from the host operating system's shell (Windows File Explorer, macOS Finder, GNOME Files/Nautilus, KDE Dolphin).
2. **Collection Row Drag-and-Drop** (`Ui::set_row_drag`, `DragStarted`, `Dropped`): Enables reordering or cross-widget transfer of data rows in structured collection widgets (`ListView`, `DataList`, `DataGrid`, `TreeView`).

This recipe provides a complete end-to-end guide to implementing, customizing, visually styling, and testing cross-platform drag-and-drop workflows in `native-gui`.

---

## 1. Architectural Overview & Platform Contracts

### Event Flow Architecture

The drag-and-drop lifecycle transitions from native operating system gesture recognition through the `native-gui` backend bridge into the unified application event loop:

```
[OS Window Manager]
  │  (User drags file from Explorer/Finder or presses & moves row)
  ▼
[Native OS Event Loop]
  ├─ Win32: WM_DROPFILES / WM_LBUTTONDOWN + SM_CXDRAG threshold
  ├─ GTK4:  GtkDropTarget / GtkDragSource controllers
  └─ Cocoa: NSDraggingDestination / NSDraggingSource protocols
  │
  ▼
[Native GUI Platform Backend Bridge]
  │  (Normalizes paths, validates target widget, hit-tests insertion indices)
  ▼
[Application Event Loop: UiEvent]
  ├─ UiEvent::FilesDropped { widget_id, paths }
  ├─ UiEvent::DragStarted  { widget_id, indices }
  └─ UiEvent::Dropped      { widget_id, target_index, source_indices }
  │
  ▼
[Application State Mutation & UI Refresh]
```

### Native Platform Implementation Matrix

| Platform | External File Drops | Row Drag Sources | Row Drop Targets | Threshold & Activation Guarantee |
|---|---|---|---|---|
| **Windows (Win32)** | `DragAcceptFiles(hwnd, TRUE)` + `WM_DROPFILES` + `DragQueryFileW` | Subclass `WM_LBUTTONDOWN` + `SM_CXDRAG`/`SM_CYDRAG` movement threshold | Subclassed `WM_LBUTTONUP` / `WM_BRIDGED_DROP` with `LB_ITEMFROMPOINT` hit testing | Double-clicks (`WM_LBUTTONDBLCLK`) fire `UiEvent::Activated` without triggering drag |
| **Linux (GTK4)** | `gtk::DropTarget::new(G_TYPE_STRING)` parsing `text/uri-list` | `gtk::DragSource` controller with `gdk::ContentProvider` | `gtk::DropTarget` with row index deserialization | Pointer drag gesture respects GDK drag threshold distance |
| **macOS (Cocoa)** | `NSView registerForDraggedTypes:` with `NSPasteboardTypeFileURL` | `NSTableViewDataSource` / `NSOutlineViewDataSource` dragging session | `tableView:validateDrop:` & `acceptDrop:` returning `NSDragOperationMove` | AppKit system-wide dragging sensitivity |
| **Headless (Mock)** | `MockBackend::push_event(FilesDropped)` | `MockBackend::push_event(DragStarted)` | `MockBackend::push_event(Dropped)` | Deterministic, non-visual assertion in automated test suites |

---

## 2. External File Drop Targets

Productivity tools, media editors, and document managers frequently need to accept files dropped from the OS desktop or file explorer.

### Enabling File Drop Targets

Any widget with an underlying window or native control handle (such as `WidgetKind::Window`, `WidgetKind::Container`, or collection controls) can be designated as a file drop target.

#### Imperative Registration

```rust
use native_gui::{GuiResult, Ui, WidgetId};

fn setup_drop_zone<B: native_gui::backend::Backend>(ui: &mut Ui<B>, drop_panel: WidgetId) -> GuiResult<()> {
    // Enable shell file drop recognition on this widget
    ui.set_file_drop_target(drop_panel, true)?;
    Ok(())
}
```

#### Declarative Specification

```rust
use native_gui::widgets::{WidgetKind, WidgetSpec};

// Mark widget as accepting external file drops during spec authoring
let spec = WidgetSpec::new(WidgetKind::Container)
    .with_file_drop_target(true);
```

### Handling `UiEvent::FilesDropped`

> **Note on Event Naming (`FileDropped` vs `FilesDropped`)**: While sometimes casually referenced as `FileDropped` in documentation or specifications, the canonical enum variant in `native_gui::events::UiEvent` is `UiEvent::FilesDropped { widget_id, paths }`. The plural reflects the desktop reality that operating system shells (e.g. Explorer, Finder, Nautilus) commonly deliver multi-file drag selections in a single batch drop operation.

When a user drops one or more files onto an active drop target, the backend gathers the paths, translates native string encodings (such as Win32 UTF-16 wchar buffers or Unix UTF-8 byte streams), strips URI prefixes (such as `file://`), and emits `UiEvent::FilesDropped`:

```rust
use native_gui::events::UiEvent;
use std::path::Path;

fn handle_file_drop(event: &UiEvent) {
    if let UiEvent::FilesDropped { widget_id, paths } = event {
        println!("Received {} dropped file(s) on widget {:?}", paths.len(), widget_id);
        
        for raw_path in paths {
            let path = Path::new(raw_path);
            
            // 1. Validate file existence
            if !path.exists() {
                eprintln!("Warning: Dropped path does not exist: {}", raw_path);
                continue;
            }
            
            // 2. Distinguish directories from files
            if path.is_dir() {
                println!("Importing directory: {}", path.display());
            } else if path.is_file() {
                let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
                println!("Importing file: {} (type: {})", path.display(), extension);
            }
        }
    }
}
```

### Path Sanitization & Security Considerations

External drag-and-drop input originates from outside the application boundary. Apply the following security precautions:

1. **Path Canonicalization**: Resolve symbolic links and relative path segments (`..`) using `std::fs::canonicalize` to prevent directory traversal exploits.
2. **Access Permission Validation**: Always catch file I/O errors gracefully. The user may drop files from read-only media, elevated protected folders, or network shares with restricted permissions.
3. **MIME/Extension Verification**: Do not rely solely on the file extension. Verify header magic bytes (e.g. for image or archive loaders) before parsing untrusted file contents.

---

## 3. Collection Row Drag-and-Drop

In addition to external file drops, desktop applications require rich reordering and moving of data items across collection views.

### Supported Collection Widgets

Row drag-and-drop is supported by widgets that implement `WidgetProperty::RowDrag`:

- `WidgetKind::ListView` (single or multi-column lists)
- `WidgetKind::DataList` (virtualized single-column item lists)
- `WidgetKind::DataGrid` (2D multi-column data tables)
- `WidgetKind::TreeView` (hierarchical node trees)

Attempting to call `Ui::set_row_drag` on an incompatible widget (such as `WidgetKind::Button` or `WidgetKind::TextInput`) returns `Err(GuiError::UnsupportedWidget("set_row_drag"))`.

### Configuring Row Drag Source and Drop Target

The method `Ui::set_row_drag` takes two boolean flags:

```rust
ui.set_row_drag(widget_id, source: bool, target: bool)?;
```

- `source: true`: Rows within this widget can be picked up and dragged out.
- `target: true`: Rows can be dropped onto this widget to insert or reorder items.

```rust
// File list: can drag rows out AND drop rows into itself to reorder
ui.set_row_drag(file_list_id, true, true)?;

// Category tree: rows cannot be dragged out, but accept dropped files from the list
ui.set_row_drag(category_tree_id, false, true)?;
```

Alternatively, configure the metadata declaratively using builder methods on `WidgetSpec`:

```rust
let list_spec = WidgetSpec::new(WidgetKind::ListView)
    .with_row_drag_source(true)
    .with_row_drop_target(true);
```

### The Drag Activation Threshold & Double-Click Preservation

A common flaw in desktop GUI libraries is confusing a mouse click with a drag gesture. In `native-gui`, backends enforce system-level drag hysteresis (FS-311 / B-485):

- A mouse button press records the anchor coordinate.
- The drag session (`UiEvent::DragStarted`) is **only** armed once the cursor moves beyond the OS drag threshold:
  - On Windows: `GetSystemMetrics(SM_CXDRAG)` (typically 4 pixels).
  - On GTK4: GtkGestureDrag threshold.
  - On macOS: AppKit default drag initiation distance.
- If the user releases the button without exceeding this threshold, the event cycle dispatches `UiEvent::Clicked` or `UiEvent::Activated` (e.g. on a double-click), ensuring item opening actions are never swallowed by drag detection.

### The Row Drag-and-Drop Event Cycle

```rust
match event {
    // 1. Drag initiated: indicates which row indices are being dragged
    UiEvent::DragStarted { widget_id, indices } => {
        println!("Drag started from widget {:?} with rows {:?}", widget_id, indices);
        // The application can update a status message or prepare auxiliary drag state
    }

    // 2. Drop completed: target receiving the drop and insertion index
    UiEvent::Dropped { widget_id, target_index, source_indices } => {
        println!(
            "Dropped rows {:?} onto widget {:?} at slot {}",
            source_indices, widget_id, target_index
        );
        // Execute the reorder or transfer operation
    }

    _ => {}
}
```

### Robust Collection Reordering Algorithm

When reordering multiple items in a collection, directly removing and inserting items one by one causes index shifting errors. Use an index-safe partition or two-pass reconstruction:

```rust
/// Reorders items in `collection` by moving `source_indices` to `target_index`.
pub fn reorder_items<T: Clone>(
    items: &mut Vec<T>,
    source_indices: &[usize],
    target_index: usize,
) {
    if source_indices.is_empty() || target_index > items.len() {
        return;
    }

    // Sort source indices to remove in descending order safely
    let mut sorted_sources = source_indices.to_vec();
    sorted_sources.sort_unstable();
    sorted_sources.dedup();

    // Extract moved items
    let mut moved = Vec::with_capacity(sorted_sources.len());
    for &idx in &sorted_sources {
        if idx < items.len() {
            moved.push(items[idx].clone());
        }
    }

    // Count how many source items were before the target index to adjust insertion point
    let items_before_target = sorted_sources.iter().filter(|&&idx| idx < target_index).count();
    let adjusted_target = target_index.saturating_sub(items_before_target);

    // Remove source items from highest to lowest index
    for &idx in sorted_sources.iter().rev() {
        if idx < items.len() {
            items.remove(idx);
        }
    }

    // Insert extracted items at the adjusted target location
    let insert_pos = adjusted_target.min(items.len());
    for (offset, item) in moved.into_iter().enumerate() {
        items.insert(insert_pos + offset, item);
    }
}
```

---

## 4. Custom MIME Types & Uniform Type Identifiers (UTIs)

When dragging data between separate applications or specialized controls, operating systems identify clipboard and drag formats through standard data exchange identifiers.

### Platform Format Standards

```
┌─────────────────┬───────────────────────────────┬──────────────────────────────┐
│ Platform        │ Data Format System            │ Standard File / Text Type    │
├─────────────────┼───────────────────────────────┼──────────────────────────────┤
│ Linux (GTK4)    │ MIME Types                    │ text/uri-list, text/plain    │
│ macOS (Cocoa)   │ Uniform Type Identifier (UTI) │ public.file-url, public.utf8 │
│ Windows (Win32) │ Registered Clipboard Formats  │ CF_HDROP, CF_UNICODETEXT     │
└─────────────────┴───────────────────────────────┴──────────────────────────────┘
```

### Custom Application Identifiers

For internal cross-control drags (such as table rows), `native-gui` and its backends use standardized namespace conventions:

- **Linux / GTK4 MIME Type**: `application/x-native-gui-row`
  - Carries serialized row indices (e.g. `0,2,3` encoded as UTF-8 text).
- **macOS / Cocoa UTI**: `rs.native-gui.table-row`
  - Registered with `NSPasteboard` to prevent collision with other applications while allowing clean inter-table transfers.
- **Windows Clipboard Format**: `RegisterClipboardFormatW("NATIVE_GUI_ROW_PAYLOAD")`
  - Ensures private memory payloads are only interpreted by compatible `native-gui` windows.

### Serializing Custom Domain Payloads

If your application transfers domain-specific records (such as JSON models or binary tokens), adopt standard string serialization over plain-text payloads:

```rust
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone)]
pub struct CustomItemTransfer {
    pub item_id: u64,
    pub title: String,
    pub tags: Vec<String>,
}

impl CustomItemTransfer {
    pub fn to_payload(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_payload(raw: &str) -> Option<Self> {
        serde_json::from_str(raw).ok()
    }
}
```

---

## 5. Visual Drop Affordances & User Feedback

Clear visual feedback during drag-and-drop operations prevents user errors and ambiguity.

### Three Pillars of Drag Feedback

1. **Hover Highlights on Drop Targets**:
   - When a drag hovers over a valid drop container, the control highlights its background or border.
   - For custom containers, this is achieved by applying a container theme or border color update upon `UiEvent::PointerMove` while a drag is active.

2. **Insertion Indicators**:
   - When hovering over a `ListView` or `DataGrid`, native controls automatically render a horizontal insertion bar between items indicating whether the dropped row will be placed above or below the hovered row.

3. **OS Cursor Feedback Badges**:
   - **Copy Cursor** (`+` badge): Indicates the dragged item will be duplicated into the target.
   - **Move Cursor** (arrow or standard cursor): Indicates the item will be relocated.
   - **Forbidden / Not Allowed Cursor** (`⊘` badge): Indicates the current hover target does not accept the payload.

### Reactive Status Bar Updates

Keep users informed of drag status via a persistent status label:

```rust
fn update_drag_status<B: native_gui::backend::Backend>(
    ui: &mut Ui<B>,
    status_label: WidgetId,
    event: &UiEvent,
) -> native_gui::GuiResult<()> {
    match event {
        UiEvent::DragStarted { indices, .. } => {
            ui.set_text(status_label, &format!("Dragging {} item(s)...", indices.len()))?;
        }
        UiEvent::Dropped { target_index, source_indices, .. } => {
            ui.set_text(
                status_label,
                &format!("Moved {} item(s) to position {}", source_indices.len(), target_index),
            )?;
        }
        UiEvent::FilesDropped { paths, .. } => {
            ui.set_text(status_label, &format!("Imported {} external file(s)", paths.len()))?;
        }
        _ => {}
    }
    Ok(())
}
```

---

## 6. Complete Runnable File Organizer Example

The following complete, standalone example demonstrates a full desktop file organizer application. It features:

- A top **Drop Zone banner** accepting external files dropped from the operating system shell.
- A left **Categories list** acting as a drop target to categorize files.
- A right **File List** supporting multi-selection, file drop importing, and row reordering.
- A bottom **Status Bar** displaying live feedback.

```rust
//! Complete Runnable File Organizer Example
//! Demonstrates:
//! 1. External file drop targets (`Ui::set_file_drop_target`, `UiEvent::FilesDropped`)
//! 2. Collection row drag-and-drop (`Ui::set_row_drag`, `UiEvent::DragStarted`, `UiEvent::Dropped`)
//! 3. Cross-widget categorization and intra-list reordering

use std::path::{Path, PathBuf};

use native_gui::app::{self, App, AppFlow};
use native_gui::error::GuiResult;
use native_gui::events::UiEvent;
use native_gui::ui::Ui;
use native_gui::widgets::{ContainerDirection, WidgetId, WidgetKind};

#[derive(Debug, Clone)]
pub struct ManagedFile {
    pub name: String,
    pub path: PathBuf,
    pub category: String,
}

pub struct FileOrganizerApp {
    // Widgets
    window_id: WidgetId,
    banner_id: WidgetId,
    categories_list_id: WidgetId,
    file_list_id: WidgetId,
    status_label_id: WidgetId,

    // State
    categories: Vec<String>,
    selected_category: String,
    files: Vec<ManagedFile>,
}

impl FileOrganizerApp {
    pub fn new() -> Self {
        Self {
            window_id: WidgetId(0),
            banner_id: WidgetId(0),
            categories_list_id: WidgetId(0),
            file_list_id: WidgetId(0),
            status_label_id: WidgetId(0),
            categories: vec![
                "Inbox".to_string(),
                "Documents".to_string(),
                "Images".to_string(),
                "Archives".to_string(),
            ],
            selected_category: "Inbox".to_string(),
            files: Vec::new(),
        }
    }

    /// Filters files belonging to the active category.
    fn active_category_files(&self) -> Vec<(usize, &ManagedFile)> {
        self.files
            .iter()
            .enumerate()
            .filter(|(_, f)| f.category == self.selected_category)
            .collect()
    }

    /// Refreshes the ListView control with filenames for the active category.
    fn refresh_file_list<B: native_gui::backend::Backend>(&self, ui: &mut Ui<B>) -> GuiResult<()> {
        let active = self.active_category_files();
        let display_names: Vec<String> = active
            .iter()
            .map(|(_, f)| f.name.clone())
            .collect();

        ui.set_list_items(self.file_list_id, &display_names)?;
        Ok(())
    }

    /// Adds external files into the currently selected category.
    fn import_paths<B: native_gui::backend::Backend>(
        &mut self,
        ui: &mut Ui<B>,
        paths: Vec<String>,
    ) -> GuiResult<()> {
        let mut count = 0;
        for path_str in paths {
            let path = PathBuf::from(&path_str);
            if path.exists() {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unnamed")
                    .to_string();

                self.files.push(ManagedFile {
                    name,
                    path,
                    category: self.selected_category.clone(),
                });
                count += 1;
            }
        }

        self.refresh_file_list(ui)?;
        ui.set_text(
            self.status_label_id,
            &format!("Imported {} file(s) into '{}'", count, self.selected_category),
        )?;
        Ok(())
    }
}

impl<B: native_gui::backend::Backend> App<B> for FileOrganizerApp {
    fn init(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        // 1. Root Window
        let win = ui.create(WidgetKind::Window, Some("Native GUI File Organizer"))?;
        ui.set_size(win, 800, 520)?;
        self.window_id = win;

        // 2. Root Vertical Container
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(win, root)?;

        // 3. Top Drop-Zone Banner
        let banner = ui.create(
            WidgetKind::Label,
            Some("  ⬇ Drop Files Here From Explorer / Finder to Import ⬇  "),
        )?;
        // Enable external file drops onto the banner
        ui.set_file_drop_target(banner, true)?;
        ui.attach(root, banner)?;
        self.banner_id = banner;

        // 4. Middle Content Container (Horizontal split)
        let content_box = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(content_box, ContainerDirection::Horizontal)?;
        ui.attach(root, content_box)?;

        // 5. Left: Categories List (Drop target for moving files between categories)
        let cat_list = ui.create(WidgetKind::ListView, Some("Categories"))?;
        ui.set_list_items(cat_list, &self.categories)?;
        // Enable as row drop target, but not a drag source
        ui.set_row_drag(cat_list, false, true)?;
        ui.attach(content_box, cat_list)?;
        self.categories_list_id = cat_list;

        // 6. Right: Files List (Both drag source and drop target)
        let file_list = ui.create(WidgetKind::ListView, Some("Files"))?;
        // Enable reordering as drag source AND drop target
        ui.set_row_drag(file_list, true, true)?;
        // Also allow dropping external files directly onto the file list
        ui.set_file_drop_target(file_list, true)?;
        ui.attach(content_box, file_list)?;
        self.file_list_id = file_list;

        // 7. Bottom Status Label
        let status = ui.create(WidgetKind::Label, Some("Ready. Drag files to organize."))?;
        ui.attach(root, status)?;
        self.status_label_id = status;

        ui.show(win)?;
        Ok(())
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        match event {
            // External files dropped from OS shell onto banner or file list
            UiEvent::FilesDropped { widget_id, paths } => {
                if widget_id == self.banner_id || widget_id == self.file_list_id {
                    self.import_paths(ui, paths)?;
                }
                Ok(AppFlow::Continue)
            }

            // User began dragging rows from the files list
            UiEvent::DragStarted { widget_id, indices } => {
                if widget_id == self.file_list_id {
                    ui.set_text(
                        self.status_label_id,
                        &format!("Dragging {} file row(s)...", indices.len()),
                    )?;
                }
                Ok(AppFlow::Continue)
            }

            // User dropped rows onto a collection widget
            UiEvent::Dropped {
                widget_id,
                target_index,
                source_indices,
            } => {
                if widget_id == self.categories_list_id {
                    // Scenario A: Rows dropped onto a category -> Move files to that category
                    if target_index < self.categories.len() {
                        let new_cat = self.categories[target_index].clone();
                        let active = self.active_category_files();
                        
                        let mut moved_count = 0;
                        for &idx in &source_indices {
                            if idx < active.len() {
                                let global_idx = active[idx].0;
                                self.files[global_idx].category = new_cat.clone();
                                moved_count += 1;
                            }
                        }

                        self.refresh_file_list(ui)?;
                        ui.set_text(
                            self.status_label_id,
                            &format!("Moved {} file(s) to category '{}'", moved_count, new_cat),
                        )?;
                    }
                } else if widget_id == self.file_list_id {
                    // Scenario B: Rows dropped within file list -> Reorder within category
                    let active = self.active_category_files();
                    let active_global_indices: Vec<usize> = active.iter().map(|(g, _)| *g).collect();

                    let mut valid_sources: Vec<usize> = source_indices
                        .iter()
                        .filter_map(|&src| active_global_indices.get(src).copied())
                        .collect();

                    if !valid_sources.is_empty() && target_index <= active.len() {
                        let global_target = if target_index < active.len() {
                            active_global_indices[target_index]
                        } else {
                            self.files.len()
                        };

                        // Perform reordering on the model
                        reorder_items(&mut self.files, &valid_sources, global_target);
                        self.refresh_file_list(ui)?;
                        ui.set_text(
                            self.status_label_id,
                            &format!("Reordered {} file(s)", valid_sources.len()),
                        )?;
                    }
                }
                Ok(AppFlow::Continue)
            }

            // Category selection changed
            UiEvent::SelectionChanged { widget_id, selected_index } => {
                if widget_id == self.categories_list_id {
                    if let Some(idx) = selected_index {
                        if idx < self.categories.len() {
                            self.selected_category = self.categories[idx].clone();
                            self.refresh_file_list(ui)?;
                            ui.set_text(
                                self.status_label_id,
                                &format!("Viewing category: {}", self.selected_category),
                            )?;
                        }
                    }
                }
                Ok(AppFlow::Continue)
            }

            UiEvent::WindowClosed { widget_id } if widget_id == self.window_id => {
                Ok(AppFlow::Exit)
            }

            _ => Ok(AppFlow::Continue),
        }
    }
}

/// Helper function to reorder items within a vector
pub fn reorder_items<T: Clone>(items: &mut Vec<T>, source_indices: &[usize], target_index: usize) {
    let mut sorted = source_indices.to_vec();
    sorted.sort_unstable();
    sorted.dedup();

    let mut moved = Vec::new();
    for &idx in &sorted {
        if idx < items.len() {
            moved.push(items[idx].clone());
        }
    }

    let before = sorted.iter().filter(|&&idx| idx < target_index).count();
    let insert_pos = target_index.saturating_sub(before).min(items.len() - moved.len());

    for &idx in sorted.iter().rev() {
        if idx < items.len() {
            items.remove(idx);
        }
    }

    for (i, item) in moved.into_iter().enumerate() {
        items.insert(insert_pos + i, item);
    }
}

fn main() -> GuiResult<()> {
    app::run("File Organizer", FileOrganizerApp::new())
}
```

---

## 7. Headless Unit & Integration Testing

Automated testing of drag-and-drop interactions is essential for preventing regressions. With `native-gui`'s headless `MockBackend`, entire drag-and-drop workflows can be simulated and asserted deterministically without requiring a display server or physical mouse input.

### Headless Verification Suite

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    use native_gui::error::GuiError;
    use native_gui::events::UiEvent;
    use native_gui::widgets::{WidgetId, WidgetKind};
    use native_gui::Ui;

    #[test]
    fn test_file_drop_target_registration() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("DropWindow")).unwrap();
        
        // Default state: file_drop_target is false
        assert!(!ui.widget(window).unwrap().file_drop_target);

        // Enable file drops
        ui.set_file_drop_target(window, true).unwrap();
        assert!(ui.widget(window).unwrap().file_drop_target);
        assert!(ui.backend().created.get(&window).unwrap().file_drop_target);

        // Disable file drops
        ui.set_file_drop_target(window, false).unwrap();
        assert!(!ui.widget(window).unwrap().file_drop_target);
    }

    #[test]
    fn test_row_drag_validation_and_state() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui.create(WidgetKind::ListView, Some("Items")).unwrap();

        // Configure as drag source and drop target
        ui.set_row_drag(list, true, true).unwrap();
        assert!(ui.widget(list).unwrap().row_drag_source);
        assert!(ui.widget(list).unwrap().row_drop_target);

        // Disallowed on non-collection controls (e.g. Button)
        let button = ui.create(WidgetKind::Button, Some("Click")).unwrap();
        let err = ui.set_row_drag(button, true, false).unwrap_err();
        assert_eq!(err, GuiError::UnsupportedWidget("set_row_drag"));
    }

    #[test]
    fn test_headless_file_drop_simulation() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let window = ui.create(WidgetKind::Window, Some("Main")).unwrap();
        ui.set_file_drop_target(window, true).unwrap();

        // Queue simulated external file drop event into mock backend
        let test_paths = vec![
            "/tmp/report.pdf".to_string(),
            "/tmp/photo.png".to_string(),
        ];
        ui.backend_mut().push_event(UiEvent::FilesDropped {
            widget_id: window,
            paths: test_paths.clone(),
        });

        // Dispatch events and verify receipt
        let mut received = Vec::new();
        ui.dispatch_events(|event| received.push(event)).unwrap();

        assert_eq!(
            received,
            vec![UiEvent::FilesDropped {
                widget_id: window,
                paths: test_paths,
            }]
        );
    }

    #[test]
    fn test_headless_row_reorder_simulation() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let list = ui.create(WidgetKind::ListView, Some("Tasks")).unwrap();
        ui.set_list_items(list, &["Task A", "Task B", "Task C"]).unwrap();
        ui.set_row_drag(list, true, true).unwrap();

        // Simulate dragging row 2 (Task C) to target slot 0 (before Task A)
        ui.backend_mut().push_event(UiEvent::DragStarted {
            widget_id: list,
            indices: vec![2],
        });
        ui.backend_mut().push_event(UiEvent::Dropped {
            widget_id: list,
            target_index: 0,
            source_indices: vec![2],
        });

        let mut app_items = vec!["Task A".to_string(), "Task B".to_string(), "Task C".to_string()];

        ui.dispatch_events(|event| match event {
            UiEvent::Dropped { target_index, source_indices, .. } => {
                reorder_items(&mut app_items, &source_indices, target_index);
            }
            _ => {}
        })
        .unwrap();

        // Verify Task C was moved to the front
        assert_eq!(app_items, vec!["Task C", "Task A", "Task B"]);
    }
}
```

---

## 8. Edge Case Handling & Robustness Matrix

The following matrix identifies common drag-and-drop edge cases, unexpected user inputs, and their guaranteed resolutions in `native-gui`:

| Scenario | Input / Trigger | Expected Behavior | Platform Guarantee |
|---|---|---|---|
| **Empty Selection Drag** | User initiates drag without any row selected | Drag operation is suppressed; no `DragStarted` event is queued | Backends verify non-empty selection before initiating drag session |
| **Self-Drop on Same Slot** | Dropping row `2` onto slot `2` | No-op: collection indices remain unchanged; UI does not flash | Reorder algorithms detect identical source and target positions |
| **Multi-File Mixed Drop** | Dropping files, folders, and symlinks together | All valid paths are included in `paths: Vec<String>` | Operating system path list is fully extracted before dispatch |
| **Past-the-End Drop** | Dropping onto empty space below last row | Target index equals `items.len()`; items are appended to end | Hit testing clamps out-of-range coordinates to collection boundary |
| **Rapid Double Click** | User double-clicks an item to open it | Emits `UiEvent::Activated`; drag is NOT triggered | Pointer movement threshold prevents false drag triggers (FS-311) |
| **Drag Aborted via Escape** | User presses `Esc` key mid-drag | Drag session cancels silently; no `Dropped` event is dispatched | Native OS drag loop handles cancellation and cleans up resources |
| **Invalid / Non-Existent Path** | Dropped file was deleted while drag was in-flight | Path string is passed to `FilesDropped`; app handles `Path::exists()` check | Graceful I/O degradation prevents crashes on stale shell references |
| **Cross-Process Drop Security** | Malformed URI or malicious path injected | Sanitized into standard filesystem path string | Backend decodes percent-encoded characters and strips `file://` schemes |
| **Window Closed Mid-Drag** | Window destroyed during active drag gesture | Drag session terminates safely; backend releases all grab controllers | Lifecycle hooks guarantee unregistration of OLE / GTK / AppKit targets |

---

## 9. Troubleshooting & Platform Caveats

### Windows (Win32)

- **UIPI (User Interface Privilege Isolation)**: If your application is launched with administrator privileges ("Run as Administrator"), Windows prevents standard non-elevated processes (including Windows Explorer) from dragging files into elevated windows via `WM_DROPFILES`. For development and user testing, run both the file manager and your application under the same privilege level.
- **OLE vs Shell Drop**: `native-gui` utilizes lightweight `DragAcceptFiles` by default, providing universal compatibility without requiring complex COM apartment initialization on the main UI thread.

### Linux (GTK4)

- **Wayland vs X11 Coordinates**: On Wayland compositors, absolute screen coordinates are restricted for security reasons. `native-gui` relies on widget-relative coordinates provided by `GtkDropTarget` controllers, ensuring identical drag behavior across both X11 and Wayland sessions.
- **URI Encoding**: File drops on Linux are often delivered as newline-separated `file://` URIs with percent-encoded special characters (e.g. `%20` for spaces). The `native-gui` GTK backend automatically unescapes these into standard system paths before delivering `UiEvent::FilesDropped`.

### macOS (Cocoa / AppKit)

- **Row Drag-and-Drop Parity**: Full collection row dragging and dropping is implemented on `NSTableView` and `NSOutlineView` via `registerForDraggedTypes` and the custom `"rs.native-gui.table-row"` pasteboard type.
- **File Drop Target Status**: External file drop target bridging on macOS is tracked under [CAP-009](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-009-drag-mime-preview-contract.md) / `B-162`; apps targeting macOS currently utilize row drag-and-drop or explicit file pickers until full `NSFilenamesPboardType` event piping lands.
- **App Sandbox Entitlements**: If running inside an App Sandbox, dropped files grant temporary security-scoped access bookmarks. When writing files back or storing references, ensure standard sandbox bookmarks are created.
- **Target Selection**: In AppKit, dragging onto an empty table area passes row `-1`. The `native-gui` Cocoa bridge automatically maps negative row indices to `table.numberOfRows`, converting empty-area drops into append operations.
