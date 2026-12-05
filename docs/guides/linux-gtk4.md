# Linux (GTK4) Backend

Everything about the Linux backend in one place: what it does, how it maps
the shared widgets onto GTK4, how it is tested, and how to work on it on a
Linux machine.

## Requirements

The shared v1.0 requirements live in [`docs/prds/prd-core.md`](../prds/prd-core.md).
This page covers the GTK4 backend specifically.

- A Linux host with GTK 4. The `gtk-backend` feature talks to GTK4 through
  `gtk4-rs`. It will not build without the GTK 4 development headers and
  `pkg-config`. [CONTRIBUTING.md](../../CONTRIBUTING.md) asks for GTK 4.14 or
  newer to compile.
- On Ubuntu or Debian, the packages below are enough to build, run the
  headless review scripts and capture screenshots:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libgtk-4-dev \
  libx11-dev libxtst-dev xvfb xauth xdotool imagemagick
```

  Other distributions need the equivalent packages. To run a built app you
  need the GTK 4 runtime (`libgtk-4-1` on Debian and Ubuntu); GNOME desktops
  usually have it already.
- The opt-in `webview` feature also needs WebKitGTK 6 (`libwebkitgtk-6.0-dev`
  to compile, and the matching runtime package to run).
- GDK talks to both Wayland and X11. CI and the headless scripts use X11
  through Xvfb so display and capture stay deterministic. Wayland is not
  part of the CI job.

## Architecture

The backend lives in `crates/native-gui-gtk/`. `GtkBackend` implements
`native_gui_core::ui::Backend` and returns `GuiResult<T>` like the other
backends. It is opt-in behind the `gtk-backend` feature (an alias for `gtk`).

Windows are `gtk::ApplicationWindow`s. The GTK application run loop is the
event loop: widget signals and event controllers are translated into
`UiEvent`s, and `poll_event` / `wait_event` drain that queue.

A close guard intercepts the close request, emits `CloseRequested` and leaves
the window open. Without a guard the window closes and you get `WindowClosed`.

### Widget Mapping

| `WidgetKind` | GTK 4 widget |
|---|---|
| `Window` | `gtk::ApplicationWindow` |
| `Container` | A `gtk::ScrolledWindow` over a `gtk::Box` (`NativeContainer`); a `GroupBox` adds a `gtk::Frame` |
| `Button` | `gtk::Button` |
| `Label` | `gtk::Label` |
| `TextInput` | `gtk::Entry` |
| `TextArea`, `RichText` | A scrolled text view (`NativeTextArea`) |
| `Checkbox`, `RadioButton` | `gtk::CheckButton` (radio buttons are grouped) |
| `Slider` | `gtk::Scale` |
| `SpinBox` | `gtk::SpinButton` |
| `ProgressBar` | `gtk::ProgressBar` |
| `ComboBox` | `gtk::DropDown` |
| `MultiSelect` | `gtk::ListBox` |
| `Separator` | `gtk::Separator` |
| `GroupBox` | A container with a frame and title |
| `Tabs` | `gtk::Notebook` |
| `Image` | `gtk::Picture` |
| `LinkLabel` | `gtk::LinkButton` |
| `DatePicker` | A `gtk::MenuButton` that shows a `gtk::Calendar` |
| `Calendar` | `gtk::Calendar` |
| `ListView`, `DataList`, `TreeView` | The backend's list widget (`NativeDataList`) |
| `DataGrid` | The backend's grid widget (`NativeDataGrid`) |
| `SplitPane` | `gtk::Paned`; `set_container_direction` sets the orientation |
| `Toolbar` | A box of tool buttons (`NativeToolbar`) |
| `Canvas` | `gtk::DrawingArea` that replays a `CanvasScene` |
| `VulkanCanvas` | A `DrawingArea` that holds a Vulkan surface (see [Vulkan surfaces](vulkan-surface.md)) |
| `FileChooserDialog`, `AlertDialog`, `ColorDialog`, `FontDialog` | A `gtk::Button` that runs the matching GTK dialog and reports the result |

`MetalCanvas` has no GTK mapping. Creating one returns
`GuiError::UnsupportedWidget`. Use `VulkanCanvas` for a GPU surface on Linux.

`PropertyGrid` is available on this backend behind the `property-grid` feature
(off by default). `WebView` is a separate opt-in, described below.

### Menus, Dialogs and Clipboard

Menus use `gio::Menu` models attached to the window. Shortcuts become GTK
accelerators. `show_confirm_dialog` runs a modal GTK message dialog. The
clipboard uses the GTK clipboard, so copy and paste work with other
applications.

### Canvas and GPU

`Canvas` draws the scene in a `DrawingArea` in logical coordinates and reports
pointer events in the same space. `VulkanCanvas` is a host surface; on Wayland
the handle is a `wl_surface` / `wl_display`, and on X11 it is a Window /
Display pointer, as described in [Vulkan surfaces](vulkan-surface.md). There
is no Metal surface on Linux.

### Layout

GTK already lays out boxes, panes and notebooks. When a tree opts into the
shared layout engine (`crates/native-gui-core/src/layout`), the computed
frames win. Padding, gap, direction, wrapping and hide/show follow the same
shared rules as the other backends so an app does not have to special-case
Linux.

### System Tray

The tray is a StatusNotifierItem. An attached menu is shown by the host
shell; clicks and menu commands arrive as `UiEvent`s. Tooltips, visibility,
teardown and icon images map across. This needs a desktop that implements
the StatusNotifierItem protocol (typical GNOME, KDE and many others).

### Accessibility

Widgets are GTK `Accessible` objects. The backend sets accessible names and
relations (`LabelledBy`, announcements) so Orca and other AT-SPI clients can
read them. `scripts/dump_gtk_atspi_tree.py` walks the AT-SPI tree of a
running app. The [screen-reader audit](../screen-reader-audit.md) records what
has been checked with Orca.

### WebView (Opt-In)

With the `webview` feature, a `WebView` widget is a WebKitGTK 6
`WebKitWebView` filling the host container. The library is loaded dynamically;
you need `libwebkitgtk-6.0-dev` to compile and the runtime package to run.
This feature is off by default.

### Display Scaling

GTK works in logical pixels and draws text, icons and canvas scenes at the
monitor's scale. When GTK reports that a window's scale changed, the backend
emits `DisplayChanged`. On X11, GTK scales by whole numbers only (1x or 2x,
often set with `GDK_SCALE`). On Wayland, fractional scales come from the
compositor. See [High-DPI Displays](high-dpi.md).

### What Has Been Verified on Linux

- The `gtk-ubuntu` job in [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml)
  builds and tests the backend on `ubuntu-latest` under Xvfb:
  `cargo nextest run` with `gtk-backend,e2e`, GTK contract tests, the headless
  example script `scripts/run_widget_examples_headless.sh`, screenshot
  capture and manifest verification. That is compile through screenshots
  (the L0–L4 levels in the [testing matrix](../quality/testing-matrix.md)),
  all on X11. Wayland is not run in CI.
- You can run the same smoke under Xvfb locally, or on a real desktop session
  (X11 or Wayland) with `cargo run --features gtk-backend --example …`.

## Test Plan

### 1. Unit and Contract Tests

```bash
pkg-config --modversion gtk4
cargo test --no-default-features --features gtk-backend,e2e
```

On a machine without a display, wrap the command in `xvfb-run -a`.

### 2. Native Smoke and Screenshots

```bash
bash scripts/run_widget_examples_headless.sh
# or, on a desktop session:
cargo run --features gtk-backend --example gui_todo_board
cargo run --features gtk-backend --example gui_example_browser
```

Headless screenshot capture (used by CI):

```bash
bash scripts/capture_gui_widget_screenshots.sh
bash scripts/verify_screenshot_manifest.sh
```

### 3. CI

The `gtk-ubuntu` cell is the Linux lane in CI. It installs `libgtk-4-dev`,
`libx11-dev`, `libxtst-dev`, `xvfb`, `xdotool` and ImageMagick, then runs the
commands above under Xvfb.

## Contributor Runbook

Work through these on Linux. Record the exact commands and what each one
showed. Prefer `xdotool` over `wmctrl` for window discovery: `wmctrl` needs a
window manager's client list, which a bare Xvfb session does not provide.

### Host Setup

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libgtk-4-dev \
  libx11-dev libxtst-dev xvfb xauth xdotool imagemagick
pkg-config --modversion gtk4
command -v xvfb-run xauth xdotool import
rustc -vV
```

Add `libwebkitgtk-6.0-dev` only when you are working on the `webview` feature.

### Commands to Run in Order

```bash
git pull --ff-only
git status --short
cargo build --features gtk-backend --examples
xvfb-run -a cargo test --no-default-features --features gtk-backend,e2e
bash scripts/run_widget_examples_headless.sh
```

### Failure Triage

- **`pkg-config` cannot find `gtk4`:** install the development package
  (`libgtk-4-dev` or the equivalent) and confirm `pkg-config --modversion gtk4`.
- **Headless run cannot find a window:** use `xvfb-run -a` and `xdotool`, not
  `wmctrl`, on a bare X server.
- **WebView does not compile or start:** install WebKitGTK 6, and enable the
  `webview` feature only when you mean to.
- **`MetalCanvas` returns `UnsupportedWidget`:** that is expected on Linux;
  use `VulkanCanvas`.
- **Screenshot differs only in font or scale:** record `GDK_SCALE` and the
  session type (X11 or Wayland) first.
