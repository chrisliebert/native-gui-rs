# Decision Contract: COCOA-004 macOS Parity Evidence, Cross-Target Verification, and Runtime Integration

- **ID:** B-181 / COCOA-004 (closes B-150)
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L2 cocoa-004-parity-evidence
- **Scope:** `crates/native-gui-cocoa/src/lib.rs`, `apps/native-gui-examples/examples/common/platform_backend.rs`, `docs/platforms/macos.md`, `.github/workflows/ci.yml`

---

## 1. Context and Problem Statement

`native-gui` provides native desktop UI across Windows (Win32), Linux (GTK4), and macOS (AppKit/Cocoa). The macOS implementation in `crates/native-gui-cocoa/src/lib.rs` has evolved from initial stubs into an AppKit architecture supporting windows, menus, controls, table views, canvas rendering, accessibility (`CAP-001d`), toolbar composition (`NPC-008c`), and context menus (`COCOA-005`).

However, developer environments vary:
- Contributors developing on Windows or Linux workstations lack physical macOS hardware.
- Full AppKit runtime tests and screenshot captures can only execute natively on macOS hosts (`macos-latest` in CI or bare-metal Mac hardware).
- Without clear evidence standards, macOS code risks compilation drift, broken platform backend wiring, or unverified claims.

### Objective
This contract establishes the formal parity evidence and integration protocol for macOS AppKit:
1. Cross-target CI compilation verification (`aarch64-apple-darwin`).
2. Headless Mock oracle parity for every macOS capability.
3. Unification of `apps/native-gui-examples/examples/common/platform_backend.rs` for seamless cross-platform example compilation.
4. Definitive runtime verification protocols in `docs/platforms/macos.md`.
5. Official closure of `B-150` via proven multi-stage verification gates.

---

## 2. Cross-Target CI Compilation Protocol

Every commit and pull request must verify the Cocoa backend from non-macOS hosts via cross-compilation:
```bash
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend
cargo check --target aarch64-apple-darwin --tests --features cocoa-backend
cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings
```

### Invariants
1. **Zero Warnings**: The `--all-targets` clippy pass must exit 0 with `-D warnings`.
2. **Criterion Dependency Isolation**: B-452 relocated Criterion behind the optional `bench` feature, ensuring `cargo check --target aarch64-apple-darwin --examples` succeeds off-Mac without C-toolchain compilation errors.
3. **No Target Leaks**: No macOS-specific AppKit symbols or types may leak into the shared `src/` public interface.

---

## 3. Headless Mock Reference Oracle for macOS Workflows

To ensure macOS-targeted application logic is verifiable on any host:
1. Every AppKit feature (menus, sheets, table view data source, toolbar, canvas, first responder focus) must have a behavioral twin on `MockBackend`.
2. Running `cargo test` (which executes on the headless Mock backend) guarantees full functional workflow verification (`crates/native-gui/tests/functional_flow.rs`, `apps/native-gui-examples/examples/mock_*`).
3. If an application runs correctly on `MockBackend`, it is structurally guaranteed to interact with `CocoaBackend` via the shared `Backend` trait interface without API shape mismatches.

---

## 4. `apps/native-gui-examples/examples/common/platform_backend.rs` Integration

All native desktop examples in `apps/native-gui-examples/examples/` must instantiate the active platform backend transparently:

```rust
// apps/native-gui-examples/examples/common/platform_backend.rs
#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub type NativeBackend = native_gui::backend::macos_cocoa::CocoaBackend;

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub type NativeBackend = native_gui::backend::windows_win32::Win32Backend;

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub type NativeBackend = native_gui::backend::linux_gtk::LinuxGtkBackend;

#[cfg(not(any(
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "macos", feature = "cocoa-backend")
)))]
pub type NativeBackend = native_gui::backend::mock::MockBackend;
```

### Rules
- Examples must compile cleanly under `default` features (falling back to `MockBackend`).
- When compiled on macOS with `--features cocoa-backend`, `NativeBackend` resolves to `CocoaBackend`.
- Examples must never contain inline `#[cfg(target_os = "macos")]` workarounds; platform abstractions reside entirely within the library.

---

## 5. macOS Native Window and Event Loop Lifecycle

`CocoaBackend` integrates with AppKit lifecycle conventions:
1. **Application Activation**: `NSApplication::sharedApplication()` configured with `NSApplicationActivationPolicyRegular`.
2. **Main Thread Affinity**: All AppKit UI operations run strictly on the main thread; worker thread posts communicate via `UiProxy` and `CFRunLoopWakeUp`.
3. **Event Loop Drainage**: `run_until_closed` pumps `nextEventMatchingMask:untilDate:inMode:dequeue:` until the main window receives `windowWillClose:`.
4. **Modal Dialogs**: File choosers and alerts attach as native sheets via `beginSheetModalForWindow:completionHandler:` or run app-modally when no parent is specified.

---

## 6. AppKit Control Parity Matrix

The following table documents AppKit native control mappings across all supported widget kinds:

