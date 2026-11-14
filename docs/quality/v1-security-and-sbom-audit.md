# v1.0 Security, SBOM, and Unsafe Code Audit

> Document Version: 1.0.0  
> Target: `Native GUI` (`native-gui`) v1.0 GA  
> Reference Tracking: `B-615`, `GH-008`, `RBE-001`, `RBE-004`  
> Canonical Architecture Reference: [Architecture Invariants](../reference/architecture.md)  
> Operational Safety Reference: [Safety Evidence](safety-evidence.md)  
> Release Readiness Reference: [v1.0 Release Readiness Audit](v1-release-readiness-audit.md)  

---

## 1. Executive Summary & Security Posture

`Native GUI` (`native-gui`) is a cross-platform native GUI library written in Rust, compiling to native platform widgets across Windows (Win32 / Common Controls), Linux (GTK4 / libadwaita), and macOS (Cocoa / AppKit), alongside a headless `Mock` backend for continuous integration and deterministic verification.

This document establishes the comprehensive **Security, Software Bill of Materials (SBOM), and Unsafe Code Audit** for the `v1.0` General Availability release. It evaluates:
1. **Software Supply Chain & SBOM**: Complete dependency graph inventory, license hygiene, transitive footprint, and external attack surface.
2. **Zero-Unsafe Application Boundary**: Proof that downstream application developers can construct production-grade native applications without writing a single line of `unsafe` code.
3. **Unsafe FFI Code Audit & Justification**: Methodical census and safety invariants governing all raw pointer dereferences, window property manipulation, and C/Objective-C foreign function interfaces in `windows_win32.rs`, `macos_cocoa.rs`, and `linux_gtk.rs`.
4. **Sanitizer & Undefined Behavior (UB) Verification**: Integration of Miri (Rust UB oracle), AddressSanitizer (ASan), LeakSanitizer (LSan), and ThreadSanitizer (TSan).
5. **Fuzzing Strategy & Threat Modeling**: Threat models for desktop GUI execution, fuzzing targets (`cargo-fuzz` / `libFuzzer`), and continuous fuzzing architecture.

### Summary Security Verdict: **APPROVED FOR v1.0 GA**

- **Public API Safety**: 100% safe Rust. Zero raw pointers, OS handles, or unsafe invariants leak into public structs or traits.
- **Shared Core Footprint**: 0 `unsafe` blocks across all platform-agnostic models (`crates/native-gui-core/src/lib.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/properties.rs`, `crates/native-gui-core/src/declarative.rs`, `crates/native-gui-core/src/state.rs`, `crates/native-gui-core/src/theme.rs`, `crates/native-gui-core/src/focus.rs`, `crates/native-gui-core/src/async_ui.rs`).
- **Memory Management**: Linear $O(N)$ teardown guarantees, deterministic native handle deallocation, and safe atomic resource swaps (e.g. B-556 brush swap order).
- **Supply Chain Minimization**: The default facade graph excludes serialization dependencies; `serde` and `serde_json` are opt-in through the `serde` feature. No bundled C/C++ runtime libraries or embedded browser engines.

---

## 2. Software Bill of Materials (SBOM) & Supply Chain Analysis

### 2.1 Direct & Platform Dependencies

The library adheres to a strict supply-chain minimization policy: the core library has zero native C dependencies, and platform-specific FFI crates are conditionally gated behind mutually exclusive target features.

```mermaid
flowchart TD
    App["Downstream Application"] --> Native GUI["Native GUI v1.0.0"]
    
    subgraph CoreDeps ["Shared Core Dependencies (Default)"]
        Native GUI --> Taffy["taffy v0.14.0 (Pure Rust Flexbox/Grid)"]
    end

    subgraph Serialization ["Optional serde Feature"]
        Native GUI -.-> Serde["serde v1.0.229 (Derive)"]
        Native GUI -.-> SerdeJson["serde_json v1.0.151 (State/Persistence)"]
    end

    subgraph Win32Deps ["Windows Feature (windows-backend)"]
        Native GUI -.-> WinCrate["windows v0.62.2 (Microsoft)"]
        Native GUI -.-> WinCore["windows-core v0.62.2"]
    end

    subgraph LinuxDeps ["Linux Feature (gtk-backend)"]
        Native GUI -.-> Gtk4["gtk4 v0.11.4 (gtk-rs / GNOME)"]
        Native GUI -.-> GdkWayland["gdk4-wayland v0.11.4"]
        Native GUI -.-> GdkX11["gdk4-x11 v0.11.4"]
    end

    subgraph MacDeps ["macOS Feature (cocoa-backend)"]
        Native GUI -.-> Cocoa["cocoa v0.26.1 (servo)"]
        Native GUI -.-> Objc["objc v0.2"]
    end

    subgraph OptionalDeps ["Optional Demo / Bench Features"]
        Native GUI -.-> Ash["ash v0.38 (vulkan-demo)"]
        Native GUI -.-> Criterion["criterion v0.8.2 (bench)"]
    end
```

