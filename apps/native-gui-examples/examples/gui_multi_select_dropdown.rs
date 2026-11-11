//! Composite `MultiSelectDropdown` example.
//!
//! Demonstrates a desktop composite multi-select drop-down component
//! built with native controls: a summary trigger button, an expandable popover
//! container of checkboxes, and live selection tracking.

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/multi_select_dropdown_core.rs"]
mod multi_select_dropdown_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use multi_select_dropdown_core::MultiSelectDropdown;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
use native_gui::{ContainerDirection, GuiResult, LoopFlow, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsMultiSelectDropdown").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Composite MultiSelectDropdown"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("vertical direction");
    #[cfg(feature = "tui-backend")]
    {
        ui.set_container_padding(container, 0)
            .expect("container padding");
        ui.set_container_gap(container, 0).expect("container gap");
    }
    #[cfg(not(feature = "tui-backend"))]
    {
        ui.set_container_padding(container, 12)
            .expect("container padding");
        ui.set_container_gap(container, 8).expect("container gap");
    }

    let title = ui
        .create(WidgetKind::Label, Some("Select Programming Languages:"))
        .expect("label should be created");
    ui.attach(container, title).expect("attach title");

    let options = &["Rust", "TypeScript", "Python", "Go", "C++", "Zig"];
    let mut multi_select =
        MultiSelectDropdown::new(&mut ui, container, options).expect("multi select dropdown");

    let status_label = ui
        .create(WidgetKind::Label, Some("Current selection: None"))
        .expect("status label");
    ui.attach(container, status_label).expect("attach status");

    ui.attach(window, container).expect("attach container");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 440, 420).expect("set window size");
    ui.show(window).expect("show window");

    // Pre-select Rust and Python
    if let Some(&(rust_cb, _)) = multi_select.items.first() {
        ui.set_checked(rust_cb, true).expect("check rust");
    }
    if multi_select.items.len() > 2 {
        let py_cb = multi_select.items[2].0;
        ui.set_checked(py_cb, true).expect("check python");
    }
    let initial = multi_select.selected_items(&ui);
    ui.set_text(
        status_label,
        &format!("Current selection: {}", initial.join(", ")),
    )
    .expect("set initial status");
    multi_select
        .sync_button_summary(&mut ui, &initial)
        .expect("set initial button text");

    let autoclose = platform_backend::Autoclose::from_env();
    platform_backend::run_until_closed_with(
        &mut ui,
        &autoclose,
        |ui, event| -> GuiResult<LoopFlow> {
            if let Some(selected) = multi_select.handle_event(ui, &event)? {
                let text = if selected.is_empty() {
                    "Current selection: None".to_string()
                } else {
                    format!("Current selection: {}", selected.join(", "))
                };
                ui.set_text(status_label, &text)?;
            }
            Ok(LoopFlow::Continue)
        },
    )
    .expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend");
}
