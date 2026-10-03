//! Compile harness for `ui_snippet` (style "ui"): the block between the
//! markers is verbatim tool output, compiled by the authoring test.

use nrg::backend::mock::MockBackend;
use nrg::{Ui, WidgetId};

#[allow(dead_code)]
pub fn build(ui: &mut Ui<MockBackend>) -> (WidgetId, WidgetId, WidgetId, usize) {
    // >>> begin generated snippet
    nrg::ui! { ui =>
        window root: "Snippet demo" => {
            label greeting (size: (120, 24), tooltip: "Tip"): "Hello",
            container panel (direction: horizontal, gap: 6, padding: 8, bg: nrg::Color::rgb(24, 28, 34)): {
                slider zoom (value: 7),
                text_input name: "Ada",
            },
            any format (size: (160, 28)): [nrg::WidgetKind::ComboBox],
            label status (enabled: false): "",
        }
    }

    let mut bindings = nrg::Bindings::new();
    bindings
        .text(ui, greeting, "Ready")
        .expect("ui_snippet: bind text");
    bindings
        .enabled(ui, status, true)
        .expect("ui_snippet: bind enabled");
    bindings.value(ui, zoom, 3).expect("ui_snippet: bind value");
    // <<< end generated snippet
    (panel, zoom, status, bindings.writes())
}