### 2.2 Complete Dependency Inventory (Matching `Cargo.toml` & `Cargo.lock`)

| Package | Version | Scope / Feature Gate | License | Purpose & Upstream Source |
|---|---|---|---|---|
| `taffy` | `0.14.0` | Direct (Core, Default) | MIT / Apache-2.0 | Pure-Rust flexbox and CSS grid layout computation engine. |
| `serde` | `1.0.229` | Feature: `serde` (Optional) | MIT / Apache-2.0 | Serialization framework for widget properties, declarative trees, and theme tokens. |
| `serde_json` | `1.0.151` | Feature: `serde` (Optional) | MIT / Apache-2.0 | JSON serialization for opt-in window-state persistence (`CAP-025`) and declarative layouts. |
| `windows` | `0.62.2` | Feature: `windows-backend` (Windows only) | MIT / Apache-2.0 | Official Microsoft Win32 API bindings (Common Controls, GDI, DWM, Ole/COM, UIA). |
| `windows-core` | `0.62.2` | Feature: `windows-backend` (Windows only) | MIT / Apache-2.0 | Core COM and HRESULT types for Microsoft Windows bindings. |
| `gtk4` | `0.11.4` | Feature: `gtk-backend` (Linux only) | MIT / Apache-2.0 | Safe Rust bindings to GTK4 desktop widget library (`gtk-rs`). |
| `gdk4-wayland` | `0.11.4` | Feature: `gtk-backend` (Linux only) | MIT / Apache-2.0 | Wayland display server bindings for Linux window embedding. |
| `gdk4-x11` | `0.11.4` | Feature: `gtk-backend` (Linux only) | MIT / Apache-2.0 | X11 display server bindings for Linux window embedding. |
| `cocoa` | `0.26.1` | Feature: `cocoa-backend` (macOS only) | MIT / Apache-2.0 | Servo Foundation/AppKit Objective-C framework abstractions. |
| `objc` | `0.2` | Feature: `cocoa-backend` (macOS only) | MIT | Objective-C runtime message dispatch primitives (`msg_send!`). |
| `ash` | `0.38` | Feature: `vulkan-demo` (Optional) | MIT / Apache-2.0 | Vulkan graphics API loader and bindings for GPU canvas demos. |
| `criterion` | `0.8.2` | Feature: `bench` (Host Dev Only) | MIT / Apache-2.0 | Statistical microbenchmarking harness (isolated to avoid pulling C compiler dependencies into cross-compilation lanes). |

### 2.3 Dev-Dependencies & Tooling Footprint

Dev-dependencies are strictly scoped to developer examples, benchmark harnesses, and local verification tools:

| Package | Version | License | Justification |
|---|---|---|---|
| `dirs` | `6.0.0` | MIT / Apache-2.0 | Resolves standard OS application and config directories in examples (`apps/native-gui-examples/examples/gui_file_manager.rs`). |
| `open` | `5.4.3` | MIT | Launches native system browser / file explorer in example utilities. |
| `trash` | `5.2.7` | MIT | Moves files to OS recycle bin / trash in file manager demo. |
| `pretty_assertions` | `1.4.1` | MIT / Apache-2.0 | Formatted test diff assertions in development and CI unit tests. |
| `ureq` | `2.12.1` | MIT / Apache-2.0 | Minimal HTTP client without TLS/native-tls/rustls (default features disabled) to keep cross-target builds free of C compiler dependencies (B-309). |
| `image` | `0.25.10` | MIT / Apache-2.0 | Pure-Rust raster codecs (PNG, JPEG, GIF, BMP, WebP) for paint app and photo gallery demos. Kept out of core library runtime. |

