#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui_rs::backend::linux_gtk::GtkBackend;
#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
use native_gui_rs::{Ui, WidgetKind};

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
fn main() {
    let backend = GtkBackend::new("com.example.native_gui_rs.counter");
    let mut ui = Ui::new(backend);

    let window = ui.create(WidgetKind::Window, Some("GTK4 Example"))
        .expect("window should be created");
    let container = ui.create(WidgetKind::Container, None)
        .expect("container should be created");
    let label = ui.create(WidgetKind::Label, Some("Count: 0"))
        .expect("label should be created");
    let button = ui.create(WidgetKind::Button, Some("Increment"))
        .expect("button should be created");

    ui.attach(window, container).expect("attach window->container");
    ui.attach(container, label).expect("attach container->label");
    ui.attach(container, button).expect("attach container->button");
    ui.show(window).expect("show window");

    // In a production app you would also wire native signal callbacks.
    ui.backend_mut().run();
}

#[cfg(not(all(target_os = "linux", feature = "gtk-backend")))]
fn main() {
    eprintln!("This example requires Linux with --features gtk-backend");
}
