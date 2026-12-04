# v1.0 Security, SBOM, and Unsafe Code Audit

> Document Version: 1.0.0
> Target: `Native GUI` (`native-gui`) v1.0.0 GA
> Reference Tracking: `B-615`, `B-1732`, `GH-008`, `RBE-001`, `RBE-004`
> Canonical Architecture Reference: [Architecture Invariants](../reference/architecture.md)
> Operational Safety Reference: [Safety Evidence](safety-evidence.md)
> Release Readiness Reference: [v1.0 Release Readiness Audit](v1-release-readiness-audit.md)

---

## 1. Executive Summary & Security Posture

`Native GUI` (`native-gui`) is a cross-platform native GUI library written in Rust, compiling to native platform widgets across Windows (Win32 / Common Controls), Linux (GTK4 / libadwaita), and macOS (Cocoa / AppKit), alongside Web (`native-gui-web`), headless cell-grid TUI (`native-gui-tui`), and headless `Mock` (`native-gui-mock`) backends for continuous integration and deterministic verification.

This document establishes the comprehensive **Security, Software Bill of Materials (SBOM), and Unsafe Code Audit** for the `v1.0.0` General Availability release. It evaluates:
1. **Software Supply Chain & SBOM**: Complete post-split workspace dependency inventory, license hygiene, transitive footprint, and external attack surface.
2. **Zero-Unsafe Application Boundary**: Proof that downstream application developers can construct native desktop applications without writing `unsafe` code.
3. **Unsafe FFI Code Audit & Justification**: Methodical census and safety invariants governing raw pointer dereferences, window property manipulation, and C/Objective-C foreign function interfaces in the split backend crates (`crates/native-gui-win32/src/`, `crates/native-gui-cocoa/src/`, `crates/native-gui-gtk/src/`, and `crates/native-gui-tui/src/terminal.rs`).
4. **Sanitizer & Undefined Behavior (UB) Verification**: Integration of Miri (Rust UB oracle), AddressSanitizer (ASan), LeakSanitizer (LSan), and ThreadSanitizer (TSan).
5. **Fuzzing Strategy & Threat Modeling**: Threat models for desktop GUI execution, fuzzing targets (`cargo-fuzz` / `libFuzzer`), and continuous fuzzing architecture.

### Summary Security Verdict: **APPROVED ARCHITECTURE FOR v1.0.0 GA**

- **Public API Safety**: 100% safe Rust under default features. Zero raw pointers, OS handles, or unsafe invariants leak into public structs or traits. (Opt-in `raw-window-handle` 0.6 interop in `crates/native-gui-core/src/window_handle.rs` borrows `&Ui` safely via `PhantomData` and documents its two `borrow_raw` safety proofs.)
- **Shared Core Footprint**: **0 `unsafe` blocks** across all default-feature core modules (`crates/native-gui-core/src/layout/`, `ui.rs`, `widgets.rs`, `events.rs`, `properties.rs`, `declarative.rs`, `state.rs`, `theme.rs`, `focus.rs`, `async_ui.rs`, `image_resource.rs`, etc.), with 2 feature-gated `unsafe` blocks in `window_handle.rs` only when `raw-window-handle` is enabled.
- **Memory Management**: Linear $O(N)$ teardown guarantees, deterministic native handle deallocation, and safe atomic resource swaps (e.g. `B-556` brush swap order).
- **Supply Chain Minimization**: `native-gui-core` has **zero default third-party dependencies** (`serde`/`serde_json` and `raw-window-handle` are strictly optional opt-in features); `native-gui-tui` has **zero third-party dependencies**. No bundled C/C++ runtime libraries, no external layout crate (`B-1100`/`B-1119`), no image decoder in core, and no embedded browser engines.

---

## 2. Software Bill of Materials (SBOM) & Supply Chain Analysis

### 2.1 Post-Split Workspace & Platform Dependencies

The workspace isolates the shared core (`native-gui-core`), the application facade (`native-gui`), and each backend into separate crates (`Cargo.toml` workspace members), with platform FFI crates gated behind target-conditional features:

```mermaid
flowchart TD
    App["Downstream Application"] --> Facade["native-gui v1.0.0 (facade)"]
    Facade --> Core["native-gui-core v1.0.0 (0 default deps, owned layout/)"]

    subgraph OptionalCore ["Optional Core Features (Opt-In)"]
        Core -.->|serde| Serde["serde 1.0.229 + serde_json 1.0.151+"]
        Core -.->|raw-window-handle| Rwh["raw-window-handle 0.6"]
    end

    subgraph Win32Deps ["Windows Feature (windows-backend)"]
        Facade -.-> WinCrate["native-gui-win32 -> windows 0.62.2 + windows-core 0.62.2"]
    end

    subgraph LinuxDeps ["Linux Feature (gtk-backend)"]
        Facade -.-> GtkCrate["native-gui-gtk -> gtk4 0.11.4+ + gdk4-wayland + gdk4-x11"]
    end

    subgraph MacDeps ["macOS Feature (cocoa-backend)"]
        Facade -.-> CocoaCrate["native-gui-cocoa -> objc2 0.6.4+ + objc2-foundation 0.3.2 + objc2-app-kit 0.3.2"]
    end

    subgraph WebTuiMock ["Mock, Web, and TUI Backends"]
        Facade -.-> MockCrate["native-gui-mock (0 runtime deps in default)"]
        Facade -.-> WebCrate["native-gui-web -> wasm-bindgen 0.2 + js-sys 0.3 + web-sys 0.3"]
        Facade -.-> TuiCrate["native-gui-tui (0 third-party deps)"]
    end

    subgraph DevBench ["Optional Host Dev Bench Feature"]
        Facade -.->|bench| Criterion["criterion 0.8.2"]
    end
```

