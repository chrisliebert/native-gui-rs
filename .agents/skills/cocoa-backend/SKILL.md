---
name: cocoa-backend
description: 'Develop, extend, or port the macOS (Cocoa/AppKit) backend of Native GUI. Use for any macOS backend work: implementing the `Backend` trait in `crates/native-gui-cocoa/src/lib.rs`, mapping `WidgetKind` to AppKit controls (NSWindow, NSButton, NSTextField, NSTextView, NSTableView, NSAlert, NSOpenPanel…), wiring AppKit target-action/delegate callbacks into `UiEvent`, the `cocoa` feature, migrating from deprecated `cocoa`/`objc` to `objc2`/`objc2-app-kit`, the `platform_backend.rs` macOS arm, macOS parity gaps, MATRIX-007, the screenshot/capture lane (B-440…B-448), and backlog items B-150/B-152/B-200/B-392/B-443.'
argument-hint: '[widget or slice, e.g. "Window+Button+TextInput core slice" or "DataGrid"]'
---

# macOS (Cocoa) Backend Development

Builds out the `cocoa-backend` so it reaches parity with Mock, GTK4, and Win32. Mock first, then native parity (see `add-widget` skill for the shared widget workflow); this skill covers everything macOS-specific.

## Source of truth

- `docs/platforms/macos.md` — the single macOS/Cocoa document: requirements (GH-005),
  detailed design and `WidgetKind` → AppKit table, test plan, contributor
  runbook, and bounty.
- `prd.md` (GH-005, M1) and `docs/backlog.md` (COCOA items B-178…B-181 under epic B-150; B-152 contributor guide).
- `docs/quality/testing-matrix.md` — `MATRIX-007` Cocoa cell (CI-only, currently L0 compile).
- `docs/backlog.md` is the only source for active/claimable rows; completed rows and dispatch history belong to `docs/archive/backlog-archive.md`. Never claim an archived ID. If the archive is missing or empty while the active backlog says history was moved there, report the mismatch instead of inferring status.

Use [macos-dev](../macos-dev/SKILL.md) to select the live priority. ObjC2 modernization is the first strategic Cocoa item after any active P0 blocker; the deprecated-warning suppression described below is not a migration.

## Historical implementation snapshot (verified 2026-09-18; revalidate before work)

| Item | State |
|---|---|
| `crates/native-gui-cocoa/src/lib.rs` | **`MacosBackend` implements `Backend`** (B-178/B-179/B-190/B-191/B-200, 2026-09-12): real `NSWindow`/`NSButton`/`NSTextField` mapping for Window/Container/Button/Label/TextInput/Checkbox/RadioButton, the basic-control catalog (Slider/SpinBox/Separator/GroupBox/ProgressBar/TextArea/ComboBox/Tabs/Image/DatePicker/LinkLabel), the dialog/canvas catalog (SplitPane → `NSSplitView` with `set_container_direction`; FileChooserDialog → `NSOpenPanel` → `SelectionChanged`; AlertDialog → `NSAlert` by level; Canvas → `NativeGuiCanvasView` `drawRect:` replaying `CanvasScene` with `isFlipped`; layer-backed `set_background_color`; VulkanCanvas → structured `UnsupportedWidget`), the collection bridge (ListView/DataList/DataGrid → `NSTableView`, TreeView → `NSOutlineView`; item/rows/model/tree setters, selection and activation events, row drag/drop; frozen grid columns and cell-range selection are typed `UnsupportedCapability` — B-200, awaiting the live macOS smoke), lifecycle, coordinates, `data_dir`, the AppKit event pump, native event translation (runtime-declared ObjC target/delegate classes + main-thread event queue), the `NSMenu` app menu bar with shortcut parsing, `NSAlert` confirm dialogs, and the `NSPasteboard` clipboard. Context menus remain B-189, and `Toolbar` returns a structured `UnsupportedWidget("toolbar")` until B-392. Module-scoped `#![allow(deprecated)]`; clippy lane green (B-177). |
| `Cargo.toml` | `cocoa = "0.26.1"` + `objc = "0.2"` under `[target.'cfg(target_os = "macos")'.dependencies]`, **both optional and enabled by `cocoa-backend = ["dep:cocoa", "dep:objc"]`** — both crates are deprecated upstream ("use the objc2-app-kit crate instead"); migration decision tracked as B-177. |
| `crates/native-gui/src/lib.rs` | `#[cfg(all(target_os = "macos", feature = "cocoa"))]` — aligned with the GTK/Win32 gating. |
| `apps/native-gui-examples/examples/common/platform_backend.rs` | **macOS arm present (B-440, 2026-09-17)**: `NativeBackend = MacosBackend`, `make_backend`, and the `Ui::run_until_closed` AppKit pump; 54 example/bin files carry the macOS guard and `gui_paint` has a macOS `main`. Verified on a real Mac: `cargo build --features cocoa --examples` exit 0. |
| Toolchain | `cargo check --target aarch64-apple-darwin --lib/--examples/--tests --features cocoa` **work from Windows/Linux hosts** (type-check only; no linking; examples/tests re-verified 2026-09-18, rustc 1.94.1, after B-452 moved Criterion behind the optional `bench` feature — the old `alloca`/`cc` blocker is gone). |

