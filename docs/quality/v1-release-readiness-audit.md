# v1.0 Release Readiness Audit

> Document Version: 1.0.0
> Evaluation Target: `Native GUI` (`native-gui`) v1.0.0
> Reference Tracking: `B-604`, `B-1732`
> Canonical Architecture Reference: [Architecture Invariants](../reference/architecture.md)

---

## 1. Executive Summary & Release Verdict

This audit evaluates the architectural maturity, cross-platform control fidelity, API stability, and quality verification posture of `Native GUI` (`native-gui`) in preparation for the **v1.0.0 General Availability (GA)** release.

### Summary Verdict: **PRE-PUBLISH RELEASE CANDIDATE (RC)**

- **Widget Catalog**: **34/34** `WidgetKind` variants declared in `WidgetKind::ALL_KINDS` (`crates/native-gui-core/src/widgets.rs`), implemented in the shared model and validated on the headless Mock backend (`crates/native-gui/tests/functional_flow.rs`), plus Web (`native-gui-web`) and TUI (`native-gui-tui`) lanes.
- **Core Desktop Parity**: **Tier 1 Parity** across Windows (Win32), Linux (GTK4), and macOS (Cocoa/AppKit via `objc2`), including native `ColorDialog` and `FontDialog` mappings across all three desktop backends, native `RichText` and `MultiSelect` controls, table/outline bridges, and native menu/toolbar composition.
- **API Stability**: The public `Ui<B>`, `App<B>`, and `WidgetSpec` interfaces conform to SemVer stability requirements, with backend implementation details encapsulated behind the `Backend` trait seam (`crates/native-gui-core/src/ui.rs`).
- **Hygiene & Verification**: Automated verification scripts enforce backlog hygiene (`scripts/check_backlog.py`), claim-evidence linkage (`scripts/check_claims.py`), documentation encoding (`scripts/check_mojibake.py`), `SAFETY` comment coverage (`scripts/check_safety_comments.py`), and package allowlists (`scripts/check_package_allowlist.py`).

---

## 2. 34-Widget Parity Scorecard

Every widget kind in `WidgetKind::ALL_KINDS` (`crates/native-gui-core/src/widgets.rs`) is evaluated below across the Mock oracle and the three native desktop backends:

