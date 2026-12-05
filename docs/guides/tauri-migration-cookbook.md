# Porting from Tauri to Native GUI: Cookbook & Rosetta Stone

A pragmatic, step-by-step migration guide for developers moving desktop applications from **Tauri** (webview frontend + Rust IPC backend) to **Native GUI** (single-binary, zero-webview authentic OS controls).

---

## 1. Architectural Differences: What Changes?

In Tauri, your application is split across an IPC boundary:
```text
┌─────────────────────────────────┐        IPC (JSON Serialization)        ┌──────────────────────────────────┐
│ Webview Frontend (HTML/JS/CSS)  │ <===================================> │ Rust Backend (Commands & State)  │
│ (React, Svelte, Vue, Solid, ...)│         invoke("command", payload)    │ #[tauri::command] handlers       │
└─────────────────────────────────┘                                       └──────────────────────────────────┘
```

In Native GUI, your entire application lives in a **single, unified Rust process**:
```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│ Native GUI Application (Rust)                                                          │
│  ┌──────────────────────────────┐          Direct Method Calls       ┌───────────────┐ │
│  │ UI & Event Loop              │ <================================> │ Domain Logic  │ │
│  │ (Ui<B>, App<B>, Declarative) │        (Zero serialization,        │ & State       │ │
│  │ Authentic OS Controls        │         deterministic testing)     │               │ │
│  └──────────────────────────────┘                                    └───────────────┘ │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

### Key Gains
- **Memory Footprint:** A bare Tauri 2 window uses **330 MiB** on Windows 11 x64 once its WebView2 processes are counted (342 MiB on ARM64). A bare `native-gui` window uses **11.8 MiB** (16.2 MiB on ARM64). See the [x64](../benchmarks/comparison.md) and [ARM64](../benchmarks/comparison-arm64.md) comparisons.
- **Startup Latency:** A `native-gui` window shows its real controls **12.5 ms** after launch on x64 (14.1 ms on ARM64). Tauri's window appears at 18.2 ms but stays blank until its page loads at **204.7 ms** (253.5 ms on ARM64).
- **Headless CI Testing:** Test entire end-to-end user workflows in milliseconds with `MockBackend`—no WebDriver, Chromium, or display server required.
- **Dependency Elimination:** By default there is no runtime dependency on Microsoft Edge WebView2 (Windows) or WebKit2GTK (Linux). Only the opt-in `webview` feature uses the system engine, for the parts of an app that need web content.

---

## 2. Concept Mapping (The Rosetta Stone)

| Web / Tauri Concept | Native GUI Equivalent | Notes |
|---|---|---|
| `invoke('get_user', { id })` | `ui.spawn_task_with_callback(...)` | Directly passes typed Rust structs to UI thread callback; no JSON serialization. |
| Background thread / channel | `ui.task_proxy().start_task()` + `UiProxy::post` | Bounded, lossless command channel with automatic UI thread waking. |
| Web Component / JSX | Builder functions & `Node` / `ui!` | Declarative widget tree generation (`Container::vertical()`, `Label::new()`). |
| CSS Flexbox (`flex-direction: row`) | `ContainerDirection::Horizontal` | Native container flow orientation. |
| CSS Flexbox (`flex-wrap: wrap`) | `ContainerWrap::Wrap` / `flow_container()` | Auto-wrapping flow container for tags, chips, and responsive grids. |
| CSS Grid Layout | `Container::grid()` / `Grid::new()` | CSS Grid aligned layout engine with fractional tracks and auto-flow. |
| `useState()` / Svelte store | `Signal<T>` / `Bindings` | Fine-grained reactive state and two-way property binding. |
| `appWindow.listen('event')` | `App::update(ui, event)` | Centralized, typed event dispatch (`UiEvent::Clicked`, `UiEvent::Task`). |
| Dynamic list rendering (`items.map(...)`) | `ui.set_data_list_items(id, items)` or `ui.set_data_grid_rows(id, rows)` | Virtualized or bounded native controls (`ListView`, `DataGrid`). |
| System Tray | `ui.create_tray_icon(spec)` | Authentic platform tray icons (`NSStatusItem`, Win32 Shell_NotifyIcon). |
| Native Dialogs (`dialog.open()`) | `ui.show_file_dialog(mode, ...)` | Authentic OS file chooser and message dialogs. |

---

## 3. Worked Migration Recipes

### Recipe 1: Async Command Execution (Tauri `invoke` vs `spawn_task_with_callback`)

#### In Tauri:
```typescript
// Frontend (TypeScript)
const user = await invoke<User>('fetch_user', { userId: 42 });
setUser(user);
```
```rust
// Backend (Rust)
#[tauri::command]
async fn fetch_user(user_id: u32) -> Result<User, String> {
    let user = db::query_user(user_id).await.map_err(|e| e.to_string())?;
    Ok(user)
}
```

#### In Native GUI:
```rust
use native_gui::prelude::*;

