# Cookbook

Task-oriented recipes for the shipped developer-experience APIs. Snippets are
fragments: they assume the widget ids from the [tutorial](tutorial.md) app and
live inside functions returning `GuiResult`. The APIs are backend-agnostic —
the same code compiles for Win32, GTK4, Cocoa, and the headless Mock backend;
where a native bridge is still landing, the recipe says so.

All recipes start from the prelude, introduced by the [tutorial](tutorial.md):

```rust
use native_gui::prelude::*;
```

**Recipes**

1. [Bootstrap: one `main` for every platform](#bootstrap-one-main-for-every-platform)
2. [Route events to typed messages](#route-events-to-typed-messages)
3. [Keep widgets in sync without busy writes](#keep-widgets-in-sync-without-busy-writes)
4. [Dialogs](#dialogs)
5. [Menus](#menus)
6. [Persistence](#persistence)
7. [Background work](#background-work)
8. [Theming](#theming)
9. [Accessibility and focus](#accessibility-and-focus)

## Bootstrap: one `main` for every platform

Implement `App` once; `app::run` picks the backend for the build and owns the
window and the event loop.

```rust,no_run
# use native_gui::prelude::*;
struct MyApp {
    status: WidgetId,
    /* ... widget ids and model state ... */
}

impl MyApp {
    fn new() -> Self {
        Self { status: WidgetId(0) } // ids are assigned in `build`
    }
}

impl<B: Backend> App<B> for MyApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("My App"))?;
        self.status = ui.create(WidgetKind::Label, Some("Ready"))?;
        ui.attach(window, self.status)?;
        Ok(window) // must be the Window widget
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        // See the routing recipe below for the message-table style.
        let _ = (ui, event);
        Ok(AppFlow::Continue) // `AppFlow::Exit` stops the loop
    }

    fn finish(&mut self) {
        // Runs once after the loop ends: final persistence or teardown.
    }
}

fn main() -> GuiResult<()> {
    app::run("My App", MyApp::new())
}
```

| Build | `app::run` uses |
|---|---|
| `cargo run --features windows-backend` | Win32 (`Win32Backend`) |
| `cargo run --features gtk-backend` (Linux) | GTK4 (`GtkBackend`) |
| `cargo run --features cocoa-backend` (macOS) | AppKit (`MacosBackend`) |
| `cargo run` (no feature) | the headless `MockBackend` |

The default build has **no** backend feature, so `cargo test` and CI never
need a display. Ask `app::has_native_backend()` when you want a clear message
instead of an event loop that waits for a window that cannot appear:

```rust,no_run
# use native_gui::prelude::*;
# struct MyApp;
# impl MyApp { fn new() -> Self { MyApp } }
# impl<B: Backend> App<B> for MyApp {
#     fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> { ui.create(WidgetKind::Window, Some("My App")) }
#     fn update(&mut self, _ui: &mut Ui<B>, _event: UiEvent) -> GuiResult<AppFlow> { Ok(AppFlow::Exit) }
# }
fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        println!("built for the Mock backend; enable a backend feature to open a window");
        return Ok(());
    }
    app::run("My App", MyApp::new())
}
```

`app::backend_name()` returns `"win32"`, `"gtk"`, `"cocoa"`, or `"mock"` for
logs and diagnostics. See `apps/native-gui-examples/examples/first_app.rs` for the checked-in version
of this skeleton.

## Route events to typed messages

`Routes<M>` maps widget and menu ids to application-defined messages, so
`update` never matches every event variant or compares widget ids. Translation
is ignore-by-default and testable without a window.

```rust,no_run
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Unused {}
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
#[derive(Clone)]
enum Msg {
    Save,
    Rename(String),
    Quit,
}

let mut routes = Routes::new();
routes.on(save_button, Msg::Save); // user actions only (click/Enter/toggle/selection), never focus or keys
routes.on_event(name_input, |event| match event {
    // payload mapper: ignore everything you do not handle
    UiEvent::TextSubmitted { text, .. } => Some(Msg::Rename(text.clone())),
    _ => None,
});
routes.on_menu(quit_item, Msg::Quit); // menu items route by MenuItemId

ui.run_routed(&routes, |ui, message| {
    match message {
        Msg::Save => {
            ui.set_text(status, "Saved")?;
        }
        Msg::Rename(name) => {
            ui.set_text(status, &format!("Renamed to {name}"))?;
        }
        Msg::Quit => return Ok(LoopFlow::Exit),
    }
    Ok(LoopFlow::Continue)
})?;
# Ok(())
# }
```

Notes:

- Re-registering an id replaces its earlier route.
- `routes.on(id, msg)` answers *actions* only (`UiEvent::is_action`): a click,
  activation, Enter, toggle, or selection/value change. Focus, key, pointer and
  hover events on the same widget are ignored, so one click is one message and a
  button that merely receives focus never fires. `routes.on_any(id, msg)` keeps the
  old every-event behaviour; `on_event` picks events explicitly.
- Callbacks registered through `Ui::on_*` still run first for the same event;
  routes run after them. An event with no route never reaches the handler.
- `routes.translate(&event)` is a pure function: use it in unit tests, or the
  non-blocking `ui.dispatch_routed(&routes, handler)` in a manual loop.

## Keep widgets in sync without busy writes

`Bindings` memoizes the last value written per widget and skips unchanged
writes, so a render/sync step can run as often as you like:

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut owned_ui = Ui::new(MockBackend::default());
# let ui = &mut owned_ui;
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
let mut bindings = Bindings::new();

// In your sync step:
bindings.text(ui, status, &model.status_line())?;
bindings.checked(ui, autosave, model.autosave)?;
bindings.value(ui, progress, model.percent())?;
bindings.enabled(ui, save_button, model.is_dirty())?;
bindings.rows(ui, recent_files, &model.recent_names())?;
# Ok(())
# }
```

Each call returns `bool` (written or skipped) and updates the
`writes()`/`skipped()` counters, so tests can assert that an idle pass
performs zero widget writes:

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
let before = bindings.writes();
render(&mut ui, &model, &mut bindings)?; // nothing changed
assert_eq!(bindings.writes(), before);
# Ok(())
# }
```

`bindings.clear()` forgets every cached value when you change widgets outside
the binding set. `rows` owns the whole list (it reloads only when the content
changed); stable-key row updates are a separate, design-first follow-up
(DX-009, backlog B-263), so keep list identities in your model for now.

## Dialogs

### Alert

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
let alert = ui.create(WidgetKind::AlertDialog, Some("Saved to disk"))?;
ui.set_alert_level(alert, AlertLevel::Warning)?; // Info | Warning | Error
ui.attach(root, alert)?;
# Ok(())
# }
```

Clicking the alert shows the platform-native dialog for its level; there is
no response event because the dialog has a single dismiss action.

### Confirm (Yes/No with a response)

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
// Ask (returns the token that correlates the answer):
let token = ui.show_confirm_dialog("Delete the selected files?", "This cannot be undone.")?;

// Answer, later in the event loop:
if let UiEvent::DialogResponse { token: answer, confirmed } = event {
    if answer == token && confirmed {
        delete_selection()?;
    }
}
# Ok(())
# }
```

`show_confirm_dialog` uses the native modal sheet/dialog on GTK and Win32.
On the Mock backend the request is recorded
(`backend().confirm_requests`) and tests push the response event, so the
whole flow is headless-testable. Always compare `token` before acting, and
never chain dependent writes from both callbacks of the same dialog.

### Open and save dialogs (function style)

For "Open…" and "Save As…" commands, show a dialog directly. You don't need
to create a widget. `show_file_dialog` returns a token, and the answer
arrives later as `UiEvent::FileDialogResponse`. An empty `paths` list means
the user cancelled. On Mock, `inject_file_dialog_result` answers the dialog,
so you can test the whole flow headlessly:

```rust
# use native_gui::prelude::*;
# use native_gui::backend::mock::MockBackend;
# use std::path::PathBuf;
# fn main() -> GuiResult<()> {
use native_gui::FileDialog;

let mut ui = Ui::new(MockBackend::default());
let save_token = ui.show_file_dialog(
    FileDialog::save()
        .title("Export jobs")
        .filter("JSON", &["*.json"])
        .filter("CSV", &["*.csv"])
        .suggested_name("jobs.json"),
)?;

// Headless test: answer as if the user picked a file.
ui.backend_mut()
    .inject_file_dialog_result(save_token, vec![PathBuf::from("/tmp/jobs.json")])?;

match ui.poll_event()? {
    Some(UiEvent::FileDialogResponse { token, paths }) if token == save_token => {
        assert_eq!(paths, vec![PathBuf::from("/tmp/jobs.json")]);
    }
    other => panic!("unexpected event: {other:?}"),
}
# Ok(())
# }
```

Supported on GTK and Mock. Other lanes return
`GuiError::UnsupportedCapability("file_dialog")`; fall back to the widget
form below there.

### File and folder chooser widget

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
use native_gui::FileChooserMode;

let chooser = ui.create(WidgetKind::FileChooserDialog, Some("Choose a folder"))?;
ui.set_file_chooser_mode(chooser, FileChooserMode::PickFolder)?;
// ... attach it (a toolbar button position works well), then open it with:
ui.activate(chooser)?;

// In the routed loop, handle the result; `None` means the user cancelled:
routes.on_event(chooser, |event| match event {
    UiEvent::SelectionChanged { selected, .. } => Some(Msg::Folder(selected.clone())),
    _ => None,
});
# Ok(())
# }
```

### Prompt windows (create once, show/hide)

For a short in-app prompt (new-folder name, Save As target), create the window
and its widgets once, then toggle visibility instead of rebuilding:

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
let prompt = ui.create(WidgetKind::Window, Some("Rename"))?;
let prompt_input = ui.create(WidgetKind::TextInput, None)?;
ui.attach(prompt, prompt_input)?;
ui.hide(prompt)?;

// On the action: ui.show(prompt)?;
// On cancel/submit: ui.hide(prompt)?;
# Ok(())
# }
```

`gui_paint`'s Save As prompt is the full reference (prefill, Enter submits,
Escape cancels, errors keep the prompt open). Top-level windows are not
re-parented by `attach`, so the create-once pattern is safe.

### Unsaved-changes guard

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
ui.set_close_guard(window, true)?; // intercept the window's X button / Alt+F4

// In the event loop:
if let UiEvent::CloseRequested { widget_id } = event {
    if widget_id == window {
        pending_close = Some(ui.show_confirm_dialog("Unsaved changes", "Close without saving?")?);
    }
}
if let UiEvent::DialogResponse { token, confirmed } = event {
    if Some(token) == pending_close && confirmed {
        ui.set_close_guard(window, false)?; // lift the guard ...
        ui.remove(window)?;                 // ... and close
    }
}
# Ok(())
# }
```

Route both the X button and your Exit menu item through the same request
function so the guard cannot be bypassed.

## Menus

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
let file_menu = ui.create_menu()?;
let open_item = ui.add_menu_item_with_shortcut(file_menu, "Open", Some("Ctrl+O"))?;
let save_item = ui.add_menu_item_with_shortcut(file_menu, "Save", Some("Ctrl+S"))?;
ui.attach_menu_to_window(window, file_menu)?;
# Ok(())
# }
```

- Shortcuts accept `Ctrl+Q`, `Ctrl+Shift+S`, `Alt+F4`, `F5`, and friends;
  honoring them is the backend's job, so the menu is keyboard-complete
  without extra code.
- State-dependent items grey out instead of lying:
  `ui.set_menu_item_enabled(save_item, model.is_dirty())?`. Lanes without a
  native mapping return a typed error instead of silently ignoring the call.
- Context menus reuse the same items and fire the same `MenuItemSelected`
  event, so one route table covers menu bar and right-click:

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
let ctx_menu = ui.create_menu()?;
let rename_item = ui.add_menu_item(ctx_menu, "Rename")?;
ui.attach_context_menu(file_grid, ctx_menu)?; // right-click on GTK/Win32
routes.on_menu(rename_item, Msg::RenameSelection);
# Ok(())
# }
```

## Persistence

Keep app state under `Ui::app_data_dir()` — the per-platform user data
directory (GTK user data dir, `%APPDATA%` on Windows, a temp dir on Mock) —
never next to the current working directory:

```rust
# use native_gui::prelude::*;
fn state_path(ui: &Ui<impl Backend>) -> std::io::Result<std::path::PathBuf> {
    let dir = ui
        .app_data_dir()
        .map_err(|error| std::io::Error::other(error.to_string()))? // keep I/O errors concrete
        .join("my-app");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("state.json"))
}
# fn main() {
#     let ui = Ui::new(MockBackend::default());
#     let _ = state_path(&ui);
# }
```

Version the payload and write atomically so a crash cannot truncate the
previous good file:

```rust
#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    version: u32,
    /* your fields */
}

fn save(path: &std::path::Path, saved: &Saved) -> std::io::Result<()> {
    let json = serde_json::to_string_pretty(saved)
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path) // atomic on one filesystem
}

fn load(path: &std::path::Path) -> Option<Saved> {
    let text = std::fs::read_to_string(path).ok()?;
    match serde_json::from_str::<Saved>(&text) {
        Ok(saved) if saved.version == 1 => Some(saved), // reject foreign versions
        _ => None,                                      // fall back to defaults
    }
}
# fn main() {
#     let path = std::env::temp_dir().join("native-gui-cookbook-state.json");
#     save(&path, &Saved { version: 1 }).unwrap();
#     assert!(load(&path).is_some());
#     let _ = std::fs::remove_file(&path);
# }
```

Every app in this repository follows the same shape — see
`apps/native-gui-examples/examples/common/todo_board.rs`, `preferences_core.rs`, and
`photo_gallery/ratings.rs` for versioned stores with pruning and error
surfacing. Save after a short idle debounce (the TODO board uses 500 ms) so a
typing burst does not write on every keystroke.

## Background work

Worker threads never touch `Ui` or `Signal`: they post bounded commands
through a `UiProxy`, and the UI thread applies them in FIFO order on its next
event-loop turn.

```rust,no_run
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
use native_gui::TaskEvent;

let proxy = ui.task_proxy();          // cloneable, Send
let task = proxy.start_task();
let worker = proxy.clone();
let token = task.clone();

std::thread::spawn(move || {
    for step in 0..100 {
        if token.is_cancelled() {
            break; // cooperative cancellation
        }
        let _ = worker.progress(&token, step as f64);
        // ... do one chunk of work ...
    }
    let _ = worker.set_text(status, "Done");
    let _ = worker.finish(&token);
});

// UI thread: `wait_event` drains queued commands before returning events.
loop {
    match ui.wait_event()? {
        UiEvent::Task(TaskEvent::Progress { value, .. }) => {
            ui.set_value(progress, value as i32)?;
        }
        UiEvent::Task(TaskEvent::Failed { message, .. }) => {
            ui.set_text(status, &message)?;
        }
        UiEvent::WindowClosed { .. } => break,
        _ => {}
    }
}
# Ok(())
# }
```

- `UiProxy::post` / `set_text` / `set_value` / `set_checked` / `set_enabled` /
  `set_visible` / `progress` / `finish` / `fail` report
  `TaskSendError::Full` or `TaskSendError::Closed` — a full queue or a dead UI
  means "stop or drop this update", never a panic or a block.
- Cancellation is cooperative: keep a `TaskToken` clone on the UI thread, call
  `cancel()`, and let the worker post its final `Finished`.
- Results posted after teardown are rejected deterministically, so a slow
  worker cannot write into a gone window.
- On GTK and Cocoa the wake hook is still pending (B-199): a blocked
  `wait_event` drains at the next organic event. Windows and Mock wake
  immediately. If prompt drain matters on those lanes today, poll with
  `dispatch_events` on a timer as `gui_photo_gallery` does for thumbnails.

The `gui_background_tasks` / `mock_background_tasks` pair is the runnable
reference, and `photo_gallery/thumbs.rs` shows a two-worker pool with
generation-based stale-result rejection. For external processes, the
`gui_process_monitor` / `mock_process_monitor` pair spawns a child behind a
`ProcessSource` trait (a scripted double in the headless twin), streams its
tagged stdout/stderr into a capped log, and cancels by killing and reaping the
child on a `CANCEL_POLL` cadence while output is quiet.

## Theming

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
use native_gui::{Theme, ThemeMode, ThemeOverride};

ui.set_theme_mode(ThemeMode::Dark)?;   // apply the built-in dark token set
ui.set_theme(Theme::light())?;         // or provide tokens directly

// Per-widget overrides (Background / Foreground / Padding / FontSize):
ui.set_theme_override(card, ThemeOverride::Background(Color::rgb(0x1e, 0x1e, 0x1e)))?;
ui.set_theme_override(card, ThemeOverride::FontSize(15.0))?;

// Follow the OS preference where the platform reports it:
if let Some(mode) = ui.system_theme_mode() {
    ui.set_theme_mode(mode)?;
}
if let UiEvent::ThemeChanged { mode, .. } = event {
    ui.set_theme_mode(mode)?;          // informational: follow it, or ignore it
}
# Ok(())
# }
```

- `ui.theme_capabilities()` reports whether the lane can detect the system
  theme and emit `ThemeChanged`; Mock injects both deterministically for
  tests (see `mock_widget_theme`).
- Per-widget overrides stack in registration order and can be cleared with
  `ui.clear_theme_overrides(id)`; inspect them with `ui.theme_overrides(id)`.
- Lanes without a native mapping (still in progress for parts of GTK/Cocoa
  visual evidence) return `GuiError::UnsupportedCapability` from the backend
  rather than pretending the theme applied.

## Accessibility and focus

```rust
# use native_gui::prelude::*;
# #[derive(Clone)]
# enum Msg { RenameSelection, Folder(Option<String>) }
# struct Model { autosave: bool }
# impl Model {
#     fn status_line(&self) -> String { "Ready".into() }
#     fn percent(&self) -> i32 { 40 }
#     fn is_dirty(&self) -> bool { self.autosave }
#     fn recent_names(&self) -> Vec<String> { vec!["a.txt".into()] }
# }
# fn delete_selection() -> GuiResult<()> { Ok(()) }
# fn render(ui: &mut Ui<MockBackend>, model: &Model, bindings: &mut Bindings) -> GuiResult<()> {
#     let _ = (ui, model, bindings);
#     Ok(())
# }
# fn main() -> GuiResult<()> {
# let mut ui = Ui::new(MockBackend::default());
# let window = ui.create(WidgetKind::Window, Some("Demo"))?;
# let root = ui.create(WidgetKind::Container, None)?;
# ui.attach(window, root)?;
# let status = ui.create(WidgetKind::Label, Some("Ready"))?;
# let save_button = ui.create(WidgetKind::Button, Some("Save"))?;
# let name_input = ui.create(WidgetKind::TextInput, None)?;
# let progress = ui.create(WidgetKind::ProgressBar, None)?;
# let autosave = ui.create(WidgetKind::Checkbox, Some("Autosave"))?;
# let recent_files = ui.create(WidgetKind::DataList, None)?;
# let file_grid = ui.create(WidgetKind::DataGrid, None)?;
# let card = ui.create(WidgetKind::Container, None)?;
# let tile = ui.create(WidgetKind::Label, Some("Tile"))?;
# let menu = ui.create_menu()?;
# let quit_item = ui.add_menu_item(menu, "Quit")?;
# let mut routes: Routes<Msg> = Routes::new();
# let mut bindings = Bindings::new();
# let model = Model { autosave: true };
# let event = UiEvent::Clicked { widget_id: save_button };
# let mut pending_close: Option<u64> = None;
# let _ = (&mut routes, &mut bindings, &model, &event, &mut pending_close, root, status, name_input, progress,
#     autosave, recent_files, file_grid, card, tile, quit_item);
ui.set_accessible_name(save_button, "Save document")?;
ui.set_accessible_description(save_button, "Writes changes to the open file")?;
ui.set_focusable(tile, true)?;   // opt a normally non-focusable kind into the tab order
let _ = ui.focus_next()?;        // traversal follows creation order, skipping
let _ = ui.focus_previous()?;    // non-focusable and disabled widgets
# Ok(())
# }
```

- The accessible metadata is portable model data; the Win32 UIA/MSAA bridge
  serves it today, and GTK/Cocoa lanes return the typed
  `GuiError::UnsupportedCapability` until B-205/B-207 land — tolerate that
  error where you write cross-platform code.
- Programmatic focus works everywhere the platform has applied it (Win32
  shipped; GTK/Cocoa application is tracked by B-224) and reports through
  `UiEvent::FocusChanged { widget_id, focused }`.
- `gui_access` / `mock_access` is the runnable reference for names,
  descriptions, roles, and states.

## Where to go next

- [Tutorial](tutorial.md) — the first app and the widget-level tour.
- [Widget reference](../reference/widget-reference.md) — every widget, setter, and event.
- [Examples index](../examples-index.md) — runnable examples and their headless twins.
- [Testing matrix](../quality/testing-matrix.md) — the commands for each validation lane.
- [Starter template](../../starter-template) — scaffold for a new app.