### 2.2 Complete Published Crate Dependency Inventory (Matching `Cargo.toml` & `Cargo.lock`)

| Package | Workspace / Lockfile Version | Owning Crate & Feature Gate | License | Purpose & Upstream Source |
|---|---|---|---|---|
| `serde` | `1.0.229` (`1.0.229` lock) | `native-gui-core` / `native-gui-mock` (`serde` / `e2e`, Optional) | MIT / Apache-2.0 | Optional serialization for widget properties, window geometry, and E2E traces. |
| `serde_json` | `1.0.151` (`1.0.152` lock) | `native-gui-core` / `native-gui-mock` (`serde`, Optional) | MIT / Apache-2.0 | JSON serialization for opt-in window-state persistence (`CAP-025`). |
| `raw-window-handle` | `0.6` (`0.6.2` lock) | `native-gui-core` (`raw-window-handle`, Optional) | MIT / Apache-2.0 | Optional `HasWindowHandle` / `HasDisplayHandle` interop (`Ui::window_handle`). |
| `windows` | `0.62.2` (`0.62.2` lock) | `native-gui-win32` (`windows-backend`, Windows only) | MIT / Apache-2.0 | Official Microsoft Win32 API bindings (Common Controls, GDI, DWM, Ole/COM, UIA). |
| `windows-core` | `0.62.2` (`0.62.2` lock) | `native-gui-win32` (`windows-backend`, Windows only) | MIT / Apache-2.0 | Core COM and `HRESULT` types for Microsoft Windows bindings. |
| `gtk4` | `0.11.4` (`0.11.5` lock) | `native-gui-gtk` (`gtk-backend`, Linux only) | MIT / Apache-2.0 | Safe Rust bindings to GTK4 desktop widget library (`gtk-rs`). |
| `gdk4-wayland` | `0.11.4` (`0.11.5` lock) | `native-gui-gtk` (`gtk-backend`, Linux only) | MIT / Apache-2.0 | Wayland display server bindings for Linux window embedding. |
| `gdk4-x11` | `0.11.4` (`0.11.5` lock) | `native-gui-gtk` (`gtk-backend`, Linux only) | MIT / Apache-2.0 | X11 display server bindings for Linux window embedding. |
| `objc2` | `0.6.4` (`0.6.5` lock) | `native-gui-cocoa` (`cocoa-backend`, macOS only) | MIT | Modern Objective-C runtime FFI and `Retained` / `msg_send!` abstractions (`B-632`). |
| `objc2-foundation` | `0.3.2` (`0.3.2` lock) | `native-gui-cocoa` (`cocoa-backend`, macOS only) | MIT | Typed Foundation bindings (`NSString`, `NSArray`, `NSDictionary`, `NSThread`, etc.). |
| `objc2-app-kit` | `0.3.2` (`0.3.2` lock) | `native-gui-cocoa` (`cocoa-backend`, macOS only) | MIT | Typed AppKit bindings (`NSWindow`, `NSView`, `NSButton`, `NSTableView`, etc.; `B-632`). |
| `wasm-bindgen` | `0.2` (`0.2.129` lock) | `native-gui-web` (`web-backend`, `wasm32`) | MIT / Apache-2.0 | Rust/WASM to JavaScript DOM interop layer. |
| `js-sys` | `0.3` (`0.3.106` lock) | `native-gui-web` (`web-backend`, `wasm32`) | MIT / Apache-2.0 | Standard JavaScript bindings for WebAssembly targets. |
| `web-sys` | `0.3` (`0.3.106` lock) | `native-gui-web` (`web-backend`, `wasm32`) | MIT / Apache-2.0 | Raw Web DOM, HTML element, and Canvas 2D bindings for the browser lane. |
| `wasm-bindgen-futures` | `0.4` (`0.4.79` lock) | `native-gui-web` (`host` feature, `wasm32` Optional) | MIT / Apache-2.0 | Optional promise bridge for `AppHost` async browser host calls. |
| `criterion` | `0.8.2` (`0.8.2` lock) | `native-gui` (`bench` feature, Host Dev Only) | MIT / Apache-2.0 | Statistical microbenchmarking harness isolated behind `bench` to avoid pulling C dependencies into cross-compilation lanes. |

### 2.3 Example, Builder, & Dev-Dependency Footprint (Non-Published Crates)

Example and tooling dependencies live strictly in unpublished workspace members (`apps/native-gui-examples/Cargo.toml`, `apps/native-gui-builder/Cargo.toml`, `tools/mcp/Cargo.toml`) or `[dev-dependencies]`, never in `native-gui-core`:

| Package | Version (`Cargo.lock`) | Owning Package | License | Justification |
|---|---|---|---|---|
| `ash` | `0.38.0+1.3.281` | `apps/native-gui-examples` (`vulkan-demo`, Optional) | MIT / Apache-2.0 | Vulkan loader/bindings for GPU canvas demos only; `native-gui/vulkan-demo` is an empty compatibility shim (`B-1127`). |
| `image` | `0.25.10` | `apps/native-gui-examples` | MIT / Apache-2.0 | Pure-Rust raster codecs (PNG, JPEG, GIF, BMP, WebP) for paint/photo-gallery/markdown demos only; kept out of `native-gui-core`. |
| `csv` / `csv-core` | `1.4.0` / `0.1.13` | `apps/native-gui-examples` | Unlicense / MIT | CSV parsing/writing for the CSV Workbench example (`gui_csv_editor`). |
| `pulldown-cmark` | `0.13.4` | `apps/native-gui-examples` | MIT | Markdown parser for `gui_markdown_editor`. |
| `dirs` | `6.0.0` | `apps/native-gui-examples` | MIT / Apache-2.0 | Resolves standard OS directories in example applications. |
| `open` | `5.4.4` | `apps/native-gui-examples` (non-wasm) | MIT | Launches native system browser / file explorer in example utilities. |
| `trash` | `5.2.9` | `apps/native-gui-examples` (non-wasm) | MIT | Moves files to OS recycle bin / trash in the file manager demo. |
| `ureq` | `2.12.1` | `apps/native-gui-examples`, `apps/native-gui-builder` (`default-features = false`) | MIT / Apache-2.0 | Minimal HTTP client with TLS opt-in (`tls` feature) to keep default cross-target builds free of C compiler dependencies (`B-309`). |
| `pretty_assertions` | `1.4.1` | `native-gui` (`[dev-dependencies]`), `apps/native-gui-examples` | MIT / Apache-2.0 | Formatted test diff assertions in unit and integration tests. |

