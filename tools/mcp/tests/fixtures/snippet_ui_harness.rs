//! Compile harness for `ui_snippet` (style "ui"): the block between the
//! markers is verbatim tool output, compiled by the authoring test.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetId};

#[allow(dead_code)]
pub fn build(ui: &mut Ui<MockBackend>) -> (WidgetId, WidgetId, WidgetId, usize) {
    // >>> begin generated snippet
    native_gui_rs::ui! { ui =>
        window root: "Snippet demo" => {
            label greeting (size: (120, 24), tooltip: "Tip"): "Hello",
            container panel (direction: horizontal, gap: 6, padding: 8, bg: native_gui_rs::Color::rgb(24, 28, 34)): {
                slider zoom (value: 7),
                text_input name: "Ada",
            },
            any format (size: (160, 28)): [native_gui_rs::WidgetKind::ComboBox],
            label status (enabled: false): "",
        }
    }

    let mut bindings = native_gui_rs::Bindings::new();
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