## Files to touch, in order

1. **`Cargo.toml` — decide the crate stack first.** Options:
   - **Priority:** migrate to `objc2`/`objc2-app-kit`/`objc2-foundation` using the latest mutually compatible stable releases that satisfy the repository MSRV and macOS deployment target. Verify versions and APIs against current upstream docs at execution time; do not copy historical pins. Use generated AppKit bindings, `Retained<T>`, and `MainThreadMarker` to replace the legacy `sel_impl!`/`msg_send!` path.
   - Keep `cocoa`/`objc` only for a documented, evidence-backed migration blocker. B-178/B-177's lint allowances and cfg declaration clear clippy noise; they do not complete the ObjC2 migration. B-177 is historical and must be resolved from the archive, not treated as an active row.
   Record the decision in `docs/backlog.md` / the design doc. Target-gate deps; make the `cocoa` feature enable them via `dep:`.
2. **`crates/native-gui/src/lib.rs`** — done in B-178: gating is `#[cfg(all(target_os = "macos", feature = "cocoa"))]`; keep it aligned with GTK/Win32.
3. **`crates/native-gui-cocoa/src/lib.rs`** — extend the existing `MacosBackend` (B-178: struct, full `Backend` impl, AppKit pump, lifecycle; read the file first). Add the remaining widget arms and `set_*` apply logic, mirroring `Win32Backend` (`crates/native-gui-win32/src/lib.rs`).
4. **`apps/native-gui-examples/examples/common/platform_backend.rs`** — done in B-440: the macOS arm selects `MacosBackend` and drives the AppKit pump via `Ui::run_until_closed`; keep it aligned when the backend API changes.
5. **Widget arms** — one `WidgetKind::X => { ... }` arm in `create_widget`; `set_*` apply logic next to the other backends' implementations (reuse `set_text`, `set_value`, `set_range`, `set_step`, `set_selected_index`, `set_selected_indices`, `set_row_drag`, `set_data_list_items`, `set_data_grid_rows`, `set_tree_items`, `set_image_source`, `set_date_value`, `set_link_url`, `set_checked` — new `Backend` methods only if a capability is genuinely new).
6. **Tests/docs** — the shared test suite is Mock-only; add nothing Mock-specific for Cocoa. Update the Detailed Design section of `docs/platforms/macos.md` when mappings change, and follow `add-widget` for README/`docs/reference/widget-reference.md` parity bookkeeping.

## Implementing the `Backend` trait (`crates/native-gui-core/src/ui.rs`)

Every required method must exist. Use `GuiError::UnsupportedWidget("...")` for kinds not yet mapped — **never a silent no-op** (project rule from the portability manifests). Method groups:

- **Lifecycle/creation:** `create_widget`, `add_child`, `show`, `hide`, `remove`, `set_enabled`, `activate`, `set_size`, `set_position`, `set_tooltip`, `set_background_color`, `set_alert_level`.
- **Widget state:** `set_text`, `set_checked`, `set_value`, `set_range`, `set_step`, `set_selected_index`, `set_selected_indices`, `set_row_drag`, `set_data_list_items`, `set_data_grid_rows`, `set_tree_items`, `set_image_source`, `set_date_value`, `set_link_url`.
- **Menus:** `create_menu`, `add_submenu`, `add_menu_item`, `attach_menu_to_window` (NSMenu + main menu), `attach_context_menu`.
- **Dialogs/clipboard/system:** `show_confirm_dialog` (NSAlert), `set_clipboard_text`/`clipboard_text` (NSPasteboard), `data_dir` (com.apple.finder-style app data dir is fine; match GTK/Win32 semantics).
- **Events:** `poll_event` (drain `pending_events`) and `wait_event` (pump AppKit until an event arrives). Reuse existing `UiEvent` variants (`Clicked`, `Toggled`, `TextChanged`, `SelectionChanged`, `ValueChanged`, `DateChanged`, `LinkActivated`, `WindowResized`, `WindowClosed`, `DialogResponse`, …) — new variants only in `crates/native-gui-core/src/events.rs`, emitted by all native backends.
- **Vulkan:** `draw_demo_cube`/`get_vulkan_canvas_handle` → `UnsupportedWidget` (no Vulkan/Metal path on macOS yet; document it).