### 2.4 Supply Chain Hardening Policies

1. **Repository-Owned Safe Rust Layout & Zero Image Decoder in Core**: All layout computation (`box_sizing`, `flex`, `grid`, `tree`) lives directly inside `crates/native-gui-core/src/layout/` in 100% safe Rust with zero external layout dependencies (`B-1100`/`B-1119`). Core carries zero image decoding crates (`crates/native-gui-core/src/image_resource.rs` validates raw RGBA8 buffers directly), keeping `image` (`0.25.10`) isolated to `apps/native-gui-examples` and avoiding any C graphics libraries (`libpng`, `libjpeg-turbo`, `yoga`).
2. **Exclusion of C-Compiler Transitives**: Dependencies that require an external C toolchain or native TLS crypto (e.g., `criterion` via `bench`, `ureq/tls` via `tls`) are strictly isolated behind non-default features so cross-target checks (`aarch64-apple-darwin`, `x86_64-pc-windows-msvc`, `wasm32-unknown-unknown`) build cleanly without a target C compiler (`B-452`).
3. **Strict-Provenance Core Layout**: Because layout runs purely in repository-owned safe Rust inside `crates/native-gui-core/src/layout/` (`B-1100`/`B-1119`), `Ui::compute_layout` introduces zero exposed-provenance pointer casts under Miri.
4. **Advisory Monitoring**: Minimal transitive dependency graph audited against the GitHub Advisory Database and RustSec Advisory Database prior to release.

---

## 3. Zero-Unsafe Application Boundary

A foundational architectural requirement of `native-gui` (`GH-008`, `RBE-001`) is that **downstream GUI applications write 100% safe Rust**.

### 3.1 Public Surface Safety Guarantee

The application-facing API consists solely of safe abstractions:

- `Ui<B: Backend>`: Safe state manager encapsulating the widget tree, property dispatch, and owned layout computation.
- `App<B: Backend>`: High-level application runner managing main loop lifecycle, platform event translation, and shutdown signals.
- `WidgetSpec`: Strongly-typed specification validating properties, bounds, alignments, and event handlers.
- `WidgetKind`: Exhaustive **34-variant** enum (`ALL_KINDS` in `crates/native-gui-core/src/widgets.rs`) representing all supported native and virtual controls.
- `WidgetId`: Opaque, copyable generational handle preventing dangling pointer access to destroyed native controls.
- `UiEvent`: Strongly-typed event payloads (click, change, focus, key, pointer, resize, close) with sanitized values.

### 3.2 Unsafe Audit of Example Applications (`apps/native-gui-examples`)

Every example binary in `apps/native-gui-examples/examples/` has been scanned for `unsafe`:

| Application / Example Category | Files Checked | `unsafe` Usage |
|---|:---:|---|
| Non-GPU Widget Examples (`apps/native-gui-examples/examples/gui_widget_*.rs`, excluding `vulkan_canvas` & `metal_canvas`) | 34 | **0** `unsafe` lines |
| Non-GPU App & Demo Examples (`gui_calculator.rs`, `gui_text_editor.rs`, `gui_todo_board.rs`, `gui_markdown_editor.rs`, `gui_wysiwyg_editor.rs`, `gui_controls_lab.rs`, etc.) | 39 | **0** `unsafe` lines in UI code* |
| Direct GPU Rendering Demos (`gui_widget_vulkan_canvas.rs`, `gui_widget_metal_canvas.rs`, `gui_gpu_paint.rs`) | 3 | Direct Vulkan (`ash`) / Metal (`objc2`) command-encoding FFI in user renderer modules (50, 4, and 54 `unsafe` lines respectively) |

*\*Note*: OS-specific non-UI utility helpers under `apps/native-gui-examples/examples/common/` (`process_monitor.rs`, `file_manager_core.rs`, `log_viewer/identity.rs`, `batch_renamer/guarded.rs`) invoke Win32/POSIX file-identity or process-group syscalls directly; all `native-gui` widget, layout, menu, dialog, and event calls across all examples remain 100% safe Rust.

### 3.3 Resource Encapsulation & Teardown Invariants

1. **Handle Lifetime Invariant**: OS control handles (`HWND`, `GtkWidget*`, `NSView*`) are stored inside internal backend structs and never exposed as raw pointers to safe application code (optional `raw-window-handle` interop requires opting into `raw-window-handle` and borrows `&Ui`).
2. **Deterministic Teardown**: Calling `Ui::remove(widget_id)` triggers a depth-first traversal of child widgets. All associated native allocations (GDI brushes, window properties, custom window procedures, Objective-C targets/delegates, DOM closures) are freed in $O(N)$ time with deterministic handle destruction.
3. **Safe Thread Affinity via `UiProxy`**: UI widgets and backend managers are `!Send` and `!Sync`, enforcing single-threaded UI access. Cross-thread communication is mediated exclusively by `UiProxy` (`crates/native-gui-core/src/async_ui.rs`), which provides a safe, bounded FIFO queue with fail-closed channel semantics.

---

## 4. Unsafe Code Audit & Justifications (Post-Split Workspace)

