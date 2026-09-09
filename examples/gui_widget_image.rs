#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
use native_gui_rs::{Ui, WidgetKind};

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
const IMAGE_SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/assets/image.png");

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    let backend = platform_backend::make_backend("NativeGuiRsImageWidget")
        .expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Image widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let image = ui
        .create(WidgetKind::Image, None)
        .expect("image should be created");

    ui.attach(window, container).expect("attach container");
    ui.attach(container, image).expect("attach image");
    ui.set_image_source(image, IMAGE_SOURCE)
        .expect("set image source");
    ui.show(window).expect("show window");
    platform_backend::run_event_loop(ui).expect("event loop should run");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend or Windows with --features windows-backend");
}
