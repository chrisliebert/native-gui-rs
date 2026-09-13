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

B-191 added the dialog/canvas catalog: `SplitPane` (`NSSplitView`, with
`set_container_direction` driving `NSSplitView.vertical`), `FileChooserDialog`
(a native button that runs an app-modal `NSOpenPanel` and reports the chosen
path as `SelectionChanged`), `AlertDialog` (a native button that shows the
registered message as an `NSAlert` with an `NSAlertStyle` per level;
`set_alert_level` updates the severity and `set_text` keeps the message in
sync), and `Canvas` (an `NGRSCanvasView` ObjC subclass registered at runtime;
`isFlipped` gives top-left scene coordinates and `drawRect:` replays
`CanvasScene` Rect/Line/Text/Image primitives with
`NSBezierPath`/`NSColor`/`NSString`/`NSImage`; `set_canvas_scene` stores the
scene and requests a redraw). `set_background_color` paints through a
layer-backed view, and `VulkanCanvas` returns a structured `UnsupportedWidget`
because macOS has no portable Vulkan equivalent.

Remaining work: the live macOS smoke for B-200 (the selector-sensitive
`NSTableView`/`NSOutlineView` collection bridge — ListView, TreeView,
DataList, DataGrid and their setters — is implemented, but only the smoke
proves the data-source selector wiring), B-181 (parity evidence,
`platform_backend.rs` macOS arm, docs/support matrix), and B-189 (context
menus). B-177 resolved the clippy lane; the legacy `cocoa`/`objc` stack stays
with a module-scoped `#![allow(deprecated)]`.
