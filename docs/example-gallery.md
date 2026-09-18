# Example Application Gallery

> **Visual Gallery Hub**:
> - [Example Application Gallery](example-gallery.md) — runnable application and widget walkthroughs with code links
> - [Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md) — 5-platform visual comparison matrix
> - [Widget Screenshot Gallery](widget-screenshot-gallery.md) — compact visual index of all primitive widgets
> - [Testing Matrix](testing-matrix.md) — canonical test status & capture evidence

The examples are executable reference applications for the shared `Ui` and
`UiEvent` APIs. Native examples use GTK4 on Linux or Win32 on Windows; Mock
twins exercise the same application flows without opening a window. Cocoa is
in development, while Android and iOS are future v2+ hosts with a separate
host-driven lifecycle contract.

For side-by-side platform comparisons, see the **[Cross-Platform Screenshot Matrix Gallery](screenshot-matrix-gallery.md)**.

Each table below shows a screenshot per desktop backend — Windows (Win32),
macOS (Cocoa, in development), and Linux (GTK4) — for every example. The
screenshot cells are generated from the capture files in `docs/screenshots/` by
`python3 scripts/update_screenshot_gallery.py`; edit the capture scripts or the
generator metadata, not the generated rows.

## Reading the gallery

The tables are a runnable index, not a support guarantee. `Native` names the
native example binary and `Headless` names its Mock twin. A linked image means
that a capture exists; `Pending Capture` means the example is known to the
generator but that lane has no committed image yet. `In Development (Cocoa)`
describes backend maturity, not a failed capture. For implementation support
and release evidence, use the [testing matrix](testing-matrix.md); for the
five-platform comparison, use the [screenshot matrix](screenshot-matrix-gallery.md).

The generated rows come from `scripts/update_screenshot_gallery.py` and the
example files in `examples/`. When adding an example, add its `gui_*` and
`mock_*` pair, register its metadata in the generator, then regenerate and
verify the tables. Do not hand-edit content between the `BEGIN GENERATED` and
`END GENERATED` markers.

## Authoring styles: before and after

The older examples below were written before the developer-experience
bootstrap landed; a new app starts much smaller. A minimal app, two eras:

**Before** — per-platform `main` with `#[cfg]` plumbing (abridged; the old
template ran ~70 lines for this app):

```rust
#[cfg(not(any(feature = "windows-backend", all(feature = "gtk-backend", target_os = "linux"))))]
use native_gui_rs::backend::mock::MockBackend as CurrentBackend;
#[cfg(feature = "windows-backend")]
use native_gui_rs::backend::windows_win32::Win32Backend as CurrentBackend;
// ...30+ more lines of cfg-selected backend construction and GTK init...

fn main() {
    let backend = /* cfg-selected */;
    let mut ui = Ui::new(backend);
    let window = ui.create(WidgetKind::Window, Some("Hello")).expect("create window");
    // ...manual attach/wiring, then a 16 ms sleep loop...
    while !closed.get() {
        ui.dispatch_events(|event| {
            /* if widget_id == button { ... } */
        })
        .expect("dispatch");
        std::thread::sleep(Duration::from_millis(16));
    }
}
```