| # | `WidgetKind` | Mock (L1/L2) | Windows (Win32) | Linux (GTK4) | macOS (Cocoa) | Parity Grade |
|---|---|---|---|---|---|:---:|
| 1 | `Window` | Full (`MockBackend`) | Native (`CreateWindowExW`) | Native (`GtkApplicationWindow`) | Native (`NSWindow`) | **A+** |
| 2 | `Container` | Full | Native (Virtual Panel) | Native (`GtkScrolledWindow`/`GtkBox`) | Native (`NSView`) | **A** |
| 3 | `Label` | Full | Native (`STATIC`) | Native (`GtkLabel`) | Native (`NSTextField`) | **A+** |
| 4 | `Button` | Full | Native (`BUTTON`) | Native (`GtkButton`) | Native (`NSButton`) | **A+** |
| 5 | `RadioButton` | Full | Native (`BS_AUTORADIOBUTTON`) | Native (`GtkCheckButton`) | Native (`NSButton`) | **A** |
| 6 | `Slider` | Full | Native (`TRACKBAR_CLASS`) | Native (`GtkScale`) | Native (`NSSlider`) | **A** |
| 7 | `SpinBox` | Full | Native (`EDIT` + `UPDOWN_CLASS`) | Native (`GtkSpinButton`) | Native (`NSStepper` + `NSTextField`) | **A** |
| 8 | `Separator` | Full | Native (`SS_ETCHEDHORZ`) | Native (`GtkSeparator`) | Native (`NSBoxSeparator`) | **A** |
| 9 | `GroupBox` | Full | Native (`BS_GROUPBOX`) | Native (`GtkFrame`) | Native (`NSBox`) | **A** |
| 10 | `Tabs` | Full | Native (`WC_TABCONTROL`) | Native (`GtkNotebook`) | Native (`NSTabView`) | **A** |
| 11 | `Image` | Full | Native (`STATIC` + GDI+) | Native (`GtkPicture`) | Native (`NSImageView`) | **A** |
| 12 | `DatePicker` | Full | Native (`DATETIMEPICK_CLASS`) | Native (`GtkMenuButton`+Pop) | Native (`NSDatePicker`) | **A** |
| 13 | `LinkLabel` | Full | Native (`STATIC` + `SS_NOTIFY`) | Native (`GtkLinkButton`) | Native (`NSButton` Borderless) | **A** |
| 14 | `ListView` | Full | Native (`LISTBOX`) | Native (`GtkListBox` Splice) | Native (`NSTableView` Bridge) | **A** |
| 15 | `TreeView` | Full | Native (`WC_TREEVIEW`) | Native (`GtkListBox` Indented) | Native (`NSOutlineView` Bridge) | **A** |
| 16 | `SplitPane` | Full | Native (Custom Divider) | Native (`GtkPaned`) | Native (`NSSplitView`) | **A** |
| 17 | `FileChooserDialog` | Full | Native (`GetOpenFileNameW` / `GetSaveFileNameW` / `SHBrowseForFolderW`) | Native (`GtkFileDialog`) | Native (`NSOpenPanel`) | **A** |
| 18 | `AlertDialog` | Full | Native (`MessageBoxW`) | Native (`GtkAlertDialog`) | Native (`NSAlert`) | **A** |
| 19 | `TextInput` | Full | Native (`EDIT`) | Native (`GtkEntry`) | Native (`NSTextField`) | **A+** |
| 20 | `TextArea` | Full | Native (`EDIT` / `ES_MULTILINE`) | Native (`GtkTextView`) | Native (`NSTextView`) | **A** |
| 21 | `VulkanCanvas` | Full | Native (`HWND` Subview) | Native (`DrawingArea` + X11/Wayland Surface) | Unsupported (`vulkan_surface`) | **B+** |
| 22 | `MetalCanvas` | Full | Unsupported (`metal_surface`) | Unsupported (`metal_surface`) | Native (`CAMetalLayer` / `MTLDevice`) | **B+** |
| 23 | `Checkbox` | Full | Native (`BS_AUTOCHECKBOX`) | Native (`GtkCheckButton`) | Native (`NSButton`) | **A+** |
| 24 | `ComboBox` | Full | Native (`COMBOBOX`) | Native (`GtkDropDown`) | Native (`NSComboBox`) | **A** |
| 25 | `ProgressBar` | Full | Native (`PROGRESS_CLASS`) | Native (`GtkProgressBar`) | Native (`NSProgressIndicator`) | **A** |
| 26 | `DataList` | Full | Native (`LISTBOX`) | Native (`GtkListBox`) | Native (`NSTableView`) | **A** |
| 27 | `DataGrid` | Full | Native (`NativeGuiDataGrid` Cell Grid) | Native (`DrawingArea` Grid) | Native (`NSTableView` Grid) | **A** |
| 28 | `Canvas` | Full | Native (GDI) | Native (Cairo Surface) | Native (`NativeGuiCanvasView`) | **A** |
| 29 | `ColorDialog` | Full | Native (`ChooseColorW`) | Native (`gtk::ColorDialog`) | Native (`NSColorPanel`) | **A** |
| 30 | `FontDialog` | Full | Native (`ChooseFontW`) | Native (`gtk::FontDialog`) | Native (`NSFontPanel` / `NSFontManager`) | **A** |
| 31 | `Toolbar` | Full | Native (`TOOLBARCLASSNAME`) | Native (`GtkBox` Button Strip) | Native (`NSToolbar`) | **A** |
| 32 | `Calendar` | Full | Native (`SysMonthCal32`) | Native (`GtkCalendar`) | Native (`NSDatePicker` ClockCal) | **A** |
| 33 | `RichText` | Full | Native (`RichEdit50W`) | Native (`GtkTextView` Runs/Images) | Native (`NSTextView` Runs/Delegate) | **A** |
| 34 | `MultiSelect` | Full | Native (`LISTBOX` `LBS_MULTIPLESEL`) | Native (`GtkListBox` Multiple) | Native (`NSTableView` Multi-Select) | **A** |

