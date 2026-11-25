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
use native_gui::{ContainerDirection, IconRole, Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() {
    let backend =
        platform_backend::make_backend("NativeGuiRsConfirmDialog").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Confirm Dialog Example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    ui.set_container_direction(container, ContainerDirection::Vertical)
        .expect("vertical direction");

    let prompt = ui
        .create(
            WidgetKind::Label,
            Some("Do you want to save changes to 'annual_report_2026.csv' before exiting?"),
        )
        .expect("label created");

    let button_bar = ui
        .create(WidgetKind::Container, None)
        .expect("button bar created");
    ui.set_container_direction(button_bar, ContainerDirection::Horizontal)
        .expect("horizontal direction");

    let save_btn = ui
        .create(WidgetKind::Button, Some("Save"))
        .expect("save button");
    let _ = ui.set_icon(save_btn, Some(IconRole::Save));
    let dont_save_btn = ui
        .create(WidgetKind::Button, Some("Don't Save"))
        .expect("dont save button");
    let _ = ui.set_icon(dont_save_btn, Some(IconRole::Delete));
    let cancel_btn = ui
        .create(WidgetKind::Button, Some("Cancel"))
        .expect("cancel button");
    let _ = ui.set_icon(cancel_btn, Some(IconRole::Close));

    ui.attach(button_bar, save_btn).expect("attach save");
    ui.attach(button_bar, dont_save_btn)
        .expect("attach dont save");
    ui.attach(button_bar, cancel_btn).expect("attach cancel");

    ui.attach(container, prompt).expect("attach prompt");
    ui.attach(container, button_bar).expect("attach button bar");
    ui.attach(window, container).expect("attach container");
    ui.set_container_padding(container, 16)
        .expect("container padding");
    ui.set_container_gap(container, 16).expect("container gap");
    ui.set_container_gap(button_bar, 8).expect("button gap");
    ui.set_flex_grow(container, 1.0)
        .expect("container should grow");

    ui.set_layout_root(window).expect("layout root");
    ui.set_size(window, 640, 160).expect("window size");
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
