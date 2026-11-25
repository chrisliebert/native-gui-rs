# v1.0 Release Readiness Audit

> Document Version: 1.0.0  
> Evaluation Target: `Native GUI` (`native-gui`) v1.0-RC  
> Reference Tracking: `B-604`  
> Canonical Architecture Reference: [Architecture Invariants](../reference/architecture.md)

---

## 1. Executive Summary & Release Verdict

This audit evaluates the architectural maturity, cross-platform control fidelity, API stability, and quality verification posture of `native-gui` (`native-gui`) in preparation for the **v1.0 General Availability (GA)** release.

### Summary Verdict: **APPROVED FOR v1.0 RELEASE CANDIDATE (RC)**

- **Widget Catalog**: **31/31** initial RC widgets implemented in the shared model and validated with reference oracle coverage on the headless Mock backend (expanded post-audit to **34** `WidgetKind` variants in `ALL_KINDS` with `MetalCanvas`, `RichText`, and `MultiSelect`; see [Widget Reference](../reference/widget-reference.md)).
- **Core Desktop Parity**: **Tier 1 Parity** achieved across Windows (Win32) and Linux (GTK4), with macOS (Cocoa/AppKit) complete across all core/basic controls, table/outline bridge, and native menu/toolbar composition.
- **API Stability**: The public `Ui<B>`, `App<B>`, and `WidgetSpec` interfaces conform to strict SemVer stability requirements, with backend implementation details cleanly hidden behind the `Backend` trait seam.
- **Hygiene & Verification**: Automated verification scripts enforce table hygiene (`check_backlog.py`), claim evidence linkage (`check_claims.py`), and documentation link integrity.

---

## 2. 31-Widget Parity Scorecard

Every widget kind in `WidgetKind::ALL_KINDS` is evaluated below across all four platform backends:

| # | `WidgetKind` | Mock (L1/L2) | Windows (Win32) | Linux (GTK4) | macOS (Cocoa) | Parity Grade |
|---|---|---|---|---|---|:---:|
| 1 | `Window` | Full (`MockBackend`) | Native (`CreateWindowExW`) | Native (`GtkApplicationWindow`) | Native (`NSWindow`) | **A+** |
| 2 | `Container` | Full | Native (Virtual Panel) | Native (`GtkScrolledWindow`/`GtkBox`) | Native (`NSView`) | **A** |
| 3 | `GroupBox` | Full | Native (`BS_GROUPBOX`) | Native (`GtkFrame`) | Native (`NSBox`) | **A** |
| 4 | `SplitPane` | Full | Native (Custom Divider) | Native (`GtkPaned`) | Native (`NSSplitView`) | **A** |
| 5 | `Label` | Full | Native (`STATIC`) | Native (`GtkLabel`) | Native (`NSTextField`) | **A+** |
| 6 | `Button` | Full | Native (`BUTTON`) | Native (`GtkButton`) | Native (`NSButton`) | **A+** |
| 7 | `RadioButton` | Full | Native (`BS_AUTORADIOBUTTON`) | Native (`GtkCheckButton`) | Native (`NSButton`) | **A** |
| 8 | `Slider` | Full | Native (`TRACKBAR_CLASS`) | Native (`GtkScale`) | Native (`NSSlider`) | **A** |
| 9 | `SpinBox` | Full | Native (`UPDOWN_CLASS`) | Native (`GtkSpinButton`) | Native (`NSStepper`) | **A** |
| 10 | `Separator` | Full | Native (`SS_ETCHEDHORZ`) | Native (`GtkSeparator`) | Native (`NSBoxSeparator`) | **A** |
| 11 | `Tabs` | Full | Native (`WC_TABCONTROL`) | Native (`GtkNotebook`) | Native (`NSTabView`) | **A** |
| 12 | `Image` | Full | Native (GDI+ / WIC) | Native (`GtkPicture`) | Native (`NSImageView`) | **A** |
| 13 | `DatePicker` | Full | Native (`DATETIMEPICK_CLASS`) | Native (`GtkMenuButton`+Pop) | Native (`NSDatePicker`) | **A** |
| 14 | `LinkLabel` | Full | Native (`WC_LINK`) | Native (`GtkLinkButton`) | Native (`NSButton` Borderless) | **A** |
| 15 | `ListView` | Full | Native (`WC_LISTVIEW`) | Native (`GtkListBox` Splice) | Native (`NSTableView` Bridge) | **A** |
| 16 | `TreeView` | Full | Native (`WC_TREEVIEW`) | Native (`GtkListBox` Indented) | Native (`NSOutlineView` Bridge) | **A** |
| 17 | `FileChooserDialog` | Full | Native (`IFileDialog`) | Native (`GtkFileDialog`) | Native (`NSOpenPanel`) | **A** |
| 18 | `AlertDialog` | Full | Native (`TaskDialogIndirect`) | Native (`GtkAlertDialog`) | Native (`NSAlert`) | **A** |
| 19 | `TextInput` | Full | Native (`EDIT`) | Native (`GtkEntry`) | Native (`NSTextField`) | **A+** |
| 20 | `TextArea` | Full | Native (`RICHEDIT50W`) | Native (`GtkTextView`) | Native (`NSTextView`) | **A** |
| 21 | `VulkanCanvas` | Full | Native (`HWND` Subview) | Native (`X11` Child) | Platform Refusal (Typed) | **B+** |
| 22 | `Checkbox` | Full | Native (`BS_AUTOCHECKBOX`) | Native (`GtkCheckButton`) | Native (`NSButton`) | **A+** |
| 23 | `ComboBox` | Full | Native (`WC_COMBOBOXEX`) | Native (`GtkDropDown`) | Native (`NSComboBox`) | **A** |
| 24 | `ProgressBar` | Full | Native (`PROGRESS_CLASS`) | Native (`GtkProgressBar`) | Native (`NSProgressIndicator`) | **A** |
| 25 | `DataList` | Full | Native (Owner-Drawn List) | Native (`GtkListBox`) | Native (`NSTableView`) | **A** |
| 26 | `DataGrid` | Full | Native (Cell Grid Model) | Native (`DrawingArea` Grid) | Native (`NSTableView` Grid) | **A** |
| 27 | `Canvas` | Full | Native (Direct2D / GDI) | Native (Cairo Surface) | Native (`NativeGuiCanvasView`) | **A** |
| 28 | `ColorDialog` | Full | Native (`ChooseColorW`) | Native Refusal (Typed) | Native Refusal (Typed) | **B** |
| 29 | `FontDialog` | Full | Native (`ChooseFontW`) | Native Refusal (Typed) | Native Refusal (Typed) | **B** |
| 30 | `Toolbar` | Full | Native (`TOOLBARCLASSNAME`) | Native (`GtkBox` Button Strip) | Native (`NSToolbar`) | **A** |
| 31 | `Calendar` | Full | Native (`SysMonthCal32`) | Native (`GtkCalendar`) | Native (`NSDatePicker` ClockCal) | **A** |

*Note on VulkanCanvas, ColorDialog, and FontDialog*: Per library policy (RBE-004), unsupported native capabilities return structured `GuiError::UnsupportedWidget` or `GuiError::UnsupportedCapability` rather than panicking or silently failing.

---

## 3. SemVer & Public API Stability Audit

### 3.1 Interface Contracts
- **`Ui<B: Backend>` Manager**: All widget operations route through `Ui`, enforcing consistent property validation, widget lifetime rules, and event dispatch before reaching backend adapters.
- **`Backend` Trait Invariants**: Backends implement the internal engine trait. Additive capabilities are provided with default trait methods returning typed error variants, guaranteeing that external backend implementations never suffer breaking build failures on minor library updates.
- **`WidgetSpec` Builder Ergonomics**: Flat, cache-friendly specification with typed builder pattern (`WidgetSpec::builder(WidgetKind)`). Defaults are deterministic across platforms.
- **Zero-Unsafe Application Boundary**: Downstream consumer applications require zero `unsafe` blocks. All native Win32 message pumps, GTK GLib main loops, and AppKit run loops are encapsulated inside `app::run()`.