All platform-GUI `unsafe` code is confined strictly to the backend crates under `crates/{native-gui-win32,native-gui-cocoa,native-gui-gtk,native-gui-tui}/src/` (plus the 2 opt-in `raw-window-handle` `borrow_raw` wrappers in `crates/native-gui-core/src/window_handle.rs`). Every `unsafe` block and `unsafe impl` in `native-gui-win32`, `native-gui-cocoa`, and `native-gui-gtk` carries an audited `SAFETY:` comment verified by `python3 scripts/check_safety_comments.py`.

```mermaid
flowchart TD
    subgraph SafeCore ["Shared Core & Facade (0 Default Unsafe Blocks)"]
        UI["Ui<B> & Owned Layout (crates/native-gui-core/src/layout/)"]
        Widgets["WidgetSpec / WidgetKind (34 variants)"]
        Events["UiEvent / Properties"]
        RwhGate["window_handle.rs (2 unsafe borrow_raw only when raw-window-handle enabled)"]
    end

    SafeCore --> BackendTrait["Backend Trait Boundary"]

    subgraph NativeFFI ["Split Backend Crates (Encapsulated Unsafe)"]
        BackendTrait --> Win32["crates/native-gui-win32/src/*.rs (1,102 unsafe blocks, 280 unsafe fn)"]
        BackendTrait --> Cocoa["crates/native-gui-cocoa/src/lib.rs (388 unsafe blocks, 257 unsafe fn, 6 unsafe impl)"]
        BackendTrait --> GTK["crates/native-gui-gtk/src/*.rs (19 unsafe blocks, 0 unsafe fn)"]
        BackendTrait --> TUI["crates/native-gui-tui/src/*.rs (11 unsafe blocks in terminal.rs)"]
        BackendTrait --> Web["crates/native-gui-web/src/*.rs (0 unsafe)"]
        BackendTrait --> Mock["crates/native-gui-mock/src/**/*.rs (0 unsafe)"]
    end
```

### 4.1 Quantitative Unsafe Census (Measured on `HEAD`)

| Crate / Component | Source Paths | Files | Lines of Code | `unsafe {` Blocks | `unsafe fn` | `unsafe impl` |
|---|---|---:|---:|---:|---:|---:|
| Shared Core (`native-gui-core`) | `crates/native-gui-core/src/**/*.rs` | 41 | 45,898 | **0** default (**2** in `window_handle.rs` behind `raw-window-handle`) | **0** | **0** |
| Facade (`native-gui`) | `crates/native-gui/src/*.rs` | 3 | 1,082 | **0** | **0** | **0** |
| Mock Backend (`native-gui-mock`) | `crates/native-gui-mock/src/**/*.rs` | 7 | 12,351 | **0** | **0** | **0** |
| Web DOM Backend (`native-gui-web`) | `crates/native-gui-web/src/*.rs` | 4 | 11,008 | **0** | **0** | **0** |
| Host Services (`native-gui-host`) | `crates/native-gui-host/src/**/*.rs` | 6 | 779 | **0** | **0** | **0** |
| Gallery Showcase (`native-gui-showcase`) | `crates/native-gui-showcase/src/*.rs` | 1 | 7,476 | **0** | **0** | **0** |
| Headless & TTY TUI (`native-gui-tui`) | `crates/native-gui-tui/src/**/*.rs` | 23 | 11,821 | **11** (all in `terminal.rs`) | **2** | **1** |
| Linux GTK4 Backend (`native-gui-gtk`) | `crates/native-gui-gtk/src/*.rs` | 4 | 21,696 | **19** | **0** | **0** |
| macOS Cocoa Backend (`native-gui-cocoa`) | `crates/native-gui-cocoa/src/lib.rs` | 1 | 20,909 | **388** | **257** | **6** |
| Windows Win32 Backend (`native-gui-win32`) | `crates/native-gui-win32/src/*.rs` | 8 | 42,402 | **1,102** | **280** | **0** |

---

### 4.2 Windows Win32 Backend Audit & Safety Justifications (`crates/native-gui-win32/src/`)

The Win32 backend interfaces directly with raw C APIs exposed by `user32.dll`, `gdi32.dll`, `comctl32.dll`, `ole32.dll`, and `dwmapi.dll` via `windows` `0.62.2` / `windows-core` `0.62.2`.

#### Category 1: Window Properties as Ownership Slots (`SetPropW`, `GetPropW`, `RemovePropW`)
- **Usage**: Win32 widgets store metadata and state pointers directly on the native window via `SetPropW`.
- **Property Slots**:
  - `NATIVE_GUI_A11Y`: Accessibility snapshot (`drop_a11y_snapshot` called on destruction).
  - `NATIVE_GUI_BG_BRUSH`: GDI `HBRUSH` for control background coloring.
  - `NATIVE_GUI_CANVAS_SCENE` / `NATIVE_GUI_CANVAS_SURFACE`: Retained 2D display lists and surface handles.
  - `NATIVE_GUI_IMAGE_ASSET`: Cached `HBITMAP` image buffers.
  - `NATIVE_GUI_IME_RESULT`: Active IME composition result buffers.
- **Safety Invariant**:
  - **Create-Then-Swap Pattern (`B-556`)**: When replacing a property carrying an allocation (e.g. `attach_background_brush`), the new resource is created and committed via `SetPropW` *before* the previous handle is deleted via `DeleteObject`. If `SetPropW` fails, the new handle is destroyed and the existing handle remains valid.
  - **Teardown Reclamation**: Every allocated property slot is explicitly removed via `RemovePropW` and its resource freed during `WM_DESTROY` and `Ui::remove()`.

