//! Pair Demo — native half of the `pair_demo` example pair.
//!
//! The headless walkthrough lives in `mock_pair_demo.rs`; keep the two in
//! sync. State and rules that grow beyond this demo move into
//! `apps/native-gui-examples/examples/common/pair_demo_core.rs` with the pair consuming it (AGENTS.md).

use native_gui::app::{self, App, AppFlow};
use native_gui::{Backend, GuiResult, Ui, UiEvent, WidgetId, WidgetKind};

struct PairDemoApp {
    status: WidgetId,
    clicks: u32,
}

impl<B: Backend> App<B> for PairDemoApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Pair Demo"))?;
        let button = ui.create(WidgetKind::Button, Some("Click me"))?;
        self.status = ui.create(WidgetKind::Label, Some("ready"))?;
        ui.attach(window, button)?;
        ui.attach(window, self.status)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        if let UiEvent::Clicked { .. } = event {
            self.clicks += 1;
            ui.set_text(self.status, &format!("clicked {} time(s)", self.clicks))?;
        }
        Ok(AppFlow::Continue)
    }
}

fn main() -> GuiResult<()> {
    app::run(
        "Pair Demo",
        PairDemoApp {
            status: WidgetId(0),
            clicks: 0,
        },
    )
}
