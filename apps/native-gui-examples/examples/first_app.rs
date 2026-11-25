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

use native_gui::prelude::*;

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
        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_gap(root, 8)?;
        ui.set_container_padding(root, 12)?;
        let label = ui.create(WidgetKind::Label, Some("Hello, native world!"))?;
        let quit = ui.create(WidgetKind::Button, Some("Quit"))?;
        ui.attach(window, root)?;
        ui.attach(root, label)?;
        ui.attach(root, quit)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b1464_first_app_uses_vertical_container_to_prevent_overlap() {
        let mut hello = Hello::default();
        let mut ui = Ui::new(MockBackend::default());
        let window = hello.build(&mut ui).expect("build should succeed");
        ui.show(window).expect("show should succeed");

        // Window + Container + Label + Button = 4 widgets
        assert_eq!(ui.widget_count(), 4);

        // Find the container, label, and quit button from created widgets
        let root = (1..=4)
            .map(WidgetId)
            .find(|&id| {
                ui.widget(id)
                    .map_or(false, |s| s.kind == WidgetKind::Container)
            })
            .expect("container should exist");
        let label = (1..=4)
            .map(WidgetId)
            .find(|&id| ui.widget(id).map_or(false, |s| s.kind == WidgetKind::Label))
            .expect("label should exist");
        let quit = (1..=4)
            .map(WidgetId)
            .find(|&id| {
                ui.widget(id)
                    .map_or(false, |s| s.kind == WidgetKind::Button)
            })
            .expect("quit button should exist");

        // Root container is attached to Window
        let root_spec = ui.widget(root).expect("root container spec");
        assert_eq!(root_spec.parent, Some(window));
        assert_eq!(
            root_spec.container_direction,
            Some(ContainerDirection::Vertical)
        );
        assert_eq!(root_spec.container_gap, Some(8));
        assert_eq!(root_spec.container_padding, Some(12));

        // Label and button are attached to Root container (not directly to Window)
        let label_spec = ui.widget(label).expect("label spec");
        assert_eq!(label_spec.parent, Some(root));
        assert_eq!(label_spec.text.as_deref(), Some("Hello, native world!"));

        let quit_spec = ui.widget(quit).expect("quit button spec");
        assert_eq!(quit_spec.parent, Some(root));
        assert_eq!(quit_spec.text.as_deref(), Some("Quit"));
    }

    #[test]
    fn b1464_quit_route_translates_to_exit() {
        let mut hello = Hello::default();
        let mut ui = Ui::new(MockBackend::default());
        let _window = hello.build(&mut ui).expect("build should succeed");

        let quit = (1..=4)
            .map(WidgetId)
            .find(|&id| {
                ui.widget(id)
                    .map_or(false, |s| s.kind == WidgetKind::Button)
            })
            .expect("quit button");

        let click_event = UiEvent::Clicked { widget_id: quit };
        let flow = hello
            .update(&mut ui, click_event)
            .expect("update should succeed");
        assert_eq!(flow, AppFlow::Exit);
    }
}
