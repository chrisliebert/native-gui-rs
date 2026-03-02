use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let window = ui
        .create(WidgetKind::Window, Some("ProgressBar widget example"))
        .expect("window should be created");
    let container = ui
        .create(WidgetKind::Container, None)
        .expect("container should be created");
    let progress_bar = ui
        .create(WidgetKind::ProgressBar, None)
        .expect("progress bar should be created");

    ui.attach(window, container)
        .expect("container should be attached to window");
    ui.attach(container, progress_bar)
        .expect("progress bar should be attached to container");
    ui.show(window).expect("window should be shown");

    println!("ProgressBar example created {} widgets", ui.widget_count());
}
