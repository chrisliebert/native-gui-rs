//! Starter template for a Native GUI application (DX-008).
//!
//! One `main`, no `#[cfg]`: [`app::run`] selects the compile-time backend
//! (Win32, GTK4, or Cocoa) behind the matching Cargo feature and falls back
//! to the headless Mock backend when no feature is enabled.
//!
//! Read `docs/guides/tutorial.md` for the guided version of this code and
//! `docs/guides/cookbook.md` for dialogs, persistence, background work, menus,
//! accessibility, and theming recipes.

use native_gui::prelude::*;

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
        let window = ui.create(WidgetKind::Window, Some("{{project-name}}"))?;
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 8)?;
        ui.set_container_padding(root, 12)?;
        let button = ui.create(WidgetKind::Button, Some("+1"))?;
        self.label = ui.create(WidgetKind::Label, Some("Count: 0"))?;
        ui.attach(window, root)?;
        ui.attach(root, self.label)?;
        ui.attach(root, button)?;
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
        return app::run("{{project-name}}", counter);
    }

    // No backend feature: build the same app headlessly on the Mock backend
    // so `cargo run` still proves the graph constructs, then exit instead of
    // waiting for a window that cannot appear.
    let mut ui = Ui::new(MockBackend::default());
    let window = counter.build(&mut ui)?;
    ui.show(window)?;
    println!(
        "{{project-name}}: built on the Mock backend ({} widgets); run with a backend feature to open a window.",
        ui.widget_count()
    );
    Ok(())
}