## AppKit mapping (design doc + AppKit conventions)

| `WidgetKind` | AppKit control | Event hook |
|---|---|---|
| `Window` | `NSWindow` (+ style mask, title) | delegate `windowShouldClose` → `WindowClosed`; `windowDidResize` → `WindowResized` |
| `Container` | `NSView` (or `NSStackView` for direction) | — |
| `Label` | `NSTextField` non-editable/non-bezeled (`labelWithString:`) | — |
| `Button` | `NSButton` momentary push | target/action → `Clicked` |
| `Checkbox` | `NSButton` `setButtonType: .Switch` | target/action → `Toggled` |
| `RadioButton` | `NSButton` `setButtonType: .Radio` | target/action → `Toggled` (manual exclusivity per group) |
| `Slider` | `NSSlider` (`minValue`/`maxValue`/`doubleValue`) | target/action (continuous) → `ValueChanged` |
| `SpinBox` | `NSTextField` + `NSStepper` pair (no native spinner) | stepper action → `ValueChanged` |
| `Separator` | `NSBox` (`boxType: .Separator`) | — |
| `GroupBox` | `NSBox` with title | — |
| `Tabs` | `NSTabView` + `NSTabViewItem` per tab | delegate `didSelect` → `SelectionChanged` |
| `Image` | `NSImageView` (`NSImage imageWithContentsOfFile:`) | — |
| `DatePicker` | `NSDatePicker` (`datePickerStyle` text-field/stepper) | target/action → `DateChanged` |
| `LinkLabel` | `NSButton` borderless w/ attributed title — or `NSTextField` + `NSWorkspace openURL:` | action → `LinkActivated` |
| `TextInput` | `NSTextField` editable | delegate `controlTextDidChange:` → `TextChanged`; Enter → `TextSubmitted` |
| `TextArea` | `NSTextView` inside `NSScrollView` | delegate `textDidChange:` → `TextChanged` |
| `ComboBox` | `NSComboBox` (`addItemsWithObjectValues:`) | delegate selection change → `SelectionChanged` |
| `ProgressBar` | `NSProgressIndicator` (determinate) | — |
| `ListView` | `NSTableView` (single column) in `NSScrollView` | selection delegate → `SelectionChanged` |
| `TreeView` | `NSOutlineView` in `NSScrollView` | selection delegate → `SelectionChanged` |
| `DataList` | `NSTableView` single column (or `NSCollectionView`) | selection → `SelectionChanged` |
| `DataGrid` | `NSTableView` multi-column (`NSTableColumn` per column) | selection delegate → `SelectionChanged` / `Activated` (whole-row; cell-range selection is a typed `UnsupportedCapability`) |
| `SplitPane` | `NSSplitView` | — |
| `FileChooserDialog` | `NSOpenPanel` / `NSSavePanel` (`runModal`) | result path event, consistent with GTK/Win32 |
| `AlertDialog` | `NSAlert` (`runModal` / sheet) | button index → `DialogResponse` |
| `VulkanCanvas`, `Canvas` | not supported — `UnsupportedWidget` until a Metal/custom-`NSView` plan exists | — |

**Check `crates/native-gui-gtk/src/lib.rs` / `crates/native-gui-win32/src/lib.rs` arms for each kind before porting** — they define the capability envelope (e.g. which kinds support selection, drag, editing). Port to the same envelope, not beyond it.

## AppKit integration rules (verified against the stub's failures)