**After** — one `main` on the prelude, typed messages, no platform names
(full listing in the [tutorial](tutorial.md#your-first-app); checked in as
`examples/first_app.rs`):

```rust
use native_gui_rs::prelude::*;

impl<B: Backend> App<B> for Hello {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        /* create window, label, quit button; attach; routes.on(quit, Msg::Quit) */
    }

    fn update(&mut self, _ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let Some(Msg::Quit) = self.routes.translate(&event) {
            return Ok(AppFlow::Exit);
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run("Hello", Hello::default()) // no #[cfg], no backend types
}
```

The DX program behind this — `app::run` (DX-002), handler context (DX-003),
typed `Routes` (DX-004), memoized `Bindings` (DX-005), and the
`native_gui_rs::prelude` (DX-008) — is documented in the
[App-Authoring DX Research](spikes/app-authoring-dx-research.md) and applied
by the [tutorial](tutorial.md) and [cookbook](cookbook.md). Existing
examples remain valid: manual `Ui` loops are still the right tool for
embedded flows and custom event sources.

## App-style applications

These examples show complete desktop workflows rather than one isolated
widget. Each has a headless Mock walkthrough where the application logic is
important enough to test independently of a display server.

<!-- BEGIN GENERATED:app-examples -->
| Application | Description | Native | Headless | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|---|---|---|
| Calculator | A native calculator with expression evaluation, scientific controls, undo, clipboard integration, error handling, and a status line for transient feedback. | `gui_calculator` | `mock_calculator` | [![Calculator Windows](screenshots/windows/apps/gui_calculator.png)](screenshots/windows/apps/gui_calculator.png) | [![Calculator macOS](screenshots/macos/apps/gui_calculator.png)](screenshots/macos/apps/gui_calculator.png) | [![Calculator Linux](screenshots/linux/apps/gui_calculator.png)](screenshots/linux/apps/gui_calculator.png) |
| Controls Lab | Searchable, categorized browser of the shared widget set with a live preview, inspector controls, a reset action, and an event log. | `gui_controls_lab` | `mock_controls_lab` | [![Controls Lab Windows](screenshots/windows/apps/gui_controls_lab.png)](screenshots/windows/apps/gui_controls_lab.png) | [![Controls Lab macOS](screenshots/macos/apps/gui_controls_lab.png)](screenshots/macos/apps/gui_controls_lab.png) | [![Controls Lab Linux](screenshots/linux/apps/gui_controls_lab.png)](screenshots/linux/apps/gui_controls_lab.png) |
| File Manager | A cross-platform file browser with places, folder tree, tabs, breadcrumbs, filtering, bookmarks, dual-pane browsing, context menus, drag-and-drop, copy/move, trash, and properties. | `gui_file_manager` | `mock_file_manager` | [![File Manager Windows](screenshots/windows/apps/gui_file_manager.png)](screenshots/windows/apps/gui_file_manager.png) | [![File Manager macOS](screenshots/macos/apps/gui_file_manager.png)](screenshots/macos/apps/gui_file_manager.png) | [![File Manager Linux](screenshots/linux/apps/gui_file_manager.png)](screenshots/linux/apps/gui_file_manager.png) |
| Notepad | A minimal native text editor with New, Open, Save, Save As, dirty-document state, undo/redo, find & replace, a recent-files list, text clipboard operations, file chooser flow, menus, and status feedback. | `gui_notepad` | `mock_notepad` | [![Notepad Windows](screenshots/windows/apps/gui_notepad.png)](screenshots/windows/apps/gui_notepad.png) | [![Notepad macOS](screenshots/macos/apps/gui_notepad.png)](screenshots/macos/apps/gui_notepad.png) | [![Notepad Linux](screenshots/linux/apps/gui_notepad.png)](screenshots/linux/apps/gui_notepad.png) |
| Paint | A native raster editor: toolbar tools with keyboard shortcuts, brush size and a 16-color palette, pointer drawing on a retained Canvas surface with undo/redo, Save/Save As with the prompt flow, and the unsaved-changes close guard. | `gui_paint` | `mock_paint` | [![Paint Windows](screenshots/windows/apps/gui_paint.png)](screenshots/windows/apps/gui_paint.png) | [![Paint macOS](screenshots/macos/apps/gui_paint.png)](screenshots/macos/apps/gui_paint.png) | [![Paint Linux](screenshots/linux/apps/gui_paint.png)](screenshots/linux/apps/gui_paint.png) |
| Photo Gallery | A keyboard-first photo lighttable: paged thumbnail grid with search/filters/sorts, star ratings and favorites persisted locally, a full-area viewer with fit/1:1, a slideshow, and a live inspector pane. | `gui_photo_gallery` | `mock_photo_gallery` | [![Photo Gallery Windows](screenshots/windows/apps/gui_photo_gallery.png)](screenshots/windows/apps/gui_photo_gallery.png) | [![Photo Gallery macOS](screenshots/macos/apps/gui_photo_gallery.png)](screenshots/macos/apps/gui_photo_gallery.png) | [![Photo Gallery Linux](screenshots/linux/apps/gui_photo_gallery.png)](screenshots/linux/apps/gui_photo_gallery.png) |
| Preferences | Tabbed settings dialog with a collapsible advanced section, defaults/reset/revert, per-field validation, dirty tracking, and versioned persistence. | `gui_preferences` | `mock_preferences` | [![Preferences Windows](screenshots/windows/apps/gui_preferences.png)](screenshots/windows/apps/gui_preferences.png) | [![Preferences macOS](screenshots/macos/apps/gui_preferences.png)](screenshots/macos/apps/gui_preferences.png) | *Pending Capture (GTK4)* |
| TODO Board | A kanban board with To Do, In Progress, and Done columns. It demonstrates shared app state, task movement, persistence, menus, selection, progress tracking, and a responsive layout root. | `gui_todo_board` | `mock_todo_board` | [![TODO Board Windows](screenshots/windows/apps/gui_todo_board.png)](screenshots/windows/apps/gui_todo_board.png) | [![TODO Board macOS](screenshots/macos/apps/gui_todo_board.png)](screenshots/macos/apps/gui_todo_board.png) | [![TODO Board Linux](screenshots/linux/apps/gui_todo_board.png)](screenshots/linux/apps/gui_todo_board.png) |
| Setup Wizard | Composition-only multi-page setup flow with per-page validation, blocked forward navigation, conditional routing that skips billing, and a review page whose commit finishes the wizard. | `gui_wizard` | `mock_wizard` | [![Setup Wizard Windows](screenshots/windows/apps/gui_wizard.png)](screenshots/windows/apps/gui_wizard.png) | [![Setup Wizard macOS](screenshots/macos/apps/gui_wizard.png)](screenshots/macos/apps/gui_wizard.png) | [![Setup Wizard Linux](screenshots/linux/apps/gui_wizard.png)](screenshots/linux/apps/gui_wizard.png) |
| WYSIWYG Designer | A visual UI designer built on native-gui-rs itself. It includes a grouped palette, retained Canvas, click-to-place and hit-test selection, inspector, widget tree, preview, undo/redo, and versioned JSON documents. | `gui_wysiwyg_editor` | `mock_wysiwyg_editor` | [![WYSIWYG Designer Windows](screenshots/windows/apps/gui_wysiwyg_editor.png)](screenshots/windows/apps/gui_wysiwyg_editor.png) | [![WYSIWYG Designer macOS](screenshots/macos/apps/gui_wysiwyg_editor.png)](screenshots/macos/apps/gui_wysiwyg_editor.png) | [![WYSIWYG Designer Linux](screenshots/linux/apps/gui_wysiwyg_editor.png)](screenshots/linux/apps/gui_wysiwyg_editor.png) |
<!-- END GENERATED:app-examples -->

## Application and API demonstrations

<!-- BEGIN GENERATED:demo-examples -->
| Example | Description | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|---|
| `gui_access` | Every control carries an accessible name/description; the inspector shows role, announced name, projected state, and action vocabulary, and the Delete row flips live when the disable toggle drives `set_enabled`. | [![Accessibility Inspector Windows](screenshots/windows/widgets/gui_access.png)](screenshots/windows/widgets/gui_access.png) | *In Development (Cocoa)* | [![Accessibility Inspector Linux](screenshots/linux/widgets/gui_access.png)](screenshots/linux/widgets/gui_access.png) |
| `gui_artprov` | One row per role with the provider's small (32 px) and large (64 px) 2x rasters, Light/Dark buttons that re-resolve the palette, and a native-tier probe that shows real Win32 system icons or the typed `UnsupportedCapability` message. | [![Stock Art Provider Windows](screenshots/windows/widgets/gui_artprov.png)](screenshots/windows/widgets/gui_artprov.png) | *In Development (Cocoa)* | [![Stock Art Provider Linux](screenshots/linux/widgets/gui_artprov.png)](screenshots/linux/widgets/gui_artprov.png) |
| `gui_background_tasks` | Worker threads report progress through `UiProxy` without touching `Ui`; the UI thread drains the commands on its event loop and cancels jobs cooperatively. | [![Background Tasks Windows](screenshots/windows/widgets/gui_background_tasks.png)](screenshots/windows/widgets/gui_background_tasks.png) | *In Development (Cocoa)* | [![Background Tasks Linux](screenshots/linux/widgets/gui_background_tasks.png)](screenshots/linux/widgets/gui_background_tasks.png) |
| `gui_calendar_planner` | Example demonstration. | *Pending Capture (Win32)* | *In Development (Cocoa)* | [![Calendar Planner Linux](screenshots/linux/widgets/gui_calendar_planner.png)](screenshots/linux/widgets/gui_calendar_planner.png) |
| `gui_declarative_demo` | Declarative widget-tree construction and state binding demonstration. | [![Declarative UI Demo Windows](screenshots/windows/widgets/gui_declarative_demo.png)](screenshots/windows/widgets/gui_declarative_demo.png) | *In Development (Cocoa)* | [![Declarative UI Demo Linux](screenshots/linux/widgets/gui_declarative_demo.png)](screenshots/linux/widgets/gui_declarative_demo.png) |
| `gui_event_dispatch` | Event polling, dispatch, callbacks, and resize-aware layout in one small application. | [![Event Dispatch & Layout Windows](screenshots/windows/widgets/gui_event_dispatch.png)](screenshots/windows/widgets/gui_event_dispatch.png) | *In Development (Cocoa)* | [![Event Dispatch & Layout Linux](screenshots/linux/widgets/gui_event_dispatch.png)](screenshots/linux/widgets/gui_event_dispatch.png) |
| `gui_folder_watcher` | Example demonstration. | *Pending Capture (Win32)* | *In Development (Cocoa)* | [![Folder Watcher Linux](screenshots/linux/widgets/gui_folder_watcher.png)](screenshots/linux/widgets/gui_folder_watcher.png) |
| `gui_keyboard` | Focus the message field and type: every stroke lands in the log as `KeyDown` -> `Char` -> `KeyUp`, IME preedits arrive as `CompositionChanged`, and the counters flag contract violations. | [![Keyboard & IME Windows](screenshots/windows/widgets/gui_keyboard.png)](screenshots/windows/widgets/gui_keyboard.png) | *In Development (Cocoa)* | [![Keyboard & IME Linux](screenshots/linux/widgets/gui_keyboard.png)](screenshots/linux/widgets/gui_keyboard.png) |
| `gui_menu_example` | Native menu bars, menu items, shortcuts, and selection events. | [![Native Menus & Shortcuts Windows](screenshots/windows/widgets/gui_menu_example.png)](screenshots/windows/widgets/gui_menu_example.png) | *In Development (Cocoa)* | [![Native Menus & Shortcuts Linux](screenshots/linux/widgets/gui_menu_example.png)](screenshots/linux/widgets/gui_menu_example.png) |
| `gui_multi_widget` | Compact baseline showing several controls attached to one native window. | [![Multi-Widget Baseline Windows](screenshots/windows/widgets/gui_multi_widget.png)](screenshots/windows/widgets/gui_multi_widget.png) | *In Development (Cocoa)* | [![Multi-Widget Baseline Linux](screenshots/linux/widgets/gui_multi_widget.png)](screenshots/linux/widgets/gui_multi_widget.png) |
| `gui_process_monitor` | Spawn a child process and stream its stdout/stderr through `UiProxy`: a capped log tail, running/exited/cancelled status lines, and cooperative cancellation that kills and reaps the child. | [![Process Monitor Windows](screenshots/windows/widgets/gui_process_monitor.png)](screenshots/windows/widgets/gui_process_monitor.png) | *In Development (Cocoa)* | [![Process Monitor Linux](screenshots/linux/widgets/gui_process_monitor.png)](screenshots/linux/widgets/gui_process_monitor.png) |
| `gui_spin_control` | Composite speed-control pattern built from a checkbox and selector controls. | [![Spin Control Pattern Windows](screenshots/windows/widgets/gui_spin_control.png)](screenshots/windows/widgets/gui_spin_control.png) | *In Development (Cocoa)* | [![Spin Control Pattern Linux](screenshots/linux/widgets/gui_spin_control.png)](screenshots/linux/widgets/gui_spin_control.png) |
| `gui_spreadsheet` | Example demonstration. | *Pending Capture (Win32)* | *In Development (Cocoa)* | *Pending Capture (GTK4)* |
| `gui_taborder` | A small form whose tab order is creation-order focusable widgets only: the disabled checkbox, the non-focusable label, and the `set_focusable(false)` delete button are skipped, and the status line reports the current position. | [![Tab Order Windows](screenshots/windows/widgets/gui_taborder.png)](screenshots/windows/widgets/gui_taborder.png) | *In Development (Cocoa)* | [![Tab Order Linux](screenshots/linux/widgets/gui_taborder.png)](screenshots/linux/widgets/gui_taborder.png) |
| `gui_vulkan_paint` | Native window integration for an animated Vulkan drawing surface. Enable `vulkan-demo` for the renderer. | [![Vulkan Paint Surface Windows](screenshots/windows/widgets/gui_vulkan_paint.png)](screenshots/windows/widgets/gui_vulkan_paint.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* |
<!-- END GENERATED:demo-examples -->

## Widget examples

Each widget example is intentionally small and focused. Rows are generated
from the captured files in `docs/screenshots/<platform>/widgets/`, with a
screenshot per desktop backend: Windows (Win32), macOS (Cocoa), and Linux
(GTK4).

<!-- BEGIN GENERATED:widget-examples -->
| Example | Description | Windows (Win32) | macOS (Cocoa) | Linux (GTK4) |
|---|---|---|---|---|
| `gui_widget_alert_dialog` | Native informational, warning, and error alerts. | [![AlertDialog Windows](screenshots/windows/widgets/gui_widget_alert_dialog.png)](screenshots/windows/widgets/gui_widget_alert_dialog.png) | [![AlertDialog macOS](screenshots/macos/widgets/gui_widget_alert_dialog.png)](screenshots/macos/widgets/gui_widget_alert_dialog.png) | [![AlertDialog Linux](screenshots/linux/widgets/gui_widget_alert_dialog.png)](screenshots/linux/widgets/gui_widget_alert_dialog.png) |
| `gui_widget_background_colors` | Per-widget background styling through the shared API. | [![Background Colors Windows](screenshots/windows/widgets/gui_widget_background_colors.png)](screenshots/windows/widgets/gui_widget_background_colors.png) | [![Background Colors macOS](screenshots/macos/widgets/gui_widget_background_colors.png)](screenshots/macos/widgets/gui_widget_background_colors.png) | [![Background Colors Linux](screenshots/linux/widgets/gui_widget_background_colors.png)](screenshots/linux/widgets/gui_widget_background_colors.png) |
| `gui_widget_button` | Clickable button and click event flow. | [![Button Windows](screenshots/windows/widgets/gui_widget_button.png)](screenshots/windows/widgets/gui_widget_button.png) | [![Button macOS](screenshots/macos/widgets/gui_widget_button.png)](screenshots/macos/widgets/gui_widget_button.png) | [![Button Linux](screenshots/linux/widgets/gui_widget_button.png)](screenshots/linux/widgets/gui_widget_button.png) |
| `gui_widget_checkbox` | Boolean state and checked-change events. | [![Checkbox Windows](screenshots/windows/widgets/gui_widget_checkbox.png)](screenshots/windows/widgets/gui_widget_checkbox.png) | [![Checkbox macOS](screenshots/macos/widgets/gui_widget_checkbox.png)](screenshots/macos/widgets/gui_widget_checkbox.png) | [![Checkbox Linux](screenshots/linux/widgets/gui_widget_checkbox.png)](screenshots/linux/widgets/gui_widget_checkbox.png) |
| `gui_widget_combo_box` | Compact option selection from a drop-down. | [![ComboBox Windows](screenshots/windows/widgets/gui_widget_combo_box.png)](screenshots/windows/widgets/gui_widget_combo_box.png) | [![ComboBox macOS](screenshots/macos/widgets/gui_widget_combo_box.png)](screenshots/macos/widgets/gui_widget_combo_box.png) | [![ComboBox Linux](screenshots/linux/widgets/gui_widget_combo_box.png)](screenshots/linux/widgets/gui_widget_combo_box.png) |
| `gui_widget_container` | Attaches child widgets in a container. | [![Container Windows](screenshots/windows/widgets/gui_widget_container.png)](screenshots/windows/widgets/gui_widget_container.png) | [![Container macOS](screenshots/macos/widgets/gui_widget_container.png)](screenshots/macos/widgets/gui_widget_container.png) | [![Container Linux](screenshots/linux/widgets/gui_widget_container.png)](screenshots/linux/widgets/gui_widget_container.png) |
| `gui_widget_container_directions` | Vertical and horizontal container directions. | [![Container Directions Windows](screenshots/windows/widgets/gui_widget_container_directions.png)](screenshots/windows/widgets/gui_widget_container_directions.png) | [![Container Directions macOS](screenshots/macos/widgets/gui_widget_container_directions.png)](screenshots/macos/widgets/gui_widget_container_directions.png) | [![Container Directions Linux](screenshots/linux/widgets/gui_widget_container_directions.png)](screenshots/linux/widgets/gui_widget_container_directions.png) |
| `gui_widget_container_scroll` | Scrollable container content and viewport behavior. | [![Scrollable Container Windows](screenshots/windows/widgets/gui_widget_container_scroll.png)](screenshots/windows/widgets/gui_widget_container_scroll.png) | [![Scrollable Container macOS](screenshots/macos/widgets/gui_widget_container_scroll.png)](screenshots/macos/widgets/gui_widget_container_scroll.png) | [![Scrollable Container Linux](screenshots/linux/widgets/gui_widget_container_scroll.png)](screenshots/linux/widgets/gui_widget_container_scroll.png) |
| `gui_widget_data_grid` | Sortable and filterable task table with selection and activation. | [![DataGrid Windows](screenshots/windows/widgets/gui_widget_data_grid.png)](screenshots/windows/widgets/gui_widget_data_grid.png) | [![DataGrid macOS](screenshots/macos/widgets/gui_widget_data_grid.png)](screenshots/macos/widgets/gui_widget_data_grid.png) | [![DataGrid Linux](screenshots/linux/widgets/gui_widget_data_grid.png)](screenshots/linux/widgets/gui_widget_data_grid.png) |
| `gui_widget_data_list` | Structured list data with selection and clipboard support. | [![DataList Windows](screenshots/windows/widgets/gui_widget_data_list.png)](screenshots/windows/widgets/gui_widget_data_list.png) | [![DataList macOS](screenshots/macos/widgets/gui_widget_data_list.png)](screenshots/macos/widgets/gui_widget_data_list.png) | [![DataList Linux](screenshots/linux/widgets/gui_widget_data_list.png)](screenshots/linux/widgets/gui_widget_data_list.png) |
| `gui_widget_date_picker` | Native date selection control. | [![DatePicker Windows](screenshots/windows/widgets/gui_widget_date_picker.png)](screenshots/windows/widgets/gui_widget_date_picker.png) | [![DatePicker macOS](screenshots/macos/widgets/gui_widget_date_picker.png)](screenshots/macos/widgets/gui_widget_date_picker.png) | [![DatePicker Linux](screenshots/linux/widgets/gui_widget_date_picker.png)](screenshots/linux/widgets/gui_widget_date_picker.png) |
| `gui_widget_file_chooser_dialog` | Native file chooser and selection/cancel events. | [![FileChooserDialog Windows](screenshots/windows/widgets/gui_widget_file_chooser_dialog.png)](screenshots/windows/widgets/gui_widget_file_chooser_dialog.png) | [![FileChooserDialog macOS](screenshots/macos/widgets/gui_widget_file_chooser_dialog.png)](screenshots/macos/widgets/gui_widget_file_chooser_dialog.png) | [![FileChooserDialog Linux](screenshots/linux/widgets/gui_widget_file_chooser_dialog.png)](screenshots/linux/widgets/gui_widget_file_chooser_dialog.png) |
| `gui_widget_group_box` | Labeled grouping of related controls. | [![GroupBox Windows](screenshots/windows/widgets/gui_widget_group_box.png)](screenshots/windows/widgets/gui_widget_group_box.png) | [![GroupBox macOS](screenshots/macos/widgets/gui_widget_group_box.png)](screenshots/macos/widgets/gui_widget_group_box.png) | [![GroupBox Linux](screenshots/linux/widgets/gui_widget_group_box.png)](screenshots/linux/widgets/gui_widget_group_box.png) |
| `gui_widget_image` | Loads and displays a checked-in raster image asset. | [![Image Windows](screenshots/windows/widgets/gui_widget_image.png)](screenshots/windows/widgets/gui_widget_image.png) | [![Image macOS](screenshots/macos/widgets/gui_widget_image.png)](screenshots/macos/widgets/gui_widget_image.png) | [![Image Linux](screenshots/linux/widgets/gui_widget_image.png)](screenshots/linux/widgets/gui_widget_image.png) |
| `gui_widget_label` | Static text display. | [![Label Windows](screenshots/windows/widgets/gui_widget_label.png)](screenshots/windows/widgets/gui_widget_label.png) | [![Label macOS](screenshots/macos/widgets/gui_widget_label.png)](screenshots/macos/widgets/gui_widget_label.png) | [![Label Linux](screenshots/linux/widgets/gui_widget_label.png)](screenshots/linux/widgets/gui_widget_label.png) |
| `gui_widget_link_label` | Link-styled label and activation behavior. | [![LinkLabel Windows](screenshots/windows/widgets/gui_widget_link_label.png)](screenshots/windows/widgets/gui_widget_link_label.png) | [![LinkLabel macOS](screenshots/macos/widgets/gui_widget_link_label.png)](screenshots/macos/widgets/gui_widget_link_label.png) | [![LinkLabel Linux](screenshots/linux/widgets/gui_widget_link_label.png)](screenshots/linux/widgets/gui_widget_link_label.png) |
| `gui_widget_list_view` | Selectable list rows and indexed selection events. | [![ListView Windows](screenshots/windows/widgets/gui_widget_list_view.png)](screenshots/windows/widgets/gui_widget_list_view.png) | [![ListView macOS](screenshots/macos/widgets/gui_widget_list_view.png)](screenshots/macos/widgets/gui_widget_list_view.png) | [![ListView Linux](screenshots/linux/widgets/gui_widget_list_view.png)](screenshots/linux/widgets/gui_widget_list_view.png) |
| `gui_widget_progress_bar` | Progress reporting for bounded work. | [![ProgressBar Windows](screenshots/windows/widgets/gui_widget_progress_bar.png)](screenshots/windows/widgets/gui_widget_progress_bar.png) | [![ProgressBar macOS](screenshots/macos/widgets/gui_widget_progress_bar.png)](screenshots/macos/widgets/gui_widget_progress_bar.png) | [![ProgressBar Linux](screenshots/linux/widgets/gui_widget_progress_bar.png)](screenshots/linux/widgets/gui_widget_progress_bar.png) |
| `gui_widget_radio_button` | Mutually exclusive option selection. | [![RadioButton Windows](screenshots/windows/widgets/gui_widget_radio_button.png)](screenshots/windows/widgets/gui_widget_radio_button.png) | [![RadioButton macOS](screenshots/macos/widgets/gui_widget_radio_button.png)](screenshots/macos/widgets/gui_widget_radio_button.png) | [![RadioButton Linux](screenshots/linux/widgets/gui_widget_radio_button.png)](screenshots/linux/widgets/gui_widget_radio_button.png) |
| `gui_widget_separator` | Native visual separation between groups of controls. | [![Separator Windows](screenshots/windows/widgets/gui_widget_separator.png)](screenshots/windows/widgets/gui_widget_separator.png) | [![Separator macOS](screenshots/macos/widgets/gui_widget_separator.png)](screenshots/macos/widgets/gui_widget_separator.png) | [![Separator Linux](screenshots/linux/widgets/gui_widget_separator.png)](screenshots/linux/widgets/gui_widget_separator.png) |
| `gui_widget_slider` | Numeric range selection with a slider. | [![Slider Windows](screenshots/windows/widgets/gui_widget_slider.png)](screenshots/windows/widgets/gui_widget_slider.png) | [![Slider macOS](screenshots/macos/widgets/gui_widget_slider.png)](screenshots/macos/widgets/gui_widget_slider.png) | [![Slider Linux](screenshots/linux/widgets/gui_widget_slider.png)](screenshots/linux/widgets/gui_widget_slider.png) |
| `gui_widget_spin_box` | Numeric entry with bounded stepping. | [![SpinBox Windows](screenshots/windows/widgets/gui_widget_spin_box.png)](screenshots/windows/widgets/gui_widget_spin_box.png) | [![SpinBox macOS](screenshots/macos/widgets/gui_widget_spin_box.png)](screenshots/macos/widgets/gui_widget_spin_box.png) | [![SpinBox Linux](screenshots/linux/widgets/gui_widget_spin_box.png)](screenshots/linux/widgets/gui_widget_spin_box.png) |
| `gui_widget_split_pane` | Resizable panes for related content. | [![SplitPane Windows](screenshots/windows/widgets/gui_widget_split_pane.png)](screenshots/windows/widgets/gui_widget_split_pane.png) | [![SplitPane macOS](screenshots/macos/widgets/gui_widget_split_pane.png)](screenshots/macos/widgets/gui_widget_split_pane.png) | [![SplitPane Linux](screenshots/linux/widgets/gui_widget_split_pane.png)](screenshots/linux/widgets/gui_widget_split_pane.png) |
| `gui_widget_tabs` | Multiple views in a tabbed native surface. | [![Tabs Windows](screenshots/windows/widgets/gui_widget_tabs.png)](screenshots/windows/widgets/gui_widget_tabs.png) | [![Tabs macOS](screenshots/macos/widgets/gui_widget_tabs.png)](screenshots/macos/widgets/gui_widget_tabs.png) | [![Tabs Linux](screenshots/linux/widgets/gui_widget_tabs.png)](screenshots/linux/widgets/gui_widget_tabs.png) |
| `gui_widget_text_area` | Multiline text editing with word wrapping. | [![TextArea Windows](screenshots/windows/widgets/gui_widget_text_area.png)](screenshots/windows/widgets/gui_widget_text_area.png) | [![TextArea macOS](screenshots/macos/widgets/gui_widget_text_area.png)](screenshots/macos/widgets/gui_widget_text_area.png) | [![TextArea Linux](screenshots/linux/widgets/gui_widget_text_area.png)](screenshots/linux/widgets/gui_widget_text_area.png) |
| `gui_widget_text_input` | Single-line text entry and submission events. | [![TextInput Windows](screenshots/windows/widgets/gui_widget_text_input.png)](screenshots/windows/widgets/gui_widget_text_input.png) | [![TextInput macOS](screenshots/macos/widgets/gui_widget_text_input.png)](screenshots/macos/widgets/gui_widget_text_input.png) | [![TextInput Linux](screenshots/linux/widgets/gui_widget_text_input.png)](screenshots/linux/widgets/gui_widget_text_input.png) |
| `gui_widget_theme` | Theme tokens applied natively: the startup dark theme restyles window, surface, and text colors, the button switches modes at runtime, and per-widget overrides survive the switch. | [![Theme Windows](screenshots/windows/widgets/gui_widget_theme.png)](screenshots/windows/widgets/gui_widget_theme.png) | [![Theme macOS](screenshots/macos/widgets/gui_widget_theme.png)](screenshots/macos/widgets/gui_widget_theme.png) | [![Theme Linux](screenshots/linux/widgets/gui_widget_theme.png)](screenshots/linux/widgets/gui_widget_theme.png) |
| `gui_widget_toolbar` | Tool strip with separators, exclusive radio tools, a drop-down menu, a checkable toggle, and programmatic state changes. | [![Toolbar Windows](screenshots/windows/widgets/gui_widget_toolbar.png)](screenshots/windows/widgets/gui_widget_toolbar.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* |
| `gui_widget_tree_view` | Hierarchical tree data with selection and expansion. | [![TreeView Windows](screenshots/windows/widgets/gui_widget_tree_view.png)](screenshots/windows/widgets/gui_widget_tree_view.png) | [![TreeView macOS](screenshots/macos/widgets/gui_widget_tree_view.png)](screenshots/macos/widgets/gui_widget_tree_view.png) | [![TreeView Linux](screenshots/linux/widgets/gui_widget_tree_view.png)](screenshots/linux/widgets/gui_widget_tree_view.png) |
| `gui_widget_vulkan_canvas` | Embeds a native host surface for Vulkan rendering. | [![VulkanCanvas Windows](screenshots/windows/widgets/gui_widget_vulkan_canvas.png)](screenshots/windows/widgets/gui_widget_vulkan_canvas.png) | *In Development (Cocoa)* | *Pending Capture (GTK4)* |
| `gui_widget_window` | Creates and shows a native window. | [![Window Windows](screenshots/windows/widgets/gui_widget_window.png)](screenshots/windows/widgets/gui_widget_window.png) | [![Window macOS](screenshots/macos/widgets/gui_widget_window.png)](screenshots/macos/widgets/gui_widget_window.png) | [![Window Linux](screenshots/linux/widgets/gui_widget_window.png)](screenshots/linux/widgets/gui_widget_window.png) |
<!-- END GENERATED:widget-examples -->

## Running the examples

Mock examples require no display server and use the default feature set:

```bash
cargo run --example mock_file_manager
cargo run --example mock_wysiwyg_editor
```

Run a native example on Windows with PowerShell and on Linux with GTK4:

```powershell
cargo run --features windows-backend --example gui_todo_board
```

```bash
cargo run --features gtk-backend --example gui_todo_board
```

For a small widget smoke test, replace `gui_todo_board` with
`gui_widget_button`. Native examples need a display; the Cocoa column is
status documentation while the backend and its capture lane remain in
development.

Before committing a gallery change, type-check the examples and verify the
generated references:

```bash
cargo check --examples
python scripts/update_screenshot_gallery.py --verify
```

To refresh the per-platform screenshots, run the capture script for each host,
then regenerate the gallery tables:

```bash
# Windows (Win32), from a Windows host:
powershell -ExecutionPolicy Bypass -File .\scripts\capture_windows_screenshots.ps1

# Linux (GTK4), from a Linux host or CI with GTK4 + xvfb:
bash scripts/capture_linux_screenshots.sh

# macOS (Cocoa), from a macOS host:
bash scripts/capture_macos_screenshots.sh

# Rebuild the generated tables, the manifest, and the matrix gallery:
# Windows: python scripts/update_screenshot_gallery.py
# Linux/macOS: python3 scripts/update_screenshot_gallery.py
```

App captures land in `docs/screenshots/<platform>/apps/` and widget captures in
`docs/screenshots/<platform>/widgets/`. Until a capture exists for a platform,
its cells stay in the "pending" state derived from
`docs/screenshots/manifest.json`. Verify all gallery references with:

```bash
python3 scripts/update_screenshot_gallery.py --verify
```
