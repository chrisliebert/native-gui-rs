//! Mirror the existing size-probe workload for comparable Mock measurements.
//! The native-only branch never references Mock, including in smoke mode.

#[cfg(not(feature = "mock"))]
use native_gui::app;
use native_gui::{App, AppFlow, Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};

// Full/default facade compatibility: these exports must survive module slicing.
#[cfg(feature = "full")]
#[allow(unused_imports)]
mod full_api {
    use native_gui::prelude::{Bindings, MockBackend, Routes};
    use native_gui::{async_ui, declarative, displays, i18n, window_state, MockUiExt, NativeBackend};
}

#[derive(Default)]
struct HelloButtonApp {
    button: Option<WidgetId>,
    label: Option<WidgetId>,
    clicks: usize,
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
        if let UiEvent::Clicked { widget_id } = event {
            if Some(widget_id) == self.button {
                self.clicks += 1;
                if let Some(label) = self.label {
                    ui.set_text(label, &format!("Clicks: {}", self.clicks))?;
                }
            }
        }
        Ok(AppFlow::Continue)
    }
}

#[cfg(feature = "mock")]
fn main() -> GuiResult<()> {
    let mut ui = Ui::new(native_gui::backend::mock::MockBackend::default());
    let mut app = HelloButtonApp::default();
    let window = app.build(&mut ui)?;
    ui.show(window)?;
    println!("size-probe: backend=mock widgets={}", ui.widget_count());
    Ok(())
}

#[cfg(all(not(feature = "mock"), feature = "cocoa-backend", target_os = "macos"))]
fn main() -> GuiResult<()> {
    app::run("Hello Button Probe", HelloButtonApp::default())
}

// The model-only consumer also type-checks the backend-generic workload.
#[cfg(all(
    not(feature = "mock"),
    not(all(feature = "cocoa-backend", target_os = "macos"))
))]
fn main() {
    let _ = HelloButtonApp::default();
    assert!(!app::has_native_backend());
    println!("size-probe: backend={}", app::backend_name());
}
