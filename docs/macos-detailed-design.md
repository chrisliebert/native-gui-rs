# macOS Backend Detailed Design

## Architecture

The macOS backend will implement the `Backend` trait defined in `crate::ui::Backend`.

### Core Structures
- `MacosBackend`: The main state struct holding the `NSApplication` reference, active widgets, and event queues.
- `NativeWidget`: An enum mapping `WidgetKind` to the underlying Objective-C `id` (e.g., `NSWindow`, `NSButton`, `NSTextField`).

### Initialization
```rust
impl Backend for MacosBackend {
    fn new() -> Result<Self, crate::error::Error> {
        // Initialize NSApplication
        // Set up event queue
    }
    // ...
}
```

### Event Handling
The backend will use `nextEventMatchingMask` on `NSApplication` to poll events non-blockingly, translating native events (mouse down, key down, window resize) into `crate::events::UiEvent`.

### Widget Mapping
| `WidgetKind` | AppKit Control |
|---|---|
| `Window` | `NSWindow` |
| `Button` | `NSButton` (PushStyle) |
| `Label` | `NSTextField` (LabelStyle) |
| `TextInput` | `NSTextField` |
| `TextArea` | `NSTextView` |
| `Checkbox` | `NSButton` (SwitchStyle) |
| `RadioButton`| `NSButton` (RadioStyle) |
| `ComboBox` | `NSComboBox` |

### Layout System
macOS uses a bottom-left coordinate system natively. The backend will need to flip Y-coordinates when translating from the library's top-left coordinate system, or use `isFlipped` in custom `NSView` subclasses.

## Implementation status (2026-09-12)

The core milestone (backlog B-178) replaced the earlier free-function stub with
`MacosBackend`, a real `Backend` implementation in `src/backend/macos_cocoa.rs`:

- Widget creation for `Window` (`NSWindow`), `Container` (`NSView`),
  `Button`/`Checkbox`/`RadioButton` (`NSButton`), and `Label`/`TextInput`
  (`NSTextField`, label styled non-editable/non-bezeled).
- Lifecycle: `add_child`/`reparent`, `show`/`hide`/`remove`, `set_text`,
  `set_checked`, `set_enabled`, `set_size`, `set_position`, `set_tooltip`,
  `activate`, `data_dir`, and queue-backed `poll_event`/`wait_event` that pumps
  pending AppKit events through `sendEvent:`.
- Coordinates: each widget stores its desired top-left frame relative to its
  parent; the backend converts with `y_bottom = parent_height - y - height`.
- Not-yet-mapped operations return structured errors (`GuiError::Backend` with a
  `docs/backlog.md` pointer, or `GuiError::UnsupportedWidget` for kind guards)
  instead of silently no-op'ing.
- The backend is opt-in behind the `cocoa-backend` feature, matching the
  GTK/Win32 gating model (`src/backend/mod.rs`).

B-179 added native input translation and the menu/dialog/clipboard surface:
runtime-declared Objective-C classes (`NGRSActionTarget`, `NGRSWindowDelegate`)
push `Clicked`/`MenuItemSelected`/`WindowClosed`/`WindowResized` into a
main-thread event queue drained by the pump; menus map to `NSMenu` (the attached
menu becomes the app menu bar through `NSApp.setMainMenu_`) with key-equivalent
shortcut parsing; `show_confirm_dialog` uses app-modal `NSAlert.runModal`; the
clipboard uses `NSPasteboard`.

B-190 added the basic-control catalog (Slider, SpinBox, Separator, GroupBox,
ProgressBar, TextArea, ComboBox, Tabs, Image, DatePicker, LinkLabel) with real
AppKit controls and their setters, including tab pages from attached children
and a link registry feeding `LinkActivated`.

Remaining work: B-191 (collections/dialogs/canvas: ListView, TreeView, DataList,
DataGrid, SplitPane, FileChooserDialog, AlertDialog, Canvas, VulkanCanvas and
their setters), B-181 (parity evidence, `platform_backend.rs` macOS arm,
docs/support matrix), and B-189 (context menus and row drag/drop). B-177
resolved the clippy lane; the legacy `cocoa`/`objc` stack stays with a
module-scoped `#![allow(deprecated)]`.