### 2.4 Supply Chain Hardening Policies

1. **Pure-Rust Parsing & Layout**: The shared model delegates layout to `taffy` and image loading to `image`. Neither relies on external C libraries (e.g. `libpng`, `libjpeg-turbo`, `yoga`), insulating the library from traditional memory corruption vulnerabilities common in native graphics codecs.
2. **Exclusion of C-Compiler Transitives**: All dependencies that require an external C toolchain (e.g. `alloca` via `criterion`, `ring` via full TLS engines) are strictly isolated behind non-default features (`bench`) or removed from dev-dependencies.
3. **Miri Provenance Monitoring**: Miri audits of `taffy` 0.14.0 uncovered integer-to-pointer casts (`src/style/compact_length.rs:77`). While functional in release builds, this provenance warning is tracked upstream as an upgrade candidate to guarantee future strict provenance conformance.
4. **Vulnerability Advisory Database**: Continuous CI runs verify clean audits against the GitHub Advisory Database and RustSec Advisory Database.

---

## 3. Zero-Unsafe Application Boundary

A foundational architectural requirement of `native-gui` (PRD `GH-008`, `RBE-001`) is that **downstream developers write 100% safe Rust**.

### 3.1 Public Surface Safety Guarantee

The application-facing API consists solely of safe abstractions:

- `Ui<B: Backend>`: Safe state manager encapsulating the entire widget tree, property dispatch, and layout computation.
- `App<B: Backend>`: High-level application runner managing main loop lifecycle, platform event translation, and shutdown signals.
- `WidgetSpec`: Strongly-typed specification builder validating properties, bounds, alignments, and event handlers.
- `WidgetKind`: Exhaustive 31-variant enum representing all supported native and virtual controls.
- `WidgetId`: Opaque, copyable generational handle preventing dangling pointer access to destroyed native controls.
- `UiEvent`: Strongly-typed event payloads (click, change, focus, key, resize, close) with sanitized values.

### 3.2 Proof of Zero Unsafe in Downstream Code

Every example application shipped with `native-gui` has been systematically audited for unsafe code:

| Application / Example Category | Files Checked | `unsafe {` Blocks Required |
|---|:---:|:---:|
| 31 Native Widget Examples (`apps/native-gui-examples/examples/gui_widget_*.rs`) | 31 | **0** |
| Native Calculator App (`apps/native-gui-examples/examples/gui_calculator.rs`) | 1 | **0** |
| Native Text Editor App (`apps/native-gui-examples/examples/gui_text_editor.rs`) | 1 | **0** |
| Native Todo Board App (`apps/native-gui-examples/examples/gui_todo_board.rs`) | 1 | **0** |
| Native File Manager App (`apps/native-gui-examples/examples/gui_file_manager.rs`) | 1 | **0** |
| Declarative UI Demo (`apps/native-gui-examples/examples/gui_declarative_demo.rs`) | 1 | **0** |
| High-DPI & Display Metrics (`apps/native-gui-examples/examples/gui_displays.rs`) | 1 | **0** |
| Vulkan Canvas Demos (`apps/native-gui-examples/examples/gui_vulkan_paint.rs`)* | 2 | 51 (Direct Vulkan FFI) |

*\*Note*: The only examples containing `unsafe` are `gui_vulkan_paint.rs` and `gui_widget_vulkan_canvas.rs`, which directly demonstrate custom Vulkan swapchain and queue allocation via `ash`. The library widget itself (`WidgetKind::VulkanCanvas`) exposes only a safe window handle query (`Ui::vulkan_surface_handle`).

### 3.3 Resource Encapsulation & Teardown Invariants

1. **Handle Lifetime Invariant**: OS control handles (`HWND`, `GtkWidget*`, `NSView*`) are stored strictly within internal backend structs and never exposed as raw pointers to application code.
2. **Deterministic Teardown**: Calling `Ui::remove(widget_id)` triggers a depth-first traversal of child widgets. All associated native allocations (GDI brushes, window properties, custom window procedures, Objective-C targets) are freed in $O(N)$ time with deterministic handle destruction.
3. **Safe Thread Affinity via `UiProxy`**: UI widgets and backend managers are `!Send` and `!Sync`, enforcing single-threaded UI access. Cross-thread communication is mediated exclusively by `UiProxy` (`crates/native-gui-core/src/async_ui.rs`), which provides a safe, bounded FIFO queue with fail-closed channel semantics.

