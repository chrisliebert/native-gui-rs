//! The tutorial's "first app in about 30 lines" (DX-008, `docs/guides/tutorial.md`).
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
    Quit,
}

#[derive(Default)]
struct Hello {
    routes: Routes<Msg>,
}

impl<B: Backend> App<B> for Hello {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Hello"))?;
        let label = ui.create(WidgetKind::Label, Some("Hello, native world!"))?;
        let quit = ui.create(WidgetKind::Button, Some("Quit"))?;
        ui.attach(window, label)?;
        ui.attach(window, quit)?;
        self.routes.on(quit, Msg::Quit);
        Ok(window)
    }

    fn update(&mut self, _ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let Some(Msg::Quit) = self.routes.translate(&event) {
            return Ok(AppFlow::Exit);
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    let mut hello = Hello::default();

    if app::has_native_backend() {
        return app::run("Hello", hello);
    }

    // Default features: build the same app headlessly on the Mock backend so
    // this example still proves the graph constructs, then exit.
    let mut ui = Ui::new(MockBackend::default());
    let window = hello.build(&mut ui)?;
    ui.show(window)?;
    println!(
        "first_app: no backend feature enabled; built the hello app on the Mock backend ({} widgets).",
        ui.widget_count()
    );
    Ok(())
}
