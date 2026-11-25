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

fn main() -> GuiResult<()> {
    let smoke = std::env::args().any(|a| a == "--smoke" || a == "--headless")
        || std::env::var_os("NATIVE_GUI_HEADLESS").is_some();

    let app = HelloButtonApp {
        smoke,
        ..Default::default()
    };

    if app::has_native_backend() && !smoke {
        app::run("Hello Button Probe", app)
    } else {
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
}