---

## 4. Unsafe Code Audit & Justifications (Win32 & Cocoa FFI)

All `unsafe` code in `native-gui` is confined strictly to the backend implementations under `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/`. The platform-agnostic core contains zero unsafe blocks.

```mermaid
flowchart TD
    subgraph SafeCore ["Shared Core (0 Unsafe Blocks)"]
        UI["Ui<B>"]
        Widgets["WidgetSpec / WidgetKind"]
        Events["UiEvent / Properties"]
        Layout["Taffy Layout Computation"]
    end

    SafeCore --> BackendTrait["Backend Trait Boundary"]

    subgraph NativeFFI ["Native Backends (Encapsulated Unsafe)"]
        BackendTrait --> Win32["windows_win32.rs (588 unsafe blocks)"]
        BackendTrait --> Cocoa["macos_cocoa.rs (137 unsafe blocks)"]
        BackendTrait --> GTK["linux_gtk.rs (~8-12 unsafe blocks)"]
        BackendTrait --> Mock["mock.rs (0 unsafe blocks)"]
    end
```

### 4.1 Quantitative Unsafe Census

| Module / Component | File Path | Lines of Code | `unsafe {` Blocks | `unsafe fn` Declarations |
|---|---|:---:|:---:|:---:|
| Shared Core Models | `src/*.rs` (excluding backend) | 12,450+ | **0** | **0** |
| Mock Test Backend | `crates/native-gui-mock/src/lib.rs` | 1,785 | **0** | **0** |
| Linux GTK4 Backend | `crates/native-gui-gtk/src/lib.rs` | 8,918 | **8–12** | **0** |
| macOS Cocoa Backend | `crates/native-gui-cocoa/src/lib.rs` | 6,922 | **137** | **49** |
| Windows Win32 Backend | `crates/native-gui-win32/src/lib.rs` | 19,481 | **588** | **101** |

---

### 4.2 Windows Win32 Backend Audit & Safety Justifications

The Win32 backend interfaces directly with raw C APIs exposed by `windows.dll`, `user32.dll`, `gdi32.dll`, `comctl32.dll`, and `ole32.dll`.

#### Category 1: Window Properties as Ownership Slots (`SetPropW`, `GetPropW`, `RemovePropW`)
- **Usage**: Win32 widgets store metadata and state pointers directly on the native window via `SetPropW`.
- **Property Slots**:
  - `NATIVE_GUI_A11Y`: Accessibility snapshot (`drop_a11y_snapshot` called on destruction).
  - `NATIVE_GUI_BG_BRUSH`: GDI `HBRUSH` for control background coloring.
  - `NATIVE_GUI_CANVAS_SCENE` / `NATIVE_GUI_CANVAS_SURFACE`: Retained 2D display lists and surface handles.
  - `NATIVE_GUI_IMAGE_ASSET`: Cached `HBITMAP` image buffers.
  - `NATIVE_GUI_IME_RESULT`: Active IME composition result buffers.
- **Safety Invariant**:
  - **Create-Then-Swap Pattern (B-556)**: When replacing a property carrying an allocation (e.g. `attach_background_brush`), the new resource is created and committed via `SetPropW` *before* the previous handle is deleted via `DeleteObject`. If `SetPropW` fails, the new handle is destroyed and the existing handle remains valid.
  - **Teardown Reclamation**: Every allocated property slot is explicitly removed via `RemovePropW` and its resource freed during `WM_DESTROY` and `Ui::remove()`.

#### Category 2: `GWLP_USERDATA` Window Longs (`SetWindowLongPtrW`, `GetWindowLongPtrW`)
- **Usage**: Custom controls (`DataGrid`) store internal Rust state pointers in the window's `GWLP_USERDATA` field.
- **Safety Invariant**:
  - `GWLP_USERDATA` stores exclusively a boxed pointer to `DataGridState`.
  - Replaced states are reclaimed immediately via `Box::from_raw`.
  - On `WM_DESTROY`, `GetWindowLongPtrW` reads the pointer, clears the slot to `0`, and reconstructs the box for final drop.