// 1. Trigger the background operation directly from your event loop or button click:
fn on_load_clicked<B: Backend>(ui: &mut Ui<B>, user_id: u32, label: WidgetId) -> GuiResult<()> {
    ui.set_text(label, "Fetching user...")?;

    ui.spawn_task_with_callback(
        move |_token| {
            // Runs on dedicated worker thread (I/O, database, network)
            db::query_user(user_id)
        },
        move |ui, result| {
            // Runs on UI thread automatically when complete!
            match result {
                Ok(user) => ui.set_text(label, &format!("Welcome, {}!", user.name))?,
                Err(err) => ui.set_text(label, &format!("Error: {err}"))?,
            }
            Ok(())
        },
    );

    Ok(())
}
```

---

### Recipe 2: Auto-Wrapping Flow Layout (Tags & Chips)

In web applications, tags or chips wrap naturally onto subsequent lines using CSS flexbox `flex-wrap: wrap`. In Native GUI, use `flow_container()` or `ContainerWrap::Wrap`.

#### In Tauri (CSS):
```html
<div style="display: flex; flex-wrap: wrap; gap: 8px; max-width: 300px;">
  <span class="chip">Rust</span>
  <span class="chip">Native GUI</span>
  <span class="chip">Cross-Platform</span>
  <span class="chip">High Performance</span>
</div>
```

#### In Native GUI (Declarative):
```rust
use native_gui::declarative::{flow_container, Button, Node};
use native_gui::prelude::*;

fn build_chip_bar<'a>(tags: &[&str]) -> Node<'a> {
    let mut flow = flow_container()
        .flow_gap(8);

    for tag in tags {
        flow = flow.child(
            Button::new(*tag).size(110.0, 32.0)
        );
    }

    flow
}
```

#### In Native GUI (Imperative):
```rust
let flow = ui.create_flow_container(Some(window), 8)?;
for tag in tags {
    let chip = ui.create(WidgetKind::Button, Some(tag))?;
    ui.set_size(chip, 110, 32)?;
    ui.attach(flow, chip)?;
}
```

---

### Recipe 3: Dynamic Data Grids & Large Tables

In Tauri apps, large tables rendered in the DOM often degrade scrolling frame rates and balloon memory. Native GUI maps `DataGrid` to `NSTableView` on macOS and custom-painted 2D grids on Windows (Win32 GDI) and Linux (GTK4), while `ListView` uses native `LISTBOX`/`SysListView32` on Windows and `GtkListBox` on Linux.

#### In Native GUI:
```rust
use native_gui::prelude::*;
use native_gui::ColumnSpec;

fn setup_data_grid<B: Backend>(ui: &mut Ui<B>, parent: WidgetId) -> GuiResult<WidgetId> {
    let grid = ui.create(WidgetKind::DataGrid, None)?;
    ui.attach(parent, grid)?;

    // Configure columns
    ui.set_data_grid_columns(grid, &[
        ColumnSpec::new("ID").with_width(60),
        ColumnSpec::new("User").with_width(180),
        ColumnSpec::new("Role").with_width(120),
        ColumnSpec::new("Status").with_width(100),
    ])?;

    // Load rows dynamically:
    let rows = vec![
        vec!["101".into(), "Alice Smith".into(), "Admin".into(), "Active".into()],
        vec!["102".into(), "Bob Jones".into(), "Engineer".into(), "Away".into()],
    ];
    ui.set_data_grid_data_rows(grid, &rows)?;

    Ok(grid)
}
```

For multi-gigabyte or streaming data sets, implement `DataGridModel` or `WindowedDataGridModel` for memory-bounded LRU virtualization.

---

### Recipe 4: Reactive Two-Way State Binding

Instead of webview state syncing libraries or manual dirty-flag tracking, Native GUI provides `Signal<T>` and `Bindings`.

```rust
use native_gui::prelude::*;

struct FormState {
    name: Signal<String>,
    remember_me: Signal<bool>,
}

fn build_form<B: Backend>(ui: &mut Ui<B>, state: &FormState, window: WidgetId) -> GuiResult<()> {
    let input = ui.create(WidgetKind::TextInput, Some("Alice"))?;
    let checkbox = ui.create(WidgetKind::Checkbox, Some("Remember me"))?;

    ui.attach(window, input)?;
    ui.attach(window, checkbox)?;

    // Sync state into widgets via Signal listeners + UiProxy (or Bindings for change-only writes):
    let proxy = ui.task_proxy();
    let proxy_remember = ui.task_proxy();
    state.name.subscribe(move |name| {
        let _ = proxy.set_text(input, name.clone());
    });
    state.remember_me.subscribe(move |checked| {
        let _ = proxy_remember.set_checked(checkbox, *checked);
    });

    Ok(())
}
```

---

## 4. Migration Checklist & Phased Roadmap

1. **Phase 1: Domain Crate Isolation**
   - Move all business logic, database clients, and network APIs into an independent `core` crate without any Tauri dependencies.
2. **Phase 2: UI Prototype with `MockBackend`**
   - Build your initial window hierarchy using `App<B>` and `MockBackend`.
   - Write automated unit walkthroughs asserting widget properties, values, and flow.
3. **Phase 3: Connect Async Tasks**
   - Replace `tauri::command` handlers with `ui.spawn_task_with_callback` calls.
   - Use `TaskHandle::cancel()` for search debouncing and view cancellation.
4. **Phase 4: Native Presentation Verification**
   - Run on your development host (`cargo run --features cocoa-backend` on macOS, `--features windows-backend` on Windows, `--features gtk-backend` on Linux).
   - Verify native keyboard shortcuts, tab traversal, and system theme switching (Dark/Light).
