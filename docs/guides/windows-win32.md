# Windows (Win32) Backend

Everything about the Windows backend in one place: what it does, how it maps
the shared widgets onto Win32 and Common Controls, how it is tested, and how
to work on it on a Windows machine.

## Requirements

The shared v1.0 requirements live in [`docs/prds/prd-core.md`](../prds/prd-core.md).
This page covers the Win32 backend specifically.

- A Windows host (the `windows-backend` feature links `user32`, `gdi32` and
  `comctl32`; it will not build on Linux or macOS).
- A stable Rust toolchain. The examples embed a Common Controls v6 manifest
  through `build.rs`, which turns on modern visual styles and Per-Monitor V2
  DPI awareness.
- No extra runtime to install for ordinary widgets. The system libraries that
  ship with Windows are enough. The opt-in `webview` feature also needs the
  Microsoft Edge WebView2 runtime.

## Architecture

The backend lives in `crates/native-gui-win32/`. `Win32Backend` implements
`native_gui_core::ui::Backend` and returns `GuiResult<T>` like the other
backends. It is opt-in behind the `windows-backend` feature (an alias for
`win32`), the same way GTK and Cocoa are gated in `crates/native-gui/src/lib.rs`.
It talks to the OS through `windows-rs`.

At startup it declares Per-Monitor DPI awareness v2
(`SetProcessDpiAwarenessContext`) so Windows does not stretch the window as a
bitmap. Sizes you pass in logical pixels are scaled to the window's DPI before
they reach Win32; sizes that come back are divided by that scale. See
[High-DPI Displays](high-dpi.md) for the full picture.

### Events

A standard Win32 message pump (`PeekMessageW` / `GetMessageW` /
`DispatchMessageW`) drives the loop. `window_proc` turns native messages into
`UiEvent`s: clicks, text changes, menu commands, resize, close, tray callbacks
and DPI changes (`WM_DPICHANGED`).

A close guard on a window intercepts `WM_CLOSE`, emits `CloseRequested` and
leaves the window open. Without a guard the window closes and you get
`WindowClosed`.

### Widget Mapping

| `WidgetKind` | Win32 control |
|---|---|
| `Window` | A top-level window of the backend's registered class |
| `Container` | A child window of that same class |
| `Button`, `Checkbox`, `RadioButton`, `GroupBox` | `BUTTON` (push, check, radio or group-box styles) |
| `Label`, `LinkLabel`, `Image`, `Separator` | `STATIC` |
| `TextInput`, `TextArea` | `EDIT` (`TextArea` is multiline) |
| `RichText` | `RichEdit50W` from `msftedit.dll` when it loads, otherwise `EDIT` |
| `Slider` | `msctls_trackbar32` (`TRACKBAR_CLASS`) |
| `SpinBox` | An `EDIT` buddy plus `msctls_updown32` |
| `ProgressBar` | `msctls_progress32` |
| `ComboBox` | `COMBOBOX` |
| `ListView`, `DataList`, `MultiSelect` | `LISTBOX`; a `ListView` with columns is swapped to report-mode `SysListView32` |
| `TreeView` | `SysTreeView32` (`WC_TREEVIEW`) |
| `Tabs` | `SysTabControl32` |
| `DatePicker` | `SysDateTimePick32` (`DATETIMEPICK_CLASS`) |
| `Calendar` | `SysMonthCal32` (`MONTHCAL_CLASS`) |
| `SplitPane` | A child of the registered class that hosts the two panes and a sash |
| `DataGrid` | `NativeGuiDataGrid`, an owner-drawn class registered by the backend |
| `Toolbar` | `ToolbarWindow32` (`TOOLBARCLASSNAME`) |
| `Canvas` | An owner-drawn child of the registered class that replays a `CanvasScene` |
| `VulkanCanvas` | A `STATIC` host; you create the Vulkan surface from the window handle (see [Vulkan surfaces](vulkan-surface.md)) |
| `FileChooserDialog`, `AlertDialog`, `ColorDialog`, `FontDialog` | A `BUTTON` that runs the matching common dialog and reports the result |

`MetalCanvas` has no Win32 mapping. Creating one returns
`GuiError::UnsupportedWidget`. Use `VulkanCanvas` for a GPU surface on Windows.

`PropertyGrid` is available on this backend behind the `property-grid` feature
(off by default; `advanced-controls` turns it on together with `styled-text`).
`StyledText` is implemented here behind the `styled-text` feature. `WebView` is
a separate opt-in (`webview`) and is described below.

### Menus, Dialogs and Clipboard

Menus are native `HMENU`s. Window menus become the window's menu bar;
shortcuts are parsed into accelerators. Context menus are supported.
`show_confirm_dialog` runs a modal `MessageBoxW`. The clipboard uses the
Win32 clipboard APIs, so copy and paste work with other applications.

### Canvas and GPU

`Canvas` paints the `CanvasScene` primitives (rect, line, text, image) in
logical coordinates and reports pointer events in the same space, which is
how `gui_drawing_board` records strokes. `VulkanCanvas` is a child window
you attach a Vulkan swapchain to through `Ui::vulkan_canvas_handle` (a
`Win32 { hwnd, hinstance }` handle). There is no Metal surface on Windows.

