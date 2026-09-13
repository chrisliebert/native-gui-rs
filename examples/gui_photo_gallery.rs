//! Native entry point skeleton for the photo gallery (PG-112, backlog B-240).
//!
//! Requires `--features gtk-backend` on Linux or `--features windows-backend`
//! on Windows. The full shell (paged tile grid, inspector, viewer, slideshow)
//! lands with PG-112; this skeleton proves the `examples/common/photo_gallery`
//! core compiles into the native binary and the window opens.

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
#[path = "common/photo_gallery/mod.rs"]
mod photo_gallery;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
))]
fn main() {
    use native_gui_rs::{Ui, WidgetKind};

    let backend =
        platform_backend::make_backend("NativeGuiRsPhotoGallery").expect("create backend");
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("Photo Gallery"))
        .expect("window should be created");
    let label = ui
        .create(
            WidgetKind::Label,
            Some("The paged gallery shell lands with PG-112 (B-240)."),
        )
        .expect("label should be created");
    ui.attach(window, label).expect("attach label");
    ui.show(window).expect("show should succeed");
    ui.run_until_closed(|_event| {}).expect("event loop");
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
)))]
fn main() {
    eprintln!(
        "This example requires Linux with --features gtk-backend or Windows with --features windows-backend"
    );
}