- **Main thread.** All AppKit calls from the main thread. `NSApplication::sharedApplication(mtm)` with `MainThreadMarker::new().expect(...)` (objc2) or `NSApp()` (legacy). Set activation policy (`.regular`) and `activate` or windows open behind everything.
- **Event pump.** `poll_event` must be non-blocking: `nextEventMatchingMask:untilDate:distantPast inMode:dequeue:` then `sendEvent:`; queue translated `UiEvent`s in `pending_events`. `wait_event` pumps until the queue is non-empty. `run()` = `NSApplication::run` for example `run_event_loop`.
- **Callbacks.** Target-action and delegates need Objective-C objects: `objc2::define_class!` (objc2) or `objc::declare::ClassDecl` (legacy). Store a pointer back to the backend's event queue (e.g. `Rc<RefCell<VecDeque<UiEvent>>>` or an `Arc` if needed) — never the whole `Ui`.
- **Coordinates.** AppKit origin is bottom-left. Translate the library's top-left coordinates: `y_bottom = parent_height - y - height`, or use a flipped custom `NSView`. Positions are relative to the parent's bounds.
- **Memory.** `alloc`/`init` returns +1 retained (legacy: balance with `autorelease`/`release`; objc2: `Retained<T>`). Keep owned references in the backend table; don't drop the window's owner.
- **Native look & cross-platform visual inspection.** Set `bezelStyle` on buttons, `NSButton` types per mapping table — bare `NSButton` fails the "native control" product requirement. Compare macOS captures against Win32/GTK captures: preserve true platform differences (macOS pill styling, SF Pro baseline, traffic lights), but aggressively identify and fix AppKit layout glitches (e.g., sliced font descenders due to insufficient intrinsic height, inverted Y coordinates from missing `isFlipped`, or `clipView.bounds` coordinate desync).

## Verification

Full lane in the `macos-verify` skill. Minimum for any change here:

```
rustup target add aarch64-apple-darwin
cargo check --target aarch64-apple-darwin --lib --features cocoa   # works off-Mac
cargo test && cargo check --examples          # host Mock regression
```

The examples and tests cross-checks (`cargo check --target aarch64-apple-darwin
--examples/--tests --features cocoa`) now run off-Mac as well (B-452
resolved 2026-09-18: Criterion lives behind the optional `bench` feature, so the
target graphs no longer pull `alloca`/`cc`). Runtime behavior and screenshots
are Mac-only regardless (MATRIX-007 runs the headless unit/bridge suite in CI,
B-463; live windows, events, and screenshots stay Mac-only).

## Next macOS session (prepared 2026-09-18)

Use [macos-dev](../macos-dev/SKILL.md) for the live task order. The B-xxx
sequence in the 2026-09-18 runbook snapshot below is historical, not a current
queue: select only from open rows in `docs/backlog.md`, and use
`docs/archive/backlog-archive.md` for completed history. Resolve a live P0
blocker first; otherwise prioritize the focused ObjC2 migration before new
Cocoa parity work. Keep the migration separate from runtime smoke and screenshot
items. Re-check current crate releases and APIs at the start of that task; do not
reuse old version recommendations.

After migration, establish a fresh baseline and follow the acceptance steps of
the highest-priority eligible active Cocoa row. The capture script remains
window-scoped; use `scripts/crop_macos_screenshots.py` only to audit legacy
captures, never to crop a fresh capture.

## Known pitfalls

- **Deprecation wall:** the legacy `cocoa`/`objc` stack emits deprecation diagnostics that become errors in `-D warnings` lanes. `macos_cocoa.rs` scopes `#![allow(deprecated)]` (B-178) and `Cargo.toml` declares the upstream `cargo-clippy` cfg value via `[lints.rust.unexpected_cfgs]` (B-177), so `cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa -- -D warnings` passes as of 2026-09-12. Re-run that lane after adding/removing dependencies or lints.
- **Event bridge:** button/menu callbacks go through runtime-declared ObjC classes (`NativeGuiActionTarget`, `NativeGuiWindowDelegate`) whose ivars carry `WidgetId`/`MenuId` values; they push `UiEvent`s into a `thread_local` queue drained by `pump_native_events`. AppKit stores targets/delegates weakly — retain them in `NativeWidget::event_object`/`menu_item_targets` and release on `remove`/drop. Keep callbacks on the main thread.
- Module gating changed in B-178: it now requires `cocoa`, so default-feature macOS builds no longer compile it (matching GTK/Win32 and AGENTS.md's "no backend enabled by default" rule). The `mock-macos` cell still passes; use `--features cocoa` for the `cocoa-macos` target lanes.
- `sel_impl` import in the stub is an `objc` 0.2 macro workaround; unnecessary after objc2 migration.
- Don't put `#[cfg(target_os = "macos")]` workarounds in `apps/native-gui-examples/examples/` — platform work belongs in the library (`AGENTS.md`).
- **Capture lane:** never commit a full-desktop grab. The hardened capture script validates each PNG against the window bounds and deletes mismatches (B-446/B-448); new captures are window-only — do not crop them. Legacy desktop assets are repaired with `scripts/crop_macos_screenshots.py`.
- **Toolbar:** Cocoa `WidgetKind::Toolbar` intentionally returns `UnsupportedWidget("toolbar")` until B-392; the toolbar example surfacing that refusal is correct behavior.