*Note on `VulkanCanvas` and `MetalCanvas`*: Per library policy (`CAP-026`, `RBE-004`), platform-exclusive GPU surface kinds return structured `GuiError::UnsupportedCapability` errors (`"vulkan_surface"` on Cocoa; `"metal_surface"` on Win32 and GTK4) rather than panicking or silently failing. `ColorDialog` and `FontDialog` implement native OS pickers across all three desktop backends (Win32 `ChooseColorW` documents an explicit `color_dialog_alpha` capability limit).

---

## 3. SemVer & Public API Stability Audit

### 3.1 Interface Contracts
- **`Ui<B: Backend>` Manager**: All widget operations route through `Ui`, enforcing consistent property validation, widget lifetime rules, and event dispatch before reaching backend adapters.
- **`Backend` Trait Invariants**: Backends implement the engine trait in `crates/native-gui-core/src/ui.rs`. Additive capabilities are provided with default trait methods returning typed error variants, guaranteeing that external backend implementations do not suffer breaking build failures on minor updates.
- **`WidgetSpec` Builder Ergonomics**: Flat specification (`WidgetSpec::new(id, kind)` / `Ui::create_with(kind, |spec| ...)`) with chainable `.with_*` helpers and deterministic defaults across platforms.
- **Zero-Unsafe Application Boundary**: Downstream consumer applications require zero `unsafe` blocks for GUI logic (`unsafe` in `apps/native-gui-examples` is restricted to direct Vulkan/Metal GPU rendering demos and OS-specific helper modules). All native Win32 message pumps, GTK GLib main loops, and AppKit run loops are encapsulated inside `app::run()`.

### 3.2 Property & Event Model Integrity
- **Property Dispatch**: `WidgetProperty` defines 61 kind-restricted property variants validated against all 34 `WidgetKind` variants (`WidgetKind::ALL_KINDS`) with checkable `supports(kind)` predicates.
- **Event Hygiene**: Programmatic updates (`set_*`) suppress feedback echoes (`echo_suppression`), ensuring event loops report genuine user interactions.

---

## 4. Verification & Platform Posture

| Matrix Cell | Focus | Tooling / Runtime | Gate Criteria | Platform / CI Posture |
|---|---|---|---|---|
| `MATRIX-001` / `004` / `006` | L0–L2 Mock & Core Tests | Cargo Test / Nextest (`MockBackend`) | 100% pass across all 34 kinds | **Live** on Linux, Windows, macOS runners |
| `MATRIX-002` | GTK4 (X11) L0–L4 | Cargo + `xvfb-run` + Capture Scripts | Clean build, E2E + AT-SPI + 75/76 gallery | **Live** on Linux runner (off-host on macOS/Windows: `compile-only`) |
| `MATRIX-005` | Win32 L0–L3 | Cargo + PowerShell Native Runner | Clean build, examples smoke + 75/76 gallery | **Live** on Windows runner (off-host on macOS/Linux: `compile-only`) |
| `MATRIX-007` | Cocoa L0–L2 (CI) + L0–L3 (macOS Host) | Cargo + `objc2` `0.6.4+` + AppKit Contracts & Smokes | Unit/feature slices, `cocoa_contracts`, 5 smokes, 75/76 Retina captures | **Live** on Apple Silicon macOS (CI job runs L0–L2 headless) |
| Web / TUI | WASM DOM & Cell-Grid Lanes | `native-gui-web` / `native-gui-tui` | Host contracts + wasm32 check + 76/76 gallery | TUI host-runnable everywhere; Web browser capture requires Firefox + BiDi |

*Platform scope note (per [Agent Verification Contract](../guides/agent-verification-contract.md))*: Native runtime execution and screenshot verification only apply on the matching host OS (`ubuntu-latest`/Linux for GTK4 X11, `windows-latest` for Win32, Apple Silicon macOS for Cocoa/AppKit). On non-native hosts, sibling desktop backends are checked via cross-target compilation (`compile-only`) only.

