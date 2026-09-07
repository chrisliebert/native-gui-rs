use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use native_gui_rs::{ContainerDirection, Ui, WidgetKind};

#[cfg(not(any(
    feature = "windows-backend",
    all(feature = "gtk-backend", target_os = "linux")
)))]
use native_gui_rs::backend::mock::MockBackend as CurrentBackend;

#[cfg(feature = "windows-backend")]
use native_gui_rs::backend::windows_win32::Win32Backend as CurrentBackend;

#[cfg(all(feature = "gtk-backend", target_os = "linux"))]
use native_gui_rs::backend::linux_gtk::GtkBackend as CurrentBackend;

fn main() {
    // 1. Initialize the backend
    #[cfg(not(any(
        feature = "windows-backend",
        all(feature = "gtk-backend", target_os = "linux")
    )))]
    let backend = CurrentBackend::default();

    #[cfg(feature = "windows-backend")]
    let backend = CurrentBackend::new("MyNativeApp").expect("failed to create Win32 backend");

    #[cfg(all(feature = "gtk-backend", target_os = "linux"))]
    let backend = {
        // GTK requires initialization
        gtk4::init().expect("Failed to initialize gtk4");
        CurrentBackend::new("com.example.mynativeapp")
    };

    let mut ui = Ui::new(backend);

    // 2. Create widgets
    let window = ui
        .create(WidgetKind::Window, Some("native-gui-rs App"))
        .expect("create window");
        
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("create container");

    let label = ui
        .create(WidgetKind::Label, Some("Welcome to your new native app!"))
        .expect("create label");

    let button = ui
        .create(WidgetKind::Button, Some("Click Me"))
        .expect("create button");

    // 3. Configure layout
    ui.set_container_direction(container, ContainerDirection::Vertical).unwrap();
    ui.attach(container, label).unwrap();
    ui.attach(container, button).unwrap();
    ui.attach(window, container).unwrap();

    // 4. Register event callbacks
    let closed = Rc::new(Cell::new(false));
    let closed_for_callback = Rc::clone(&closed);
    
    ui.on_window_close(window, move || {
        println!("Window closed");
        closed_for_callback.set(true);
    })
    .expect("register close callback");

    // 5. Show the UI and run the event loop
    ui.show(window).expect("show window");

    println!("App running...");

    // Basic polling event loop
    while !closed.get() {
        ui.dispatch_events(|event| {
            // Note: In real apps, you check the widget ID within the event
            // e.g., if let native_gui_rs::UiEvent::Action { widget_id } = event { ... }
            println!("Event received: {:?}", event);
        })
        .expect("dispatch should succeed");
        std::thread::sleep(Duration::from_millis(16));
    }
}

