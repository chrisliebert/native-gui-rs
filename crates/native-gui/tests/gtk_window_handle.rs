#![cfg(all(
    target_os = "linux",
    feature = "gtk-backend",
    feature = "raw-window-handle"
))]

//! Dogfood report #13: a realized GTK window exposes raw-window-handle 0.6
//! handles. Run under a display:
//! `xvfb-run -a cargo test --features gtk-backend,raw-window-handle --test gtk_window_handle`.
//! One test per file so `gtk::init` never races.

use gtk4 as gtk;
use native_gui::backend::linux_gtk::GtkBackend;
use native_gui::window_handle::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use native_gui::{GuiError, Ui, WidgetKind};
use std::time::{Duration, Instant};

#[test]
fn realized_gtk_window_exposes_raw_window_handles() {
    gtk::init().expect("GTK test display must be available");
    let mut ui = Ui::new(GtkBackend::new("com.native_gui.tests.gtk_window_handle"));
    let window = ui
        .create(WidgetKind::Window, Some("handles"))
        .expect("window");
    let label = ui.create(WidgetKind::Label, Some("x")).expect("label");
    assert!(matches!(
        ui.native_window_handle(label),
        Err(GuiError::UnsupportedWidget(_))
    ));
    ui.show(window).expect("show");

    let deadline = Instant::now() + Duration::from_secs(5);
    while ui.window_handle(window).is_err() {
        assert!(Instant::now() < deadline, "window never realized");
        while ui.poll_event().expect("pump").is_some() {}
        std::thread::sleep(Duration::from_millis(10));
    }
    let handle = ui.window_handle(window).expect("handle");
    match (
        handle.window_handle().expect("window handle").as_raw(),
        handle.display_handle().expect("display handle").as_raw(),
    ) {
        (RawWindowHandle::Xlib(w), RawDisplayHandle::Xlib(d)) => {
            assert_ne!(w.window, 0);
            assert!(d.display.is_some());
        }
        (RawWindowHandle::Wayland(_), RawDisplayHandle::Wayland(_)) => {}
        other => panic!("unexpected handles: {other:?}"),
    }
}
