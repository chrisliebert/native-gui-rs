# Window Geometry Persistence Recipe

> Normative specification: CAP-025 Window State Persistence Contract  
> API Reference: [`crate::window_state`](../../crates/native-gui-core/src/window_state.rs)  

A polished desktop application remembers where the user put it. When launched, it should return to its previous position, size, and maximized state. Crucially, it must handle external display topology shifts gracefully: if the user disconnects an external monitor while the application is closed, the window must **never open off-screen in an unreachable void**.

This guide demonstrates how to persist window geometry on exit and restore it on launch using `native-gui`'s built-in, platform-agnostic [`WindowGeometry`](../../crates/native-gui-core/src/window_state.rs) engine and [`DisplayInfo`](../../crates/native-gui-core/src/displays.rs) query APIs.

## Feature Requirement

The default `full` feature does not enable JSON support. Add `serde` to the `native-gui` dependency features to use `get_window_state_path`,
`save_window_geometry_to_path`, and `load_window_geometry_from_path`:

```toml
native-gui = { version = "1.0", features = ["serde"] }
```

> **Not on crates.io yet.** The 1.0 release has not been published. Until it is, replace `version = "1.0"` with `git = "https://github.com/chrisliebert/native-gui-rs"`, or run `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs`.

The geometry types and display-clamping helpers remain available with
`window-state` alone; the JSON persistence helpers are compiled only when
`serde` is enabled.

---

## Core Concepts

The window persistence engine lives in `native_gui::window_state` and provides:

- **[`WindowGeometry`](../../crates/native-gui-core/src/window_state.rs)**: Portable record containing floating (restored) rectangle (`floating_bounds`), show state (`Normal`, `Maximized`, `Minimized`, `Fullscreen`), optional target display id, and `schema_version`.
- **[`WindowShowState`](../../crates/native-gui-core/src/window_state.rs)**: Explicit window display mode (`Normal`, `Maximized`, `Minimized`, `Fullscreen`).
- **[`RectGeometry`](../../crates/native-gui-core/src/window_state.rs)**: Top-left oriented bounding box `(x, y, width, height)`.
- **[`clamp_to_displays`](../../crates/native-gui-core/src/window_state.rs)**: Clamping oracle that validates floating bounds against available display work areas, ensuring at least `min(100, width / 2)` px of the title bar remains accessible (with a minimum `24` px titlebar strip), or recentering onto the primary monitor if the previous monitor no longer exists.
- **Atomic Persistence**: [`save_window_geometry_to_path`](../../crates/native-gui-core/src/window_state.rs) and [`load_window_geometry_from_path`](../../crates/native-gui-core/src/window_state.rs) serialize to structured JSON using atomic file replacement (write-to-temp then atomic rename), preventing file truncation on unexpected power loss or crashes.

---

## Recipe 1: Restoring on Launch

During application bootstrap (inside `App::build`), load the persisted geometry from the application configuration directory, clamp it to the active displays, and configure the window widget:

```rust
use native_gui::prelude::*;
use native_gui::window_state::{clamp_to_displays, load_window_geometry_from_path};
use std::path::Path;

fn restore_window_geometry<B: Backend>(
    ui: &mut Ui<B>,
    config_path: &Path,
) -> GuiResult<WidgetId> {
    // 1. Enumerate connected monitors and their available work areas
    let displays = ui.displays()?;

    // 2. Load stored geometry (defaults safely if missing/corrupt) and clamp bounds
    let stored = load_window_geometry_from_path(config_path, &displays);
    let bounds = clamp_to_displays(&stored.floating_bounds, &displays, 32);

    // 3. Create window with validated restore bounds
    let window = ui.create_with(WidgetKind::Window, |spec| {
        spec.text = Some("Persistent Window Application".to_owned());
        spec.position = Some((bounds.x, bounds.y));
        spec.size = Some((bounds.width as i32, bounds.height as i32));
    })?;

    Ok(window)
}
```

---

## Recipe 2: Saving on Close

When the user closes the window (`UiEvent::WindowClosed`), capture current geometry. If the window is currently maximized, preserve its **pre-maximized normal bounds** so that when unmaximized in the future, it restores to a sensible size:

```rust
use native_gui::prelude::*;
use native_gui::window_state::{
    save_window_geometry_to_path, RectGeometry, WindowGeometry, WindowShowState,
};
use std::path::PathBuf;

struct PersistenceManager {
    config_path: PathBuf,
    normal_bounds: RectGeometry,
    is_maximized: bool,
}

impl PersistenceManager {
    fn handle_resize(&mut self, is_maximized: bool, x: i32, y: i32, width: i32, height: i32) {
        self.is_maximized = is_maximized;
        // Only track normal bounds when not maximized or minimized
        if !is_maximized && width > 0 && height > 0 {
            self.normal_bounds = RectGeometry::new(x, y, width as u32, height as u32);
        }
    }

    fn save_on_close(&self) -> GuiResult<()> {
        let geometry = WindowGeometry {
            show_state: if self.is_maximized {
                WindowShowState::Maximized
            } else {
                WindowShowState::Normal
            },
            floating_bounds: self.normal_bounds,
            display_id: None,
            schema_version: 1,
        };

        save_window_geometry_to_path(&self.config_path, &geometry)
    }
}
```