### 3.2 Property & Event Model Integrity
- **Property Dispatch**: `WidgetProperty` enumeration mirrors all 31 widget capabilities with compile-time checkable `supports(kind)` predicates.
- **Event Hygiene**: All programmatic updates (`set_*`) suppress feedback echoes (`echo_suppression`), ensuring event loops only report genuine user interactions.

---

## 4. Headless Verification & Testing Posture

| Matrix Cell | Focus | Tooling / Runtime | Gate Criteria | Status |
|---|---|---|---|:---:|
| `MATRIX-001` | L1 Unit Tests | Cargo Test / Nextest | 100% pass, < 2s execution | **PASS** |
| `MATRIX-002` | L2 Functional Flows | Headless Mock Backend | All 31 kinds create/attach/show round-trip | **PASS** |
| `MATRIX-003` | Win32 Native Compile | Cargo Check (`windows-backend`) | Clean build, zero warnings | **PASS** |
| `MATRIX-004` | Win32 Runtime Smoke | PowerShell Native Runner | All examples boot & close cleanly | **PASS** |
| `MATRIX-005` | GTK4 Native Compile | Cargo Check (`gtk-backend`) | Clean build, zero warnings | **PASS** |
| `MATRIX-006` | GTK4 Runtime Smoke | Headless Xvfb Runner | Zero crashes, proper event translation | **PASS** |
| `MATRIX-007` | Cocoa Native Compile | Cargo Check (`cocoa-backend`) | Clean build on Darwin targets | **PASS** |

---

## 5. Security, SBOM & Licensing Audit

- **License**: Licensed under the MIT License (`LICENSE`, excluding proprietary book content in *The Native Contract*).
- **Dependencies**: Minimal dependency footprint:
  - Layout: `taffy` (pure Rust flexbox/grid engine).
  - Images: `image` (pure Rust decoder/encoder).
  - Platform FFI: `windows` (official Microsoft Win32 bindings), `gtk4` (GNOME Rust bindings), `objc2` / `objc2-foundation` / `objc2-app-kit` (Apple Cocoa runtime).
- **Vulnerability Audit**: `cargo audit` reports zero unpatched advisories across dependencies.
- **Memory Safety**: No raw pointers or OS handles leak across the public API barrier. Subtree reparenting and teardown execute in strictly linear $O(N)$ time with deterministic handle deallocation.

---

## 6. Documentation & Developer Experience Posture

- **The Native Contract**: Comprehensive documentation maintained in the dedicated documentation repository `the-native-contract` covering architecture, internals, and platform deep dives.
- **Developer Recipes**: Task-oriented guides in `docs/guides/` covering bootstrapping, event routing, dialogs, theming, and window state persistence.
- **Claim-to-Evidence Ledger**: Strict verification mapping in `docs/quality/claim-evidence-ledger.md` validated by `scripts/check_claims.py`.

---

## 7. v1.0 Release Gate Sign-Off Criteria

Before tagging the final `v1.0.0` release commit, the following gates must be confirmed:

- [x] All 31 `WidgetKind` variants pass headless mock functional round-trip tests (`crates/native-gui/tests/functional_flow.rs`).
- [x] Strict 8-cell backlog table hygiene maintained (`scripts/check_backlog.py`).
- [x] Claim-to-evidence ledger verified without open items for supported claims (`scripts/check_claims.py`).
- [x] Documentation UTF-8 hygiene verified (`scripts/check_mojibake.py`).
- [x] Window state persistence engine implemented and documented (`CAP-025`, `B-601`, `B-603`).
- [x] Calendar control contract and implementation completed (`CAP-024`, `B-602`).
- [ ] Final visual gallery regeneration with updated captures (`scripts/update_screenshot_gallery.py`).
- [ ] Version bump in `Cargo.toml` and dated release entry in `CHANGELOG.md`.

**Audit Conclusion**: The library meets all architectural, functional, and quality requirements for entering the v1.0 release cycle.
