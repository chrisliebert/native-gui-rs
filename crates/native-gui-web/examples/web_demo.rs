//! Minimal WebAssembly example illustrating mounting Native GUI to a web page.

#[cfg(target_arch = "wasm32")]
use native_gui_core::widgets::WidgetKind;
#[cfg(target_arch = "wasm32")]
use native_gui_core::Ui;
#[cfg(target_arch = "wasm32")]
use native_gui_web::{run_web, WebBackend};

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        let backend = WebBackend::new();
        let mut ui = Ui::new(backend);
        let win = ui
            .create(WidgetKind::Window, Some("Native GUI Web App"))
            .expect("Failed to create Window");
        let cont = ui
            .create(WidgetKind::Container, None)
            .expect("Failed to create Container");
        let btn = ui
            .create(WidgetKind::Button, Some("Click Me"))
            .expect("Failed to create Button");
        let _ = ui.attach(cont, win);
        let _ = ui.attach(btn, cont);
        let _ = ui.show(win);

        run_web(ui, move |_ui, event| {
            if let native_gui_core::events::UiEvent::Clicked { .. } = event {
                // Button click handled
            }
            native_gui_core::LoopFlow::Continue
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        println!(
            "Native GUI web demo: compile with `cargo check --target wasm32-unknown-unknown --example web_demo`."
        );
    }
}
