#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
use native_gui_rs::{Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsTabsWidget").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Tabs widget example"))
        .expect("window should be created");
    let tabs = ui
        .create(WidgetKind::Tabs, None)
        .expect("tabs should be created");
    let tab_one = ui
        .create(WidgetKind::Label, Some("Tab one content"))
        .expect("tab one should be created");
    let tab_two = ui
        .create(WidgetKind::Label, Some("Tab two content"))
        .expect("tab two should be created");

    ui.attach(window, tabs).expect("attach tabs");
    ui.attach(tabs, tab_one).expect("attach tab one");
    ui.attach(tabs, tab_two).expect("attach tab two");
    ui.set_min_size(tabs, 480, 240)
        .expect("tabs minimum size");
    ui.set_flex_grow(tabs, 1.0).expect("tabs should grow");
    // Labels follow attached pages in attach order (B-349).
    ui.set_tab_items(tabs, &["One".to_owned(), "Two".to_owned()])
        .expect("set tab labels");
    ui.set_selected_index(tabs, 0).expect("select first tab");
    ui.set_layout_root(window).expect("layout root");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
)))]
fn main() {
    eprintln!("This example requires a native backend: Linux --features gtk-backend, Windows --features windows-backend, or macOS --features cocoa-backend");
}