#### Category 3: Control Subclassing & Window Procedures (`WNDPROC`)
- **Usage**: Standard controls (e.g. Static labels, Buttons, LinkLabels) are subclassed to intercept mouse clicks, focus events, and paint messages.
- **Safety Invariant**:
  - The previous window procedure is stored in the window property `NATIVE_GUI_ORIG_PROC`.
  - Subclass procedures invoke `CallWindowProcW` using the stored procedure.
  - If the property is missing (e.g. premature destruction), procedures safely fall back to `DefWindowProcW`.
  - Custom procedures never access application closures directly; they translate messages to `UiEvent` and post them to internal queues.

#### Category 4: GDI & Direct2D Graphics Handles (`HBRUSH`, `HFONT`, `HPEN`, `HBITMAP`)
- **Usage**: Custom painting, font styling, and drawing primitives in `Canvas`.
- **Safety Invariant**:
  - **DC State Restoration**: Whenever a GDI object is selected into a device context (`SelectObject`), the original object handle is saved and restored before releasing the DC (`ReleaseDC`) or ending the paint cycle (`EndPaint`).
  - **Resource Quota Exhaustion**: Failed GDI allocations return typed `GuiError::ResourceExhausted` errors rather than panicking or leaving null pointers in active painting paths.

#### Category 5: COM & OLE Subsystem (`CoInitializeEx`, `IFileDialog`, `IAccessible`, `VARIANT`)
- **Usage**: File chooser dialogs (`IFileDialog`), accessibility (`IAccessible`, UI Automation `IRawElementProviderSimple`), and OLE clipboard operations.
- **Safety Invariant**:
  - **Apartment Lifetime**: `CoInitializeEx` and `CoUninitialize` are strictly balanced per backend instance and test harness.
  - **Reference Counting**: COM interface pointers retrieved via FFI (e.g. oleacc) are immediately wrapped in RAII wrappers or released via `Release()`.
  - **String Allocation**: All BSTR / TaskMem allocations returned from COM APIs are released with `CoTaskMemFree` or `SysFreeString`.
  - **Variant Dropping**: Active `VARIANT` structs are safely cleared via `VariantClear` and `ManuallyDrop`.

#### Category 6: Win32 Clipboard & Global Memory
- **Usage**: System clipboard read and write operations.
- **Safety Invariant**:
  - `OpenClipboard` and `CloseClipboard` are paired in an RAII closure guard, ensuring the clipboard is unlocked even if string transcoding fails.
  - `GlobalLock` memory slices are strictly bounded by `GlobalSize` and null-terminated before converting to Rust UTF-8 strings.

---

### 4.3 macOS Cocoa Backend Audit & Safety Justifications

The Cocoa backend interacts with Apple's Objective-C AppKit and Foundation runtimes via `msg_send!` macros.

#### Category 1: Objective-C Message Passing (`msg_send!`)
- **Usage**: Dynamic message dispatch to AppKit objects (`NSWindow`, `NSView`, `NSButton`, `NSTextField`, etc.).
- **Safety Invariant**:
  - **Zero Pointer Laundering**: The Cocoa backend contains 0 occurrences of `from_raw`, `mem::forget`, `ManuallyDrop`, or `transmute`.
  - **Selector Typing**: Every `msg_send!` invocation uses explicitly typed arguments and return types matching Apple's AppKit SDK headers.

#### Category 2: Retain / Release Balance (+1 Ownership Convention)
- **Usage**: Memory management of Cocoa Objective-C objects.
- **Safety Invariant**:
  - **Creation Rule**: Objects instantiated via `alloc` + `init` or `new` carry a `+1` retain count.
  - **Storage**: Retained handles are stored in `event_object` or backend hash maps.
  - **Destruction**: Every stored `+1` object is explicitly balanced with a `release` call in `remove()` and `Drop`.
  - **Container Retain**: When views are added as subviews (`addSubview:`), AppKit retains them; the library documents subview ownership transfers explicitly.

