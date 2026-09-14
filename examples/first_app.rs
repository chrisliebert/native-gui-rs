//! The tutorial's "first app in about 30 lines" (DX-008, `docs/tutorial.md`).
//!
//! One `main`, no `#[cfg]`, no direct backend construction: [`app::run`]
//! selects the compile-time backend and owns the event loop. The button is
//! wired through a typed [`Routes`] message, so the app never matches raw
//! events or compares widget ids.
//!
//! The app listing itself is identical to the tutorial's; only `main` adds
//! the headless guard so a default-features build (the Mock lane, which has
//! no OS window) exits with a report instead of blocking CI.
//!
//! ```text
//! cargo run --features windows-backend --example first_app   # Win32 window
//! cargo run --features gtk-backend --example first_app       # GTK4 window
//! cargo run --example first_app                              # Mock: build + exit
//! ```

use native_gui_rs::prelude::*;

#[derive(Clone)]
enum Msg {
    Increment,
}

struct Counter {
    count: i32,
    label: WidgetId,
    routes: Routes<Msg>,
}

impl<B: Backend> App<B> for Counter {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Counter"))?;
        let button = ui.create(WidgetKind::Button, Some("+1"))?;
        self.label = ui.create(WidgetKind::Label, Some("Count: 0"))?;
        ui.attach(window, self.label)?;
        ui.attach(window, button)?;
        self.routes.on(button, Msg::Increment);
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let Some(Msg::Increment) = self.routes.translate(&event) {
            self.count += 1;
            ui.set_text(self.label, &self.count.to_string())?;
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    // `WidgetId(0)` is only a placeholder: `build` assigns the label id.
    let mut counter = Counter {
        count: 0,
        label: WidgetId(0),
        routes: Routes::new(),
    };

    if app::has_native_backend() {
        return app::run("Counter", counter);
    }

    // Default features: build the same app headlessly on the Mock backend so
    // this example still proves the graph constructs, then exit.
    let mut ui = Ui::new(MockBackend::default());
    let window = counter.build(&mut ui)?;
    ui.show(window)?;
    println!(
        "first_app: no backend feature enabled; built the counter on the Mock backend ({} widgets).",
        ui.widget_count()
    );
    Ok(())
}