#### Category 2: `GWLP_USERDATA` Window Longs (`SetWindowLongPtrW`, `GetWindowLongPtrW`)
- **Usage**: Custom controls (`DataGrid`) store internal Rust state pointers in the window's `GWLP_USERDATA` field.
- **Safety Invariant**:
  - `GWLP_USERDATA` stores exclusively a boxed pointer to `DataGridState`.
  - Replaced states are reclaimed immediately via `Box::from_raw`.
  - On `WM_DESTROY`, `GetWindowLongPtrW` reads the pointer, clears the slot to `0`, and reconstructs the box for final drop.

#### Category 3: Control Subclassing & Window Procedures (`WNDPROC`)
- **Usage**: Standard controls (Static labels, Buttons, LinkLabels, etc.) are subclassed to intercept mouse clicks, focus events, and paint messages.
- **Safety Invariant**:
  - The previous window procedure is stored in the window property `NATIVE_GUI_ORIG_PROC`.
  - Subclass procedures invoke `CallWindowProcW` using the stored procedure.
  - If the property is missing (e.g. premature destruction), procedures fall back to `DefWindowProcW`.
  - Custom procedures never access application closures directly; they translate messages to `UiEvent` and post them to internal queues.

#### Category 4: GDI & Graphics Handles (`HBRUSH`, `HFONT`, `HPEN`, `HBITMAP`)
- **Usage**: Custom painting, font styling, and drawing primitives in `Canvas`.
- **Safety Invariant**:
  - **DC State Restoration**: Whenever a GDI object is selected into a device context (`SelectObject`), the original object handle is saved and restored before releasing the DC (`ReleaseDC`) or ending the paint cycle (`EndPaint`).
  - **Resource Quota Exhaustion**: Failed GDI allocations return typed `GuiError::ResourceExhausted` errors rather than panicking or leaving null pointers in active painting paths.

#### Category 5: COM & OLE Subsystem (`CoInitializeEx`, `OleInitialize`, `IAccessible`, `VARIANT`)
- **Usage**: Folder chooser dialogs (`OleInitialize` + `SHBrowseForFolderW` + `CoTaskMemFree`; open/save file dialogs use `comdlg32.dll` `GetOpenFileNameW` / `GetSaveFileNameW`), accessibility (`IAccessible`, UI Automation `IRawElementProviderSimple`), and `IEnumString` text completion.
- **Safety Invariant**:
  - **Apartment Lifetime**: `CoInitializeEx` and `CoUninitialize` are balanced per backend instance and test harness (`OleInitialize` / `OleUninitialize` on folder-picker calls).
  - **Reference Counting**: COM interface pointers retrieved via FFI (e.g. `oleacc` / `UIAutomationCore`) are wrapped in `windows-core` RAII interface types (`IAccessible`, `IDispatch`, `IRawElementProviderSimple`).
  - **String & PIDL Allocation**: Shell PIDL (`SHBrowseForFolderW`) and `IEnumString` COM string allocations are released with `CoTaskMemFree`; `BSTR` values are managed by `windows_core::BSTR`.
  - **Variant Dropping**: Active `VARIANT` structs are validated by `VARTYPE` and cleared via `VariantClear` / `ManuallyDrop` cleanup.

#### Category 6: Win32 Clipboard & Global Memory
- **Usage**: System clipboard read and write operations.
- **Safety Invariant**:
  - `OpenClipboard` and `CloseClipboard` are paired in an RAII closure guard, ensuring the clipboard is unlocked even if string transcoding fails.
  - `GlobalLock` memory slices are bounded by `GlobalSize` and null-terminated before converting to Rust UTF-8 strings.

---

### 4.3 macOS Cocoa Backend Audit & Safety Justifications (`crates/native-gui-cocoa/src/lib.rs`)

The Cocoa backend interfaces with Apple's Objective-C AppKit, Foundation, and Metal runtimes via `objc2` `0.6.4+`, `objc2-foundation` `0.3.2`, and `objc2-app-kit` `0.3.2` (`B-632`).

#### Category 1: Objective-C Message Passing (`objc2::msg_send!`, `objc2::rc::Retained`)
- **Usage**: Dynamic message dispatch and typed Objective-C interop against AppKit objects (`NSWindow`, `NSView`, `NSButton`, `NSTextField`, `NSTableView`, `NSOutlineView`, `NSColorPanel`, `NSFontPanel`, `CAMetalLayer`, etc.).
- **Safety Invariant**:
  - **No Type-Laundering Casts**: The Cocoa backend contains **0** occurrences of `Box::from_raw`/`Rc::from_raw`, `mem::forget`, `ManuallyDrop`, or `transmute`. One bounded `std::slice::from_raw_parts` call copies non-null `NSData` pasteboard bytes with explicit length validation.
  - **Selector Typing & Main-Thread Discipline**: Every `msg_send!` invocation uses explicitly typed arguments and return types matching AppKit headers on the main thread, with `SAFETY:` comments verified by `check_safety_comments.py`.

#### Category 2: Retain / Release Balance (`+1` Ownership & `Retained<T>`)
- **Usage**: Memory management of Objective-C AppKit objects and runtime-registered delegate/bridge classes.
- **Safety Invariant**:
  - **Creation Rule**: Objects instantiated via `alloc` + `init` or `new` carry a `+1` retain count (`Retained` or explicit retained pointers).
  - **Storage & Destruction**: Retained handles stored in backend widget entries or maps are explicitly balanced with release/drop in `remove()` and `Drop`.
  - **Container Retain**: When views are added as subviews (`addSubview:`), AppKit retains them; ownership transfers are documented in place.