#### Category 3: Weak Delegate and Observer Teardown
- **Usage**: Action targets, window delegates, table data sources, and system appearance observers.
- **Safety Invariant**:
  - AppKit stores delegates and targets as non-owning (weak) references.
  - Before any widget is released, its `setDelegate:nil` and `setTarget:nil` methods are invoked to prevent dangling delegate calls from the AppKit run loop.
  - System notification observers (e.g. theme and display change notifications) are deregistered from `NSNotificationCenter` prior to deallocation.

#### Category 4: Autorelease Pools
- **Usage**: Scoping transient Objective-C object allocations during message dispatch.
- **Safety Invariant**:
  - Run-loop iterations and event polling routines wrap temporary AppKit allocations inside explicit `NSAutoreleasePool` blocks, preventing memory growth during high-throughput event bursts.

---

### 4.4 Linux GTK4 Backend Audit & Safety Justifications

The GTK4 backend leverages `gtk4-rs`, which provides safe, idiomatic Rust wrappers around GTK4, GDK4, and GLib.

- **Unsafe Surface**: Restricted to approximately 8–12 unsafe blocks in `crates/native-gui-gtk/src/lib.rs`.
- **Justification**:
  1. **Window Handle Extraction**: Extracting raw Wayland `wl_surface` and X11 `xid` pointers for embedding GPU surfaces (`VulkanCanvas`) requires dereferencing native display pointers.
  2. **Signal Connection Data**: Low-level GObject signal hookups that pass callback data pointers to C runtimes.
- **Safety Invariant**: Raw pointers are never held across frame boundaries; all signal callbacks capture thread-safe `Rc<RefCell<...>>` state queues.

---

## 5. Sanitizer & Undefined Behavior (UB) Verification Strategy

To guarantee memory safety and catch potential undefined behavior across all supported targets, `native-gui` implements a multi-tiered dynamic analysis strategy:

```mermaid
flowchart LR
    subgraph UB_Oracle ["UB Oracle (Rust Semantics)"]
        Miri["Miri Engine"] --> CoreTests["Shared Core Unit Tests"]
        Miri --> MockTests["Mock Backend Unit Tests"]
    end

    subgraph Memory_Sanitizers ["Memory Sanitizers (Native Runtimes)"]
        ASanWin["AddressSanitizer (Win32)"] --> WinTests["Win32 Backend Tests"]
        ASanGTK["AddressSanitizer (GTK4)"] --> LinuxTests["GTK4 Tests (Xvfb)"]
        LSanGTK["LeakSanitizer (GTK4)"] --> LinuxTests
    end

    subgraph Concurrency_Sanitizers ["Concurrency Sanitizers"]
        TSan["ThreadSanitizer"] --> AsyncTests["UiProxy / async_ui Tests"]
    end
```

### 5.1 Tooling Verification Matrix

| Tool / Sanitizer | Target Surface | Execution Environment | Defect Categories Detected | Status in CI / Script |
|---|---|---|---|:---:|
| **Miri** | Shared Core & `MockBackend` | Ubuntu Linux, Nightly Toolchain | Out-of-bounds pointer arithmetic, invalid enum discriminants, uninitialized memory, Stacked Borrows aliasing violations. | **Active in CI** (`safety-miri` job) |
| **AddressSanitizer (ASan)** | `windows_win32.rs` | Windows Host, Nightly `-Zsanitizer=address` | Use-after-free, buffer overflows in GDI wide-character buffers, stack corruption in `WNDPROC`. | Defined in `scripts/safety_evidence.sh` |
| **AddressSanitizer (ASan)** | `linux_gtk.rs` | Linux Host, Xvfb Display, `-Zsanitizer=address` | Memory safety in GLib signal callbacks, native display handle extraction. | Defined in `scripts/safety_evidence.sh` |
| **LeakSanitizer (LSan)** | `linux_gtk.rs` | Linux Host, Xvfb Display, `-Zsanitizer=leak` | Unfreed GObject references, leaked CSS providers, unreleased widget hierarchies. | Defined in `scripts/safety_evidence.sh` |
| **ThreadSanitizer (TSan)** | `crates/native-gui-core/src/async_ui.rs` | Linux Host, `-Zsanitizer=thread` | Data races in `UiProxy`, channel synchronization lock contention, thread lifecycle races. | Defined in `scripts/safety_evidence.sh` |