| `WidgetKind` | AppKit Class / Architecture | State / Bridge |
|:---|:---|:---|
| `Window` | `NSWindow` / `NSWindowController` | Frame, title, min/max buttons |
| `Button` | `NSButton` | Action / Target routing |
| `Checkbox` | `NSButton` (`NSButtonTypeSwitch`) | Checked state binding |
| `RadioButton` | `NSButton` (`NSButtonTypeRadio`) | Radio group exclusivity |
| `Label` / `StaticText` | `NSTextField` (isBezeled: NO, isEditable: NO) | Font, color, wrap |
| `TextInput` | `NSTextField` (isEditable: YES) | Delegate editing callbacks |
| `TextArea` | `NSTextView` inside `NSScrollView` | Text buffer sync |
| `Slider` | `NSSlider` | Continuous / stop values |
| `SpinBox` | `NSStepper` + `NSTextField` | Range, step math |
| `ProgressBar` | `NSProgressIndicator` | Determinate / indeterminate |
| `ComboBox` | `NSComboBox` / `NSPopUpButton` | Items, selected index |
| `Tabs` | `NSTabView` | Tab items, page views |
| `Image` | `NSImageView` | Scaling (`ImageFit`), click gesture |
| `ListView` / `DataList` | `NSTableView` inside `NSScrollView` | `NativeGuiTableBridge` data source |
| `TreeView` | `NSOutlineView` inside `NSScrollView` | Hierarchical outline bridge |
| `DataGrid` | `NSTableView` (multi-column) | Column resizing, row data |
| `SplitPane` | `NSSplitView` | Vertical / Horizontal split |
| `Canvas` | `NativeGuiCanvasView` (`NSView`) | Core Graphics display list replay |
| `Toolbar` | `NSToolbar` | Window-owned items (`NPC-008c`) |

---

## 7. macOS Visual Verification Protocol

On macOS verification hosts (CI `cocoa-macos` job or contributor Mac):
1. **Window-Scoped Capture**: Captures execute via `screencapture -l<window_id> -o` targeting the exact window bounds.
2. **Dimension Gate**: Window frames must match requested logical coordinates multiplied by backing scale factor (2x on Retina).
3. **Artifact Generation**: Images save to `docs/screenshots/macos/widgets/gui_widget_<name>.png` and `docs/screenshots/macos/apps/gui_<name>.png`.
4. **Manifest Verification**: `python scripts/update_screenshot_gallery.py --verify` validates manifest integrity and regenerates gallery markdown.

---

## 8. Memory Safety and FFI Boundaries

1. **ARC and Retain Counts**: All Objective-C references created via `cocoa`/`objc` macros follow AppKit ownership conventions (alloc/init pairs, autorelease pools).
2. **Panic Containment**: FFI callbacks crossing from Cocoa into Rust are guarded by `std::panic::catch_unwind` to prevent unwinding into the Objective-C runtime.
3. **Null-Safety**: All string and pointer parameters are checked for nullity before calling AppKit selectors.

---

## 9. Closure of B-150 and Future Roadmap

With the completion of:
- `COCOA-003c` Table View Bridge (`B-200`)
- `CAP-001d` NSAccessibility (`B-207`)
- `COCOA-005` Context Menus & Row Drag (`B-189`)
- `NPC-008c` Cocoa Toolbar (`B-392`)
- `COCOA-004` Parity Evidence (`B-181`)

The foundational AppKit integration epic (`B-150`) is officially closed. Future macOS enhancements (e.g. migration to `objc2` / `objc2-app-kit`) will be tracked as independent maintenance milestones without altering public API behavior.

---

## 10. Conformance Test Suite (COCOA-PAR-001..015)

1. **COCOA-PAR-001**: Cross-target `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend` succeeds with 0 errors.
2. **COCOA-PAR-002**: Cross-target `cargo check --target aarch64-apple-darwin --examples --features cocoa-backend` succeeds with 0 errors.
3. **COCOA-PAR-003**: Cross-target `cargo check --target aarch64-apple-darwin --tests --features cocoa-backend` succeeds with 0 errors.
4. **COCOA-PAR-004**: Cross-target clippy passes with `-D warnings`.
5. **COCOA-PAR-005**: `platform_backend::NativeBackend` resolves to `CocoaBackend` when compiling with `cocoa-backend` on macOS.
6. **COCOA-PAR-006**: `platform_backend::NativeBackend` resolves to `MockBackend` under default features on macOS.
7. **COCOA-PAR-007**: `Ui::new(CocoaBackend::new()?)` initializes `NSApplication` without panicking.
8. **COCOA-PAR-008**: Window creation instantiates `NSWindow` with specified title and dimensions.
9. **COCOA-PAR-009**: Native button activation routes to `UiEvent::Clicked`.
10. **COCOA-PAR-010**: TableView bridge correctly populates items via `NativeGuiTableBridge`.
11. **COCOA-PAR-011**: Toolbar items attach to `NSToolbar` and emit `ToolActivated`.
12. **COCOA-PAR-012**: Canvas view displays and replays retained Core Graphics commands.
13. **COCOA-PAR-013**: Native sheet dialogs display modally over the parent window.
14. **COCOA-PAR-014**: Window close emits `UiEvent::WindowClosed` and terminates the run loop.
15. **COCOA-PAR-015**: Removing widgets cleans up internal object registries without memory leaks.
