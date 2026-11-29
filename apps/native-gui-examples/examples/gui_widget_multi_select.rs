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
use native_gui::{ContainerDirection, LoopFlow, Ui, UiEvent, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsMultiSelectWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("MultiSelect widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("container direction");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_container_gap(container, 12).expect("container gap");

    let multi_select = ui
        .create(
            WidgetKind::MultiSelect,
            Some("Option A|Option B|Option C|Option D"),
        )
        .expect("multi select should be created");
    ui.set_accessible_name(multi_select, "Options")
        .expect("name multi_select");

    let status_label = ui
        .create(WidgetKind::Label, Some("Selected: Option A, Option C"))
        .expect("status label should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, multi_select)
        .expect("attach multi select");
    ui.attach(container, status_label)
        .expect("attach status label");

    ui.set_selected_indices(multi_select, &[0, 2])
        .expect("set selected indices");
    ui.set_min_size(multi_select, 300, 130)
        .expect("multi select min size");
    ui.set_flex_grow(multi_select, 1.0)
        .expect("multi select should grow");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");
    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 380, 240).expect("set window size");
    ui.show(window).expect("show window");

    let options = ["Option A", "Option B", "Option C", "Option D"];
    let autoclose = platform_backend::Autoclose::from_env();
    while !autoclose.expired() {
        let mut closed = false;
        ui.dispatch_events_with(|ui, event| {
            match event {
                UiEvent::MultiSelectionChanged { widget_id, indices }
                    if widget_id == multi_select =>
                {
                    let selected_names: Vec<&str> = indices
                        .iter()
                        .filter_map(|&idx| options.get(idx).copied())
                        .collect();
                    let text = if selected_names.is_empty() {
                        "Selected: (none)".to_string()
                    } else {
                        format!("Selected: {}", selected_names.join(", "))
                    };
                    let _ = ui.set_text(status_label, &text);
                }
                UiEvent::WindowClosed { .. } => {
                    closed = true;
                    return Ok(LoopFlow::Exit);
                }
                _ => {}
            }
            Ok(LoopFlow::Continue)
        })
        .expect("dispatch events");
        if closed {
            break;
        }
        std::thread::sleep(platform_backend::AUTOCLOSE_POLL_INTERVAL);
    }
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