---

## Complete Runnable Example

Below is a complete, copy-pasteable example implementing the [`App`](../../crates/native-gui/src/app.rs) trait with window persistence:

```rust,no_run
use native_gui::prelude::*;
use native_gui::window_state::{
    load_window_geometry_from_path, save_window_geometry_to_path, RectGeometry,
    WindowGeometry, WindowShowState,
};
use std::path::PathBuf;

pub struct PersistentApp {
    window_id: WidgetId,
    config_path: PathBuf,
    normal_bounds: RectGeometry,
    is_maximized: bool,
}

impl PersistentApp {
    pub fn new() -> Self {
        // Resolve application config directory: e.g. ~/.config/myapp/window.json
        let mut config_path = std::env::temp_dir();
        config_path.push("native_gui_demo_window_state.json");

        Self {
            window_id: WidgetId(0),
            config_path,
            normal_bounds: RectGeometry::new(100, 100, 800, 600),
            is_maximized: false,
        }
    }
}

impl<B: Backend> App<B> for PersistentApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let displays = ui.displays()?;

        // Load persisted state (clamped to active displays, or default on missing/corrupt file)
        let validated = load_window_geometry_from_path(&self.config_path, &displays);
        self.normal_bounds = validated.floating_bounds;
        self.is_maximized = validated.show_state == WindowShowState::Maximized;

        let window = ui.create_with(WidgetKind::Window, |spec| {
            spec.text = Some("Geometry Persistence Demo".to_owned());
            spec.position = Some((validated.floating_bounds.x, validated.floating_bounds.y));
            spec.size = Some((
                validated.floating_bounds.width as i32,
                validated.floating_bounds.height as i32,
            ));
        })?;

        // Attach interior demo widgets
        let label = ui.create(
            WidgetKind::Label,
            Some("Resize this window, then close it. It will remember its dimensions!"),
        )?;
        ui.attach(window, label)?;

        self.window_id = window;
        Ok(window)
    }

    fn update(&mut self, _ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        match event {
            UiEvent::WindowClosed { widget_id } if widget_id == self.window_id => {
                // Save geometry atomically on window close
                let record = WindowGeometry {
                    show_state: if self.is_maximized {
                        WindowShowState::Maximized
                    } else {
                        WindowShowState::Normal
                    },
                    floating_bounds: self.normal_bounds,
                    display_id: None,
                    schema_version: 1,
                };
                let _ = save_window_geometry_to_path(&self.config_path, &record);
                Ok(AppFlow::Exit)
            }
            UiEvent::WindowResized { widget_id, width, height } if widget_id == self.window_id => {
                if !self.is_maximized && width > 0 && height > 0 {
                    self.normal_bounds.width = width as u32;
                    self.normal_bounds.height = height as u32;
                }
                Ok(AppFlow::Continue)
            }
            _ => Ok(AppFlow::Continue),
        }
    }

    fn finish(&mut self) {
        // Guaranteed cleanup hook after event loop terminates
    }
}

fn main() -> GuiResult<()> {
    native_gui::app::run("Geometry Persistence Demo", PersistentApp::new())
}
```

---

## Edge Case Handling Matrix

| Scenario | Behavior | Guarantee |
|---|---|---|
| **Secondary monitor disconnected** | Window previously on secondary monitor (`x: 2560`) launches when only primary (`0..1920`) is connected. | `clamp_to_displays` moves the window into the primary monitor's work area, preventing invisible off-screen windows. |
| **Resolution lowered** | Window size (`1600x1200`) exceeds new display resolution (`1366x768`). | Width and height are clamped to the display's usable work area, keeping the window manageable. |
| **Closed while Minimized** | Application inspects `WindowShowState` on restore before positioning the window. | Persisting `floating_bounds` separately from `show_state` keeps restore coordinates intact (`WindowGeometry::default()` fallback on invalid files). |
| **Corrupt JSON or Disk Full** | File contains malformed bytes or was interrupted during power outage. | `load_window_geometry_from_path` falls back to `WindowGeometry::default()` without crashing. `save_window_geometry_to_path` writes to a sibling `.tmp.<pid>` file and executes an atomic OS rename. |
| **Zero Dimension Attack** | JSON specifies `width: 0, height: 0`. | Clamping enforces minimum geometry (`MIN_WIDTH = 200, MIN_HEIGHT = 150`). |

---

## Cross-Platform Consistency

- **Win32**: Coordinates match desktop pixel virtual space (`GetSystemMetrics(SM_XVIRTUALSCREEN)`). Work areas exclude the taskbar.
- **GTK4**: Monitors query through `gdk::Display::monitors()`. Coordinates align with the top-left root origin.
- **macOS Cocoa**: Top-left coordinates are automatically converted from AppKit's bottom-left origin; `visibleFrame` accounts for the menu bar and dock.
- **Headless Mock**: Full deterministic unit test oracle executes in CI without a physical screen.
