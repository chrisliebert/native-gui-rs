//! Minimal hello-button probe application using `native-gui`.
//!
//! Used by CI guardrails (B-826 / LEAN-P5) to track stripped binary sizes
//! across profiles and backends without default features.

use native_gui::app::{self, App, AppFlow};
use native_gui::{Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};

#[derive(Default)]
struct HelloButtonApp {
    button: Option<WidgetId>,
    label: Option<WidgetId>,
    clicks: usize,
    smoke: bool,
}

impl<B: Backend> App<B> for HelloButtonApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Hello Button Probe"))?;
        let label = ui.create(WidgetKind::Label, Some("Clicks: 0"))?;
        let button = ui.create(WidgetKind::Button, Some("Click Me"))?;

        ui.attach(window, label)?;
        ui.attach(window, button)?;

        self.label = Some(label);
        self.button = Some(button);

        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if self.smoke {
            return Ok(AppFlow::Exit);
        }

        if let UiEvent::Clicked { widget_id } = event {
            if Some(widget_id) == self.button {
                self.clicks += 1;
                if let Some(label) = self.label {
                    let _ = ui.set_text(label, &format!("Clicks: {}", self.clicks));
                }
            }
        }

        Ok(AppFlow::Continue)
    }
}

fn run_probe(smoke: bool) -> GuiResult<()> {
    let app = HelloButtonApp {
        smoke,
        ..Default::default()
    };

    // `native_gui::app::run` only exists when a backend feature matching the
    // target platform is enabled (see `crates/native-gui/src/app.rs`).
    #[cfg(any(
        feature = "mock",
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
    ))]
    if app::has_native_backend() && !smoke {
        return app::run("Hello Button Probe", app);
    }

    #[cfg(feature = "mock")]
    {
        // Mock fallback or smoke mode: construct graph, show window, exit cleanly.
        let mut ui = Ui::new(native_gui::backend::mock::MockBackend::default());
        let mut app = app;
        let window = app.build(&mut ui)?;
        ui.show(window)?;
        println!(
            "size-probe: backend={} widgets={}",
            app::backend_name(),
            ui.widget_count()
        );
        Ok(())
    }
    #[cfg(not(feature = "mock"))]
    {
        let _ = &app;
        println!("size-probe: backend={} smoke=ok", app::backend_name());
        Ok(())
    }
}

fn main() -> GuiResult<()> {
    let smoke = std::env::args().any(|a| a == "--smoke" || a == "--headless")
        || std::env::var_os("NATIVE_GUI_HEADLESS").is_some();
    run_probe(smoke)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_probe_succeeds_across_feature_slices() {
        run_probe(true).expect("smoke probe should succeed regardless of backend features");
        if !app::has_native_backend() {
            run_probe(false).expect("non-native fallback probe should succeed without a window");
        }
    }

    #[cfg(feature = "mock")]
    #[test]
    fn mock_probe_builds_handles_click_and_smoke_exits() {
        let mut ui = Ui::new(native_gui::backend::mock::MockBackend::default());
        let mut app = HelloButtonApp::default();
        let window = app.build(&mut ui).expect("build succeeds");
        ui.show(window).expect("show succeeds");
        assert_eq!(ui.widget_count(), 3);

        let button = app.button.expect("button id recorded");
        let label = app.label.expect("label id recorded");

        let flow = app
            .update(&mut ui, UiEvent::Clicked { widget_id: button })
            .expect("click update succeeds");
        assert_eq!(flow, AppFlow::Continue);
        assert_eq!(app.clicks, 1);
        assert_eq!(
            ui.widget(label).and_then(|spec| spec.text.as_deref()),
            Some("Clicks: 1")
        );

        app.smoke = true;
        let smoke_flow = app
            .update(&mut ui, UiEvent::Clicked { widget_id: button })
            .expect("smoke update succeeds");
        assert_eq!(smoke_flow, AppFlow::Exit);
    }
}