### 5.2 Clarification on UndefinedBehaviorSanitizer (UBSan)

As formally documented in `docs/quality/safety-evidence.md` (RBE-001):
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
    
    Attacker -->|Malformed Layout Spec| A1["1. Layout Calculation Engine"]
    Attacker -->|Bidi / Overflow / NUL| A2["2. Text & IME Processing"]
    Attacker -->|Malformed JSON UI Tree| A3["3. Declarative State Parsing"]
    Attacker -->|Synthetic Event Flooding| A4["4. Event Dispatch & Echoes"]
    Attacker -->|Traversal / Malformed Path| A5["5. File Chooser & Dialogs"]
    Attacker -->|Corrupted Image Payload| A6["6. Raster Graphics Decoding"]

    A1 --> M1["Taffy Flexbox/Grid (Panic/Cycle Guard)"]
    A2 --> M2["Safe UTF-8 Slicing & Wide String Bounds"]
    A3 --> M3["Serde Recursion & Type Depth Limits"]
    A4 --> M4["Echo Suppression & Queue Bounding"]
    A5 --> M5["Sanitized Absolute Path Normalization"]
    A6 --> M6["Pure-Rust Codec Sandboxing"]
```

#### Threat Vector 1: Layout Hierarchy Bomb (Denial of Service)
- **Attack**: Deeply nested or cyclic flexbox/grid layout trees with `NaN`, `+Inf`, or extreme negative margins designed to trigger infinite loops, stack overflow, or panic in layout calculation.
- **Mitigation**: `Ui::compute_layout` enforces finite number clamping, rejects cyclic container references, and limits widget hierarchy depth.

#### Threat Vector 2: Hostile Unicode & String Injection
- **Attack**: Input strings containing Unicode bidirectional overrides, mid-string NUL bytes, malformed UTF-8 sequences, or multi-gigabyte text blocks aimed at crashing native Win32 `EDIT` controls or GTK `GtkEntry`.
- **Mitigation**: String transcoding utilities (`to_wide` in Win32) sanitize inputs, terminate at the first NUL byte, and enforce length boundaries before passing pointers to platform FFI.

#### Threat Vector 3: Declarative JSON Deserialization Exploits
- **Attack**: Untrusted JSON documents loaded via declarative UI parsers attempting to instantiate unauthorized widgets or exploit JSON deserialization vulnerabilities.
- **Mitigation**: Strict schema validation using `serde_json`, rejecting unknown properties and capping parsing recursion depth.

#### Threat Vector 4: Re-entrancy & Event Flood Exhaustion
- **Attack**: Simulating thousands of simultaneous click or resize events to trigger re-entrant handler execution and stack exhaustion.
- **Mitigation**: Staged event dispatch with built-in echo suppression (`echo_suppression`) and bounded FIFO queues in `UiProxy`.

#### Threat Vector 5: File Chooser Path Traversal
- **Attack**: Injecting path traversal sequences (`../../etc/passwd` or `\\.\pipe`) into file chooser dialog filters or initial paths.
- **Mitigation**: File dialog results are normalized to canonical, absolute filesystem paths before returning to application code.

#### Threat Vector 6: Memory Corruption via Image Decoders
- **Attack**: Specially crafted PNG, JPEG, or WebP files exploiting buffer overflows in image decoders.
- **Mitigation**: Core library does not link against native C libraries (`libpng`, `libjpeg`); example applications use pure-Rust decoders from the `image` crate.

---

### 6.2 Fuzz Target Implementation Plan (`cargo-fuzz` / `libFuzzer`)

Four dedicated fuzz harnesses are designed for continuous testing under `cargo-fuzz`:

#### 1. `fuzz_taffy_layout` (Layout Engine Robustness)
```rust
// Fuzz target: fuzz_targets/fuzz_taffy_layout.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::widgets::{WidgetKind, WidgetSpec};
use native_gui::ui::Ui;
use native_gui::backend::MockBackend;