#### Category 3: Weak Delegate and Observer Teardown
- **Usage**: Action targets, window delegates, spinbox/rich-text delegates, table data sources, and system appearance/screen observers.
- **Safety Invariant**:
  - AppKit stores delegates and targets as non-owning (weak) references.
  - Before any widget is released, its `setDelegate:nil` and `setTarget:nil` methods (e.g., `detach_handlers`) are invoked to prevent dangling delegate callbacks from the AppKit run loop.
  - System notification observers (e.g., theme and display change notifications) are deregistered from `NSNotificationCenter` prior to deallocation.

#### Category 4: Autorelease Pools
- **Usage**: Scoping transient Objective-C object allocations during message dispatch.
- **Safety Invariant**:
  - Helper constructors returning autoreleased Foundation/AppKit values run inside active AppKit run-loop or scoped autorelease pools, preventing unbounded transient memory growth during event bursts.

---

### 4.4 Linux GTK4 Backend Audit & Safety Justifications (`crates/native-gui-gtk/src/`)

The GTK4 backend leverages `gtk4-rs` (`0.11.4+`), `gdk4-wayland`, and `gdk4-x11`, which provide safe Rust wrappers around GTK4, GDK4, and GLib.

- **Unsafe Surface**: Restricted to **19** `unsafe {` blocks across `crates/native-gui-gtk/src/{lib,drop_paths,wrap_layout}.rs` (with **0** `unsafe fn` and **0** `unsafe impl`).
- **Justification**:
  1. **Window Handle Extraction**: Extracting raw Wayland `wl_surface`/`wl_display` and X11 `xid`/`Display*` pointers for embedding GPU surfaces (`VulkanCanvas`) and `raw-window-handle` interop requires calling `gdk4-wayland`/`gdk4-x11` FFI accessors.
  2. **Low-Level GDK/GTK FFI Helpers**: Bounded helper calls (e.g., X11 child surface positioning, drop path / widget layout helpers) all carrying explicit `SAFETY:` comments.
- **Safety Invariant**: Raw display/surface pointers are not held across destruction boundaries; signal callbacks capture thread-local `Rc<RefCell<...>>` state queues.

---

### 4.5 Headless & TTY TUI Backend Audit (`crates/native-gui-tui/src/terminal.rs`)

- **Unsafe Surface**: The headless TUI cell-grid renderer (`Backend` implementation) uses **0** `unsafe` code and **0** third-party crates. The optional interactive `tui_runner` terminal restoration hooks in `crates/native-gui-tui/src/terminal.rs` account for all **11** `unsafe {` blocks, **2** `unsafe fn`, and **1** `unsafe impl Sync` (wrapping POSIX `tcgetattr`/`tcsetattr` + signal handlers and Win32 `GetConsoleMode`/`SetConsoleMode` + `SetConsoleCtrlHandler` to restore terminal state on panic or signal exit).

---

## 5. Sanitizer & Undefined Behavior (UB) Verification Strategy

To guarantee memory safety and catch potential undefined behavior across targets, `native-gui` implements a multi-tiered dynamic analysis strategy:

```mermaid
flowchart LR
    subgraph UB_Oracle ["UB Oracle (Rust Semantics)"]
        Miri["Miri Engine"] --> CoreTests["Shared Core Unit Tests"]
        Miri --> MockTests["Mock Backend Unit Tests"]
    end

    subgraph Memory_Sanitizers ["Memory Sanitizers (Native Runtimes)"]
        ASanWin["AddressSanitizer (Win32)"] --> WinTests["Win32 Backend Tests (Windows Host)"]
        ASanGTK["AddressSanitizer (GTK4)"] --> LinuxTests["GTK4 Tests (Linux Xvfb)"]
        LSanGTK["LeakSanitizer (GTK4)"] --> LinuxTests
    end

    subgraph Concurrency_Sanitizers ["Concurrency Sanitizers"]
        TSan["ThreadSanitizer"] --> AsyncTests["UiProxy / async_ui Tests"]
    end
```

### 5.1 Tooling Verification Matrix

| Tool / Sanitizer | Target Surface | Execution Environment | Defect Categories Detected | Status in CI / Script |
|---|---|---|---|---|
| **Miri** | Shared Core & `MockBackend` | Ubuntu Linux (`ubuntu-latest`), Nightly Toolchain | Out-of-bounds pointer arithmetic, invalid enum discriminants, uninitialized memory, Stacked Borrows aliasing violations. | **Defined in CI** (`safety-miri` job) & `scripts/safety_evidence.sh` |
| **AddressSanitizer (ASan)** | `crates/native-gui-win32/src/` | Windows Host, Nightly `-Zsanitizer=address` | Use-after-free, buffer overflows in GDI wide-character buffers, stack corruption in `WNDPROC`. | Defined in `scripts/safety_evidence.sh` (Windows host required) |
| **AddressSanitizer (ASan)** | `crates/native-gui-gtk/src/` | Linux Host, Xvfb Display, `-Zsanitizer=address` | Memory safety in GLib signal callbacks, native display handle extraction. | Defined in `scripts/safety_evidence.sh` (Linux host required) |
| **LeakSanitizer (LSan)** | `crates/native-gui-gtk/src/` | Linux Host, Xvfb Display, `-Zsanitizer=leak` | Unfreed GObject references, leaked CSS providers, unreleased widget hierarchies. | Defined in `scripts/safety_evidence.sh` (Linux host required) |
| **ThreadSanitizer (TSan)** | `crates/native-gui-core/src/async_ui.rs` | Linux Host, `-Zsanitizer=thread` | Data races in `UiProxy`, channel synchronization lock contention, thread lifecycle races. | Defined in `scripts/safety_evidence.sh` |

### 5.2 Clarification on UndefinedBehaviorSanitizer (UBSan)

As documented in `docs/quality/safety-evidence.md` (`RBE-001`):
> `rustc` does not provide an `-Zsanitizer=undefined` (UBSan) mode for the Rust language; UBSan is designed for C/C++ compilers. For pure-Rust code and Rust FFI wrappers, **Miri serves as the authoritative Undefined Behavior oracle**. Miri checks a strict superset of UBSan capabilities, including pointer provenance, memory initialization state, type validity invariants, and stacked borrow rules.