### Layout

Containers use the shared layout engine when a tree opts into it
(`crates/native-gui-core/src/layout`). Otherwise the Win32 `layout_plan`
places children: padding, gap, direction, a GroupBox title inset, cross-axis
fill, and reflow when children change. Hidden widgets are skipped, so a
`hide` frees the slot for siblings. A `(0,0)` position is treated as
unanchored.

### System Tray

The tray uses the shell notification area (`Shell_NotifyIcon`). A hidden host
window receives the callbacks. Left-click or keyboard select emits
`UiEvent::Clicked` for `WidgetId(tray_icon_id)`; a double-click emits
`Activated`. An attached menu is shown on the usual right-click. Tooltips,
visibility, teardown and icon bytes (encoded images or square straight-alpha
RGBA; `None` restores the default) all map across. The code lives in
`crates/native-gui-win32/src/tray.rs`.

### Accessibility

Custom and owner-drawn controls expose UI Automation providers
(`IRawElementProviderSimple`) and, where needed, `IAccessible`, so Narrator
and other screen readers can read names, roles and focus. Ordinary Common
Controls already speak that protocol themselves. The
[screen-reader audit](../screen-reader-audit.md) records what has been checked.

### WebView (Opt-In)

With the `webview` feature, a `WebView` widget hosts the Microsoft Edge
WebView2 engine in the container. The Evergreen runtime on the machine is
used; the backend links the static WebView2 loader, so you do not ship
`WebView2Loader.dll`. The profile folder is
`%LOCALAPPDATA%\<exe name>\WebView2`. If the runtime is missing, creation
fails with a message that tells you to install it. This feature is off by
default.

### Display Scaling

Apps are Per-Monitor DPI aware (v2). When the scale changes, the backend
takes the new size Windows suggests, rebuilds fonts, icons and toolbars, lays
the window out again and emits `DisplayChanged`. Details and test steps are
in [High-DPI Displays](high-dpi.md).

### What Has Been Verified on Windows

- The `win32-windows` job in [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)
  builds and tests the backend on `windows-latest`:
  `cargo nextest run --profile ci --no-default-features --features windows-backend`,
  `cargo test -p native-gui-win32 --lib`, example checks, clippy, and
  `scripts/run_windows_widget_examples.ps1`. That is compile, unit and native
  smoke (the L0–L3 levels in the [testing matrix](../quality/testing-matrix.md)).
- Screenshots are captured on a Windows host with
  `scripts/capture_windows_screenshots.ps1` and recorded in
  `docs/screenshots/manifest.json`. They are not part of the CI job.
- Contract and evidence tests live under `crates/native-gui/tests/` (including
  the Win32 runtime evidence suite) and in `crates/native-gui-win32` itself.

## Test Plan

### 1. Unit Testing

```powershell
cargo test -p native-gui-win32 --lib
cargo nextest run --profile ci --no-default-features --features windows-backend
```

These cover widget creation, setter applicability (supported pairs succeed;
the rest return a typed `UnsupportedWidget` error), message-to-`UiEvent`
translation, and layout math that does not need a visible window.

### 2. Native Smoke

```powershell
cargo test --features windows-backend
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

The script launches the `gui_*` widget examples and checks that they run to
completion. For a single app while you work:

```powershell
cargo run --features windows-backend --example gui_todo_board
cargo run --features windows-backend --example gui_example_browser
```

### 3. CI

The `win32-windows` cell is the Windows lane in CI: it builds, tests, and runs the widget examples. Windows screenshots are captured with `scripts/capture_windows_screenshots.ps1` and committed to the gallery.

## Contributor Runbook

Work through these on a real Windows machine. Record the exact commands and
what each one showed, and keep compile-only results separate from runtime
results.

### Host Setup

- A Windows machine with a stable Rust toolchain and, for the CI-equivalent
  command, `cargo-nextest`. CI runs this lane on `windows-latest`.
- Visual Studio Build Tools or another MSVC linker, which `windows-rs` needs.
- A logged-in graphical session for smoke and screenshots.

```powershell
rustc -vV
cargo nextest --version
```

### Commands to Run in Order

```powershell
git pull --ff-only
git status --short
cargo build --features windows-backend --examples
cargo test --features windows-backend
cargo test -p native-gui-win32 --lib
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

To capture screenshots of selected examples without intending to update the
gallery, pass `-OutputDir` as described in [High-DPI Displays](high-dpi.md)
and restore `docs/screenshot-gallery.md` and `docs/screenshots/manifest.json`
afterwards if you did not mean to change them.

### Failure Triage

- **Missing `comctl32` visual styles or odd DPI:** check that the example's
  manifest is being embedded (`build.rs`) and that the process is Per-Monitor
  V2 aware.
- **`RichText` falls back to a plain `EDIT`:** `msftedit.dll` did not load.
- **WebView creation fails:** the WebView2 runtime is not installed.
- **`MetalCanvas` returns `UnsupportedWidget`:** that is expected on Windows;
  use `VulkanCanvas`.
- **Screenshot differs only in font or scale:** record the display scale
  first; do not loosen assertions until the difference is classified.
