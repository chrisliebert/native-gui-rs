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
use native_gui::{ContainerDirection, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsMultiStateTabs").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(
            WidgetKind::Window,
            Some("System Configuration - Advanced Settings"),
        )
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("vertical direction");

    let tabs = ui.create(WidgetKind::Tabs, None).expect("tabs created");
    ui.attach(container, tabs).expect("attach tabs");
    ui.set_min_size(tabs, 520, 260).expect("tabs minimum size");

    // Pages are the children attached to a `Tabs` widget, and their labels
    // follow that attach order (B-349).
    let general = ui
        .create(WidgetKind::Container, None)
        .expect("general page created");
    ui.set_container_direction(general, ContainerDirection::Vertical)
        .expect("vertical general page");
    ui.attach(tabs, general).expect("attach general page");
    let general_hint = ui
        .create(
            WidgetKind::Label,
            Some("Profile-wide defaults apply to every network location."),
        )
        .expect("general hint");
    ui.attach(general, general_hint)
        .expect("attach general hint");

    let network = ui
        .create(WidgetKind::Container, None)
        .expect("network page created");
    ui.set_container_direction(network, ContainerDirection::Vertical)
        .expect("vertical network page");
    ui.attach(tabs, network).expect("attach network page");
    let network_hint = ui
        .create(
            WidgetKind::Label,
            Some("Auto-detect proxy settings (WPAD) for the active interface."),
        )
        .expect("network hint");
    ui.attach(network, network_hint)
        .expect("attach network hint");

    let pane = ui
        .create(WidgetKind::Container, None)
        .expect("pane created");
    ui.set_container_direction(pane, ContainerDirection::Vertical)
        .expect("vertical pane");
    ui.attach(tabs, pane).expect("attach advanced page");

    let desc = ui
        .create(
            WidgetKind::Label,
            Some("Hardware Acceleration & Diagnostics Subsystem:"),
        )
        .expect("desc label");
    let chk_gpu = ui
        .create(
            WidgetKind::Checkbox,
            Some("Enable High-DPI Vulkan Compositor"),
        )
        .expect("gpu checkbox");
    ui.set_checked(chk_gpu, true).expect("check gpu");

    let chk_logs = ui
        .create(
            WidgetKind::Checkbox,
            Some("Verbose Ring Buffer Event Tracing"),
        )
        .expect("logs checkbox");
    ui.set_checked(chk_logs, true).expect("check logs");

    let slider_lbl = ui
        .create(WidgetKind::Label, Some("Memory Pool Size: 512 MB"))
        .expect("slider label");
    let slider = ui.create(WidgetKind::Slider, None).expect("slider created");
    ui.set_range(slider, 64, 2048).expect("set slider range");
    ui.set_value(slider, 512).expect("set slider value");

    ui.attach(pane, desc).expect("attach desc");
    ui.attach(pane, chk_gpu).expect("attach chk_gpu");
    ui.attach(pane, chk_logs).expect("attach chk_logs");
    ui.attach(pane, slider_lbl).expect("attach slider_lbl");
    ui.attach(pane, slider).expect("attach slider");

    let tab_items = vec![
        "General".to_string(),
        "Network & Proxy".to_string(),
        "Advanced Diagnostics (Active)".to_string(),
    ];
    ui.set_tab_items(tabs, &tab_items).expect("set tab items");
    ui.set_selected_index(tabs, 2).expect("select advanced tab");

    ui.attach(window, container).expect("attach container");
    ui.set_container_padding(container, 12)
        .expect("container padding");
    ui.set_container_gap(container, 8)
        .expect("container gap");

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 560, 340).expect("set window size");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("run event loop");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() {
    println!("Run with --features windows-backend or gtk-backend to see the native UI.");
}