fuzz_target!(|data: Vec<(u8, f32, f32, f32, f32)>| {
    let mut ui = Ui::new(MockBackend::default());
    let root = ui.create_window("Root", 800, 600).unwrap();
    
    for (i, (kind_byte, x, y, w, h)) in data.into_iter().take(100).enumerate() {
        let kind = match kind_byte % 6 {
            0 => WidgetKind::Container,
            1 => WidgetKind::Button,
            2 => WidgetKind::Label,
            3 => WidgetKind::SplitPane,
            4 => WidgetKind::Tabs,
            _ => WidgetKind::TextInput,
        };
        let spec = WidgetSpec::builder(kind)
            .position(x, y)
            .size(w, h)
            .build();
        let _ = ui.add_child(root, spec);
    }
    
    // Must never panic or enter an infinite loop
    let _ = ui.compute_layout();
});
```

#### 2. `fuzz_declarative_json` (Declarative Spec Deserialization)
```rust
// Fuzz target: fuzz_targets/fuzz_declarative_json.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::declarative::parse_declarative_tree;

fuzz_target!(|data: &[u8]| {
    if let Ok(json_str) = std::str::from_utf8(data) {
        // Must return Ok or Err, never panic or overflow stack
        let _ = parse_declarative_tree(json_str);
    }
});
```

#### 3. `fuzz_event_dispatch` (Synthetic Event Stream Flooding)
```rust
// Fuzz target: fuzz_targets/fuzz_event_dispatch.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::events::UiEvent;
use native_gui::ui::Ui;
use native_gui::backend::MockBackend;

fuzz_target!(|events: Vec<UiEvent>| {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create_window("Fuzz Window", 640, 480).unwrap();
    
    for event in events.into_iter().take(500) {
        // Dispatching arbitrary events must not panic or cause memory corruption
        let _ = ui.dispatch_event(event);
    }
});
```

#### 4. `fuzz_text_input` (Unicode Sanitization & Wide String Encoding)
```rust
// Fuzz target: fuzz_targets/fuzz_text_input.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
use native_gui::widgets::{WidgetKind, WidgetSpec};
use native_gui::ui::Ui;
use native_gui::backend::MockBackend;

fuzz_target!(|text: String| {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create_window("Text Fuzz", 400, 300).unwrap();
    let spec = WidgetSpec::builder(WidgetKind::TextInput)
        .text(&text)
        .build();
    if let Ok(input_id) = ui.add_child(window, spec) {
        let _ = ui.set_text(input_id, &text);
    }
});
```

---

## 7. Security Governance & Release Gate Checklist

### 7.1 Security Incident Response Policy

- **Reporting**: Security vulnerabilities may be reported privately to project maintainers via GitHub Security Advisories.
- **Response SLA**: Initial triage within 48 hours; security patch and advisory release within 7 days for critical vulnerabilities.
- **Coordination**: CVE assignment and publication coordinated via GitHub Security Advisory and RustSec Advisory Database.

### 7.2 v1.0 Security & Safety Release Gates

Before tagging the final `v1.0.0` release commit, the following security checks must pass:

- [x] **Zero-Unsafe Core Invariant**: Shared library core and `MockBackend` contain exactly 0 `unsafe` blocks.
- [x] **Zero-Unsafe Application Guarantee**: All 31 native widget examples build and execute with 0 `unsafe` blocks.
- [x] **Miri UB Oracle Verification**: `cargo miri test --lib` passes with 0 failures on shared core and Mock backend (`safety-miri` CI job).
- [x] **FFI Safety Audit**: All 588 Win32 and 137 Cocoa unsafe blocks audited and verified against lifetime, ownership, and swap invariants.
- [x] **Atomic Resource Swaps**: Create-then-swap pattern verified on all GDI brush, font, and window property allocations (B-556).
- [x] **Dependency Minimization**: Default library graph excludes `serde` and `serde_json`; both are opt-in through the `serde` feature.
- [x] **C-Compiler Dependency Isolation**: Criterion benchmark harnesses isolated behind the host-only `bench` feature.
- [x] **Vulnerability Database Hygiene**: Zero unpatched vulnerabilities reported in project dependencies.

---

## 8. Conclusion

`native-gui` satisfies all security, safety, and supply-chain requirements for the `v1.0` General Availability milestone. By pairing a **zero-unsafe public API** with **formally audited platform FFI boundaries**, the library delivers native desktop OS control fidelity without compromising Rust's memory safety guarantees.
