# User Stories

Source of truth for requirements is `prd.md` (PRD: native-gui-rs v1.0). Each persona below maps to one or more PRD user stories by ID.

## Persona 1: Cross-platform app developer

- **PRD ID**: GH-001

### Story
As a Rust developer, I want to define UI widgets once and render them natively on Linux and Windows, so I can maintain one codebase.

### Acceptance criteria
- I can create a `Ui` instance with a platform backend.
- I can create and compose shared widget types through one API.
- The same widget graph compiles on both target platforms.

## Persona 2: Linux desktop developer

- **PRD ID**: GH-003

### Story
As a Linux developer, I want a GTK4 backend so my app uses native GTK widgets and behaviors.

### Acceptance criteria
- Building with `--features gtk-backend` enables GTK4 backend code.
- `Window`, `Label`, `Button`, `TextInput`, `TextArea`, `VulkanCanvas`, and `Checkbox` are visible and operable via GTK4.
- Parent-child relationships are reflected in GTK containers/windows.

## Persona 3: Windows desktop developer

- **PRD ID**: GH-004

### Story
As a Windows developer, I want a Win32 backend using `windows-rs`, so my app can render native Win32 controls.

### Acceptance criteria
- Building with `--features windows-backend` enables Win32 backend code.
- A native Win32 window can be created, shown, and updated through the abstraction API.
- Common controls (`STATIC`, `BUTTON`, `EDIT`) are creatable from shared widget definitions.

## Persona 4: Library maintainer

- **PRD IDs**: GH-002, GH-018

### Story
As a maintainer, I want unit and functional tests that validate abstraction behavior independent of OS GUI availability.

### Acceptance criteria
- Unit tests verify `WidgetSpec` and `Ui` logic.
- Functional tests verify end-to-end widget graph flows with a mock backend.
- Error behavior (`WidgetNotFound`, unsupported operations) is deterministic.

## Persona 5: Interactive desktop app developer

- **PRD IDs**: GH-006, GH-010

### Story
As a developer building interactive desktop apps, I want a shared event/callback API so I can handle clicks, resize, close, and menu interactions without platform-specific code.

### Acceptance criteria
- I can poll and dispatch `UiEvent` values through one API.
- I can register window close and resize callbacks by `WidgetId`.
- I can create native menus, attach them to windows, and handle menu item selections.

## Persona 6: Layout-conscious UI developer

- **PRD ID**: GH-009

### Story
As a UI developer, I want containers to support both vertical and horizontal stacking so I can build richer layouts with the shared abstraction layer.

### Acceptance criteria
- A container defaults to vertical direction.
- I can explicitly set direction to vertical or horizontal through `Ui::set_container_direction`.
- Direction is preserved in widget metadata and applied by backends.

## Persona 7: Data-heavy app developer

- **PRD ID**: GH-008

### Story
As a developer building data-centric desktop tools, I want list and grid widgets with shared clipboard operations so users can copy and paste tabular data across views without writing platform-specific code.

### Acceptance criteria
- I can create `DataList` and `DataGrid` widgets from `WidgetKind`.
- I can populate list and grid content via `Ui::set_data_list_items` and `Ui::set_data_grid_rows`.
- I can copy from one data widget and paste into another via `Ui::copy_to_clipboard` and `Ui::paste_from_clipboard`.
- Data copy/paste behavior is available through the same API across mock, GTK, and Win32 backends.

## Persona 8: Workflow-focused desktop developer

- **PRD ID**: GH-007

### Story
As a developer building desktop workflows, I want native file chooser and alert dialogs through the shared API so I can handle file picking and user-facing status/errors without writing platform-specific dialog code.

### Acceptance criteria
- I can create a `FileChooserDialog` widget and receive selected path/cancel through `UiEvent::SelectionChanged`.
- I can create an `AlertDialog` widget and configure severity with `Ui::set_alert_level`.
- Alert severity supports `AlertLevel::Info`, `AlertLevel::Warning`, and `AlertLevel::Error`.
- GTK and Win32 backends display native alert icons/types matching the selected severity level.

## Persona 9: macOS desktop developer

- **PRD ID**: GH-005

### Story

As a macOS developer, I want a Cocoa backend built on AppKit so the same widget graph renders as native macOS controls.

### Acceptance criteria

- Building with `--features cocoa-backend` on macOS links AppKit without extra configuration.
- `NSWindow` windows can be created, shown, and updated through the shared API.
- Tier 1 and Tier 2 widgets map to AppKit equivalents such as `NSTextField` and `NSButton`; Tier 3 data grids use native table views.
- `NSOpenPanel`, `NSAlert`, and `NSPasteboard` implement file chooser, alert, and clipboard behavior.
- `UiEvent` polling dispatches through the `NSApplication` run loop.
- At least 10 native examples run on the macOS backend.

## Persona 10: Security-conscious developer

- **PRD ID**: GH-017

### Story

As a security-conscious developer, I want unsafe FFI isolated behind safe abstractions and no user data persisted or transmitted by the library.

### Acceptance criteria

- All unsafe Objective-C, Win32, and GTK interaction stays inside backend modules with documented safety comments.
- No panic escapes across an FFI boundary.
- The library performs no network calls, telemetry, or logging of widget values or clipboard content.
- Clipboard data passes through OS APIs and is never written to disk by the library.

## Persona 11: Visual designer user

- **PRD ID**: GH-035

### Story

As a developer, I want a WYSIWYG visual designer so I can build widget layouts by dragging and dropping instead of writing code.

### Acceptance criteria

- A local desktop editor app, built on native-gui-rs itself, opens on each supported OS.
- Widgets drag onto a canvas from a palette and snap into containers.
- A property inspector edits widget metadata (`WidgetSpec` fields) with live preview.
- Designs save and load as the same JSON format the core library round-trips, and import into app code without changes.