### 5.3 Automated Verification Commands

All dynamic verification lanes are unified in `scripts/safety_evidence.sh`:

```bash
# Run Miri over core and Mock tests (UB Oracle)
scripts/safety_evidence.sh miri

# Run Win32 AddressSanitizer on Windows
scripts/safety_evidence.sh asan-win32

# Run GTK AddressSanitizer and LeakSanitizer under Xvfb on Linux
scripts/safety_evidence.sh asan-gtk
scripts/safety_evidence.sh lsan-gtk

# Run ThreadSanitizer over UiProxy async subsystem
scripts/safety_evidence.sh tsan-async
```

---

## 6. Fuzzing Strategy & Threat Modeling

Desktop GUI applications operate in hostile user environments where untrusted layout inputs, malicious file paths, malformed Unicode text, and rapid event injection can trigger buffer overflows, resource exhaustion, or denial of service.

### 6.1 Desktop GUI Attack Surface & Threat Analysis

```mermaid
flowchart TD
    Attacker["Threat Vector"]

    Attacker -->|Malformed Layout Spec| A1["1. Owned Layout Engine"]
    Attacker -->|Bidi / Overflow / NUL| A2["2. Text & IME Processing"]
    Attacker -->|Malformed Window-State JSON| A3["3. Opt-In State Deserialization"]
    Attacker -->|Synthetic Event Flooding| A4["4. Event Dispatch & Echoes"]
    Attacker -->|Traversal / Malformed Path| A5["5. File Chooser & Dialogs"]
    Attacker -->|Corrupted Pixel Payload| A6["6. Bounded RGBA8 Image Buffers"]

    A1 --> M1["Owned Layout Engine (Panic/Depth/Cycle Guard)"]
    A2 --> M2["Safe UTF-8 Slicing & Wide String Bounds"]
    A3 --> M3["Opt-In serde_json Validation & Display Clamping"]
    A4 --> M4["Echo Suppression & Queue Bounding"]
    A5 --> M5["Sanitized Absolute Path Normalization"]
    A6 --> M6["Core 64 MiB / 256 MiB RGBA8 Caps (No C Codecs)"]
```

#### Threat Vector 1: Layout Hierarchy Bomb (Denial of Service)
- **Attack**: Deeply nested or cyclic flexbox/grid layout trees with `NaN`, `+Inf`, or extreme negative dimensions designed to trigger infinite loops, stack overflow, or panic in layout calculation.
- **Mitigation**: `crates/native-gui-core/src/layout/` enforces `MAX_LAYOUT_DEPTH`, finite number clamping, and single-parent acyclic tree invariants in `Ui::compute_layout`.

#### Threat Vector 2: Hostile Unicode & String Injection
- **Attack**: Input strings containing Unicode bidirectional overrides, mid-string NUL bytes, malformed UTF-8 sequences, or multi-gigabyte text blocks aimed at crashing native Win32 `EDIT` controls or GTK `GtkEntry`.
- **Mitigation**: String transcoding utilities (`to_wide` in Win32, UTF-8 in GTK, `make_nsstring` in Cocoa) sanitize inputs, terminate or guard NUL bytes, and enforce length boundaries before passing buffers to platform FFI.

#### Threat Vector 3: Opt-In JSON Deserialization Exploits
- **Attack**: Untrusted `WindowGeometry` or example design JSON files loaded via optional `serde_json` helpers attempting to exhaust memory or place off-screen windows.
- **Mitigation**: Serialization is opt-in behind the `serde` feature (`crates/native-gui-core/src/window_state.rs`), validates schema structures via `serde_json`, enforces minimum dimensions (`ensure_minimum_size`), and clamps restored frames to live monitor bounds (`clamp_to_displays`).

#### Threat Vector 4: Re-entrancy & Event Flood Exhaustion
- **Attack**: Simulating thousands of simultaneous click or resize events to trigger re-entrant handler execution and stack exhaustion.
- **Mitigation**: Staged event dispatch (`Ui::dispatch_events`) with built-in echo suppression (`echo_suppression`) and bounded FIFO queues (`DEFAULT_TASK_QUEUE_CAPACITY`) in `UiProxy`.

#### Threat Vector 5: File Chooser Path Traversal
- **Attack**: Injecting path traversal sequences (`../../etc/passwd` or `\\.\pipe`) into file chooser dialog filters or initial paths.
- **Mitigation**: File dialog paths are validated and normalized before returning to application code.

#### Threat Vector 6: Memory Exhaustion / Corruption via Image Buffers
- **Attack**: Oversized or specially crafted image payloads exploiting buffer overflows or OOM conditions.
- **Mitigation**: `native-gui-core` links zero C or Rust image-codec libraries (`libpng`, `libjpeg`, or `image`); `crates/native-gui-core/src/image_resource.rs` enforces strict RGBA8 byte caps (`MAX_IMAGE_RESOURCE_BYTES` = 64 MiB per image, `MAX_IMAGE_RESOURCE_BYTES_PER_UI` = 256 MiB per `Ui`). Pure-Rust decoding (`image` `0.25.10`) is used solely in `apps/native-gui-examples`.

---

### 6.2 Fuzz Target Implementation Plan (`cargo-fuzz` / `libFuzzer`)

Four dedicated fuzz harness blueprints target the core security boundaries under `cargo-fuzz`:

#### 1. `fuzz_owned_layout` (Owned Layout Engine Robustness)
```rust
// Fuzz target: fuzz_targets/fuzz_owned_layout.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::backend::mock::MockBackend;
use native_gui::widgets::{WidgetId, WidgetKind, WidgetSpec};
use native_gui::Ui;

fuzz_target!(|data: Vec<(u8, i32, i32, i32, i32)>| {
    let mut ui = Ui::new(MockBackend::default());
    let root = ui.create(WidgetKind::Window, Some("Root")).unwrap();

    for (idx, (kind_byte, x, y, w, h)) in data.into_iter().take(100).enumerate() {
        let kind = match kind_byte % 6 {
            0 => WidgetKind::Container,
            1 => WidgetKind::Button,
            2 => WidgetKind::Label,
            3 => WidgetKind::SplitPane,
            4 => WidgetKind::Tabs,
            _ => WidgetKind::TextInput,
        };
        let mut spec = WidgetSpec::new(WidgetId((idx + 2) as u64), kind);
        spec.position = Some((x, y));
        spec.size = Some((w, h));
        if let Ok(child) = ui.create_with(spec) {
            let _ = ui.attach(root, child);
        }
    }

    // Must never panic or enter an infinite loop
    let _ = ui.compute_layout(root, 800.0, 600.0);
});
```

#### 2. `fuzz_window_state_json` (Opt-In `WindowGeometry` Deserialization)
```rust
// Fuzz target: fuzz_targets/fuzz_window_state_json.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::window_state::WindowGeometry;

fuzz_target!(|data: &[u8]| {
    if let Ok(json_str) = std::str::from_utf8(data) {
        if let Ok(geom) = serde_json::from_str::<WindowGeometry>(json_str) {
            let _ = geom.floating_bounds.ensure_minimum_size();
        }
    }
});
```

#### 3. `fuzz_event_dispatch` (Synthetic Event Stream Flooding)
```rust
// Fuzz target: fuzz_targets/fuzz_event_dispatch.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::backend::mock::MockBackend;
use native_gui::events::UiEvent;
use native_gui::widgets::{WidgetId, WidgetKind};
use native_gui::Ui;

fuzz_target!(|clicks: Vec<u64>| {
    let mut ui = Ui::new(MockBackend::default());
    let _window = ui.create(WidgetKind::Window, Some("Fuzz Window")).unwrap();

    for raw_id in clicks.into_iter().take(500) {
        ui.backend_mut().push_event(UiEvent::Clicked {
            widget_id: WidgetId(raw_id),
        });
    }
    let _ = ui.dispatch_events(|_| {});
});
```

#### 4. `fuzz_text_input` (Unicode Sanitization & Text Encoding)
```rust
// Fuzz target: fuzz_targets/fuzz_text_input.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::backend::mock::MockBackend;
use native_gui::widgets::WidgetKind;
use native_gui::Ui;

fuzz_target!(|text: String| {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Text Fuzz")).unwrap();
    if let Ok(input_id) = ui.create(WidgetKind::TextInput, Some(&text)) {
        let _ = ui.attach(window, input_id);
        let _ = ui.set_text(input_id, &text);
    }
});
```

---

## 7. Security Governance & Release Gate Checklist

### 7.1 Security Incident Response Policy

- **Reporting**: Security vulnerabilities may be reported privately to project maintainers via GitHub Security Advisories.
- **Response SLA**: Initial triage within 72 hours; initial remediation assessment or advisory timeline within 7 business days (matching `SECURITY.md`).
- **Coordination**: CVE assignment and publication coordinated via GitHub Security Advisory and RustSec Advisory Database.

### 7.2 v1.0.0 Security & Safety Release Gates

- [x] **Zero-Unsafe Default Core Invariant**: Shared library core (`native-gui-core` under default features) and `MockBackend` / `WebBackend` / `native-gui-host` / `native-gui-showcase` contain 0 `unsafe` blocks (opt-in `raw-window-handle` isolates its 2 `borrow_raw` blocks to `crates/native-gui-core/src/window_handle.rs`).
- [x] **Zero-Unsafe Application Guarantee**: All 34 non-GPU native widget examples build and execute with 0 `unsafe` lines (direct Vulkan/Metal FFI `unsafe` is isolated to `gui_widget_vulkan_canvas.rs`, `gui_widget_metal_canvas.rs`, and `gui_gpu_paint.rs`).
- [x] **Miri UB Oracle Definition**: `safety-miri` CI job and `scripts/safety_evidence.sh miri` cover core and Mock unit tests with zero external layout provenance casts.
- [x] **FFI Safety Comment Coverage**: All 1,102 Win32, 388 Cocoa, and 19 GTK4 `unsafe {` blocks (plus 6 Cocoa `unsafe impl` blocks) carry audited `SAFETY:` comments verified by `scripts/check_safety_comments.py` (`0` missing).
- [x] **Atomic Resource Swaps**: Create-then-swap pattern verified on Win32 GDI brush, font, and window property allocations (`B-556`).
- [x] **Dependency Minimization**: `native-gui-core` has zero default runtime dependencies (`serde`/`serde_json` and `raw-window-handle` are opt-in features; `image` is isolated to `apps/native-gui-examples`).
- [x] **C-Compiler Dependency Isolation**: Criterion benchmark harnesses isolated behind the host-only `bench` feature; `ureq` sets `default-features = false`.
- [x] **Post-Split Cocoa Stack Modernization**: Cocoa backend (`crates/native-gui-cocoa`) uses `objc2 0.6.4+`, `objc2-foundation 0.3.2`, and `objc2-app-kit 0.3.2` (`B-632`).

---

## 8. Conclusion

`native-gui` satisfies the security, safety, and supply-chain isolation requirements for the `v1.0.0` General Availability milestone. By pairing a **zero-unsafe default core and public API** with **audited, feature-gated platform FFI crates** (`native-gui-win32`, `native-gui-gtk`, `native-gui-cocoa`), the library delivers genuine desktop OS control fidelity without compromising Rust's memory safety guarantees.