---

## 5. Security, SBOM & Licensing Audit

- **License**: Licensed under the MIT License (`LICENSE`).
- **Dependencies**: Minimal workspace dependency footprint:
  - **Core (`native-gui-core`)**: Zero default third-party runtime dependencies (`crates/native-gui-core/Cargo.toml`). Both `serde`/`serde_json` and `raw-window-handle` (`0.6`) are strictly optional opt-in features excluded from `default`/`full`.
  - **Layout Engine**: Repository-owned pure-Rust flexbox, grid, and box-sizing engine in `crates/native-gui-core/src/layout/` (zero external layout dependencies; `B-1100`/`B-1119`).
  - **Images**: Core carries zero image decoder crates (`crates/native-gui-core/src/image_resource.rs` accepts validated RGBA8 pixel buffers). Pure-Rust raster decoding (`image` `0.25.10`) is scoped strictly to `apps/native-gui-examples/Cargo.toml`.
  - **Platform FFI**: `windows` / `windows-core` `0.62.2` (`native-gui-win32`), `gtk4` / `gdk4-wayland` / `gdk4-x11` `0.11.4+` (`native-gui-gtk`), `objc2` `0.6.4+` / `objc2-foundation` `0.3.2` / `objc2-app-kit` `0.3.2` (`native-gui-cocoa`), and `wasm-bindgen` / `js-sys` / `web-sys` (`native-gui-web`). `native-gui-tui` uses local workspace leaf crates only.
- **Memory Safety**: No raw pointers or OS handles leak across the public safe API barrier (optional `raw-window-handle` interop is feature-gated in `crates/native-gui-core/src/window_handle.rs` with documented safety invariants). Subtree reparenting and teardown execute in linear $O(N)$ time with deterministic handle deallocation. Every `unsafe` block and `unsafe impl` in the native desktop backends carries a checked `SAFETY:` comment (`scripts/check_safety_comments.py`).

---

## 6. Documentation & Developer Experience Posture

- **Architecture & Widget Specifications**: Maintained in `docs/reference/architecture.md` and `docs/reference/widget-reference.md` covering architecture, internals, and widget contracts.
- **Developer Recipes**: Task-oriented guides in `docs/guides/` covering bootstrapping, event routing, dialogs, theming, embedding, and window state persistence.
- **Claim-to-Evidence Ledger**: Strict verification mapping in `docs/quality/claim-evidence-ledger.md` validated by `scripts/check_claims.py`.

---

## 7. v1.0.0 Release Gate Sign-Off Criteria

Before tagging the final `v1.0.0` release commit and publishing to crates.io, the following gates must be confirmed:

- [x] All 34 `WidgetKind` variants (`ALL_KINDS`) pass headless mock functional round-trip tests (`crates/native-gui/tests/functional_flow.rs`).
- [x] Strict 8-cell backlog table hygiene maintained (`scripts/check_backlog.py`).
- [x] Claim-to-evidence ledger verified without open items for supported claims (`scripts/check_claims.py`).
- [x] Documentation UTF-8 hygiene and MSRV/path drift verified (`scripts/check_mojibake.py`, `scripts/check_doc_drift.py`).
- [x] Workspace crates pinned to `1.0.0` in `Cargo.toml` with package allowlist parity (`scripts/check_package_allowlist.py`).
- [x] Pre-publish `docs.rs` / `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` clean across all 10 publishable crates (`B-1730`, `B-1731`).
- [x] macOS parity/showcase repairs and baseline re-blessing (`B-1735`–`B-1738`).
- [ ] Final dated `1.0.0` release entry in `CHANGELOG.md` and final pre-publish scan (`scripts/go_live_status.py`).

**Audit Conclusion**: The library architecture, dependency minimization (`native-gui-core` zero default dependencies, owned layout engine), and desktop/Web/TUI backends meet the v1.0.0 design targets; `B-1730`–`B-1738` (including CI triggers `B-1734`) are closed, leaving only the final dated `CHANGELOG.md` release entry and live publish sequence.
